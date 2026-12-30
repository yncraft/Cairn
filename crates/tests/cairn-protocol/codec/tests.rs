// Cairn - High-performance Windows file search engine
// Copyright (c) 2026 Cairn Contributors
// SPDX-License-Identifier: Apache-2.0

use super::*;
use crate::identity::encode_lower_hex;

use crate::message::ClientRequest;

#[test]
fn lower_hex_encoding_covers_empty_and_all_byte_values() {
    assert_eq!(encode_lower_hex(&[]), "");
    assert_eq!(encode_lower_hex(&[0x00, 0x0f, 0x10, 0xff]), "000f10ff");

    let bytes: Vec<u8> = (0..=u8::MAX).collect();
    let encoded = encode_lower_hex(&bytes);
    assert_eq!(encoded.len(), bytes.len() * 2);
    assert!(encoded.bytes().all(|byte| !byte.is_ascii_uppercase()));
    for (index, byte) in bytes.iter().enumerate() {
        let pair = &encoded[index * 2..index * 2 + 2];
        assert_eq!(u8::from_str_radix(pair, 16).expect("valid hex pair"), *byte);
    }
}

#[test]
fn query_request_round_trips_its_defaults() {
    let defaults = cairn_core::syntax::QueryDefaults {
        case_sensitive: true,
        whole_words: false,
        match_path: true,
        is_regex: false,
        content: true,
        pinyin: true,
        ignore_punctuation: false,
        ignore_whitespace: true,
        ignore_diacritics: false,
        exclude_hidden: true,
        exclude_system: false,
    };
    let sort_spec =
        cairn_core::sort::SortSpec::parse_clause("-name,+size").expect("valid sort spec");
    let req = ClientRequest::Query {
        query_id: 7,
        raw_query: "报告 季度".to_string(),
        defaults,
        sort_spec: sort_spec.clone(),
        first_page_limit: 50,
        source_scope: Some(cairn_core::property_store::SourceId(1_000)),
    };

    let frame = encode_frame(&req).expect("encode failed");
    let decoded = try_decode_frame::<ClientRequest>(&frame)
        .expect("decode failed")
        .expect("should be complete")
        .1;

    match decoded {
        ClientRequest::Query {
            query_id,
            raw_query,
            defaults: received,
            sort_spec: decoded_sort,
            first_page_limit,
            source_scope,
        } => {
            assert_eq!(query_id, 7);
            assert_eq!(raw_query, "报告 季度");
            assert_eq!(received, defaults, "toggles must survive the frame");
            assert_eq!(decoded_sort, sort_spec);
            assert_eq!(first_page_limit, 50);
            assert_eq!(
                source_scope,
                Some(cairn_core::property_store::SourceId(1_000)),
                "the source scope must survive the frame"
            );
        }
        other => panic!("Unexpected decoded request: {other:?}"),
    }

    let mut flipped = defaults;
    flipped.case_sensitive = false;
    let other = ClientRequest::Query {
        query_id: 7,
        raw_query: "报告 季度".to_string(),
        defaults: flipped,
        sort_spec,
        first_page_limit: 50,
        source_scope: None,
    };
    assert_ne!(
        encode_frame(&req).expect("encode"),
        encode_frame(&other).expect("encode"),
        "a single toggle must change the frame"
    );
}

#[test]
fn extended_payloads_round_trip_without_data_loss() {
    use crate::message::{
        FileRowData, PropertyKind, QueryDegradedReason, RecordPropertyData, ResponsePayload,
        SourceId,
    };
    use crate::status::{
        IndexJournalEntry, IndexJournalStatus, JournalChangeKind, SourceKind, SourceStatusSummary,
        VolumeState,
    };

    let row = FileRowData {
        identity: None,
        frn: 42,
        name: "clip.mp4".to_string(),
        path: r"C:\Media\clip.mp4".to_string(),
        size: 4096,
        modified_ts: 1_700_000_000,
        created_ts: 1_699_000_000,
        is_dir: false,
        flags: 0,
        name_highlights: vec![(0, 4)],
        path_highlights: Vec::new(),
        snippets: vec!["line one".to_string(), "line two".to_string()],
        properties: Some(RecordPropertyData {
            length_ms: Some(12_345),
            author: Some("Cairn".to_string()),
            tags: Some("demo;video".to_string()),
            dimensions: Some((1920, 1080)),
            framerate_mfps: Some(29_970),
        }),
        source_id: SourceId(2),
    };
    let cursor = crate::message::IndexCursor {
        epoch: 7,
        revision: 11,
    };
    let payload = ResponsePayload::QueryResult {
        query_id: 9,
        session_id: 3,
        total_matches: 1,
        total_bytes: 4096,
        first_page: vec![row.clone()],
        applied_sort: cairn_core::sort::SortSpec::parse_clause("-length,+name").unwrap(),
        degraded: Some(QueryDegradedReason::PropertyIndexDisabled {
            requested: vec![PropertyKind::Length],
        }),
        index_cursor: cursor,
    };
    let encoded = encode_frame(&payload).expect("encode query result");
    let (_, decoded) = try_decode_frame::<ResponsePayload>(&encoded)
        .expect("decode")
        .expect("complete");
    match decoded {
        ResponsePayload::QueryResult {
            first_page,
            applied_sort,
            degraded,
            index_cursor,
            ..
        } => {
            assert_eq!(first_page, vec![row]);
            assert_eq!(applied_sort.to_clause(), "length-desc,name-asc");
            assert_eq!(
                degraded,
                Some(QueryDegradedReason::PropertyIndexDisabled {
                    requested: vec![PropertyKind::Length],
                })
            );
            assert_eq!(index_cursor, cursor);
        }
        other => panic!("unexpected payload: {other:?}"),
    }

    let journal = ResponsePayload::IndexJournalResult {
        status: IndexJournalStatus {
            enabled: true,
            entry_count: 1,
            resident_bytes: 128,
            max_entries: 200_000,
            max_bytes: 32 * 1024 * 1024,
            oldest_seq: 1,
            newest_seq: 1,
        },
        entries: vec![IndexJournalEntry {
            seq: 1,
            timestamp_ts: 1_700_000_123,
            source_id: SourceId(7),
            frn: 88,
            kind: JournalChangeKind::Renamed,
            path: r"C:\Docs\new.md".to_string(),
            old_path: Some(r"C:\Docs\old.md".to_string()),
        }],
    };
    let encoded_journal = encode_frame(&journal).expect("encode journal");
    let (_, decoded_journal) = try_decode_frame::<ResponsePayload>(&encoded_journal)
        .expect("decode journal")
        .expect("complete");
    assert!(matches!(
        decoded_journal,
        ResponsePayload::IndexJournalResult { ref entries, .. } if entries.len() == 1
    ));

    let sources = ResponsePayload::SourcesResult {
        sources: vec![SourceStatusSummary {
            source_id: SourceId(2),
            kind: SourceKind::Folder,
            root_path: r"D:\Notes".to_string(),
            volume_guid: String::new(),
            status: VolumeState::Synced,
            indexed_count: 15,
            live_watch_enabled: true,
        }],
    };
    let encoded_sources = encode_frame(&sources).expect("encode sources");
    let (_, decoded_sources) = try_decode_frame::<ResponsePayload>(&encoded_sources)
        .expect("decode sources")
        .expect("complete");
    assert!(matches!(
        decoded_sources,
        ResponsePayload::SourcesResult { ref sources } if sources.len() == 1
    ));
}

#[test]
fn frame_header_reports_the_declared_version() {
    let req = ClientRequest::GetStatus;

    let current = encode_frame(&req).expect("encode failed");
    assert_eq!(
        peek_frame_header(&current)
            .expect("header")
            .expect("complete"),
        FrameHeader {
            payload_len: (current.len() - HEADER_SIZE) as u32,
            version: PROTOCOL_VERSION,
        }
    );

    let foreign = encode_frame_with_version(PROTOCOL_VERSION + 1, &req).expect("encode failed");
    let header = peek_frame_header(&foreign)
        .expect("header")
        .expect("complete");
    assert_eq!(header.version, PROTOCOL_VERSION + 1);
    assert_eq!(header.total_len(), foreign.len());

    assert_eq!(
        peek_frame_header(&foreign[..HEADER_SIZE - 1]).unwrap(),
        None
    );
}

#[test]
fn an_absurd_frame_length_is_rejected_without_allocating() {
    let mut buf = vec![0u8; HEADER_SIZE];
    buf[..4].copy_from_slice(&(MAX_FRAME_PAYLOAD as u32 + 1).to_le_bytes());
    assert!(matches!(
        try_decode_frame::<ClientRequest>(&buf),
        Err(CodecError::FrameTooLarge(_))
    ));
    assert!(matches!(
        peek_frame_header(&buf),
        Err(CodecError::FrameTooLarge(_))
    ));
}

#[test]
fn a_partial_frame_waits_for_the_rest_of_its_payload() {
    let frame = encode_frame(&ClientRequest::GetConfig).expect("encode failed");
    assert_eq!(
        try_decode_frame::<ClientRequest>(&frame[..frame.len() - 1]).expect("partial"),
        None
    );
    assert!(
        try_decode_frame::<ClientRequest>(&frame)
            .expect("complete")
            .is_some()
    );
}

#[test]
fn mismatched_protocol_version_is_rejected_from_header_before_buffering_payload() {
    let declared_len: u32 = 10_000_000;
    let bad_version: u16 = PROTOCOL_VERSION + 1;
    let mut partial_frame = Vec::with_capacity(HEADER_SIZE);
    partial_frame.extend_from_slice(&declared_len.to_le_bytes());
    partial_frame.extend_from_slice(&bad_version.to_le_bytes());

    let err = try_decode_frame::<ClientRequest>(&partial_frame)
        .expect_err("mismatched protocol version must fail at header");
    assert!(matches!(
        err,
        CodecError::IncompatibleVersion { received } if received == bad_version
    ));
}
