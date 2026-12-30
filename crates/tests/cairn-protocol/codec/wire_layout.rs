// Cairn - High-performance Windows file search engine
// Copyright (c) 2026 Cairn Contributors
// SPDX-License-Identifier: Apache-2.0

use super::{HEADER_SIZE, encode_frame};
use crate::message::{
    ClientRequest, PROTOCOL_VERSION, SortColumn, SortDirection, SortSpec, SourceId,
};

#[test]
fn the_query_wire_layout_is_pinned() {
    const QUERY_VARIANT: u8 = 1;
    const QUERY_ID: u8 = 7;
    const RAW_QUERY: &[u8] = b"rs";
    const QUERY_DEFAULTS_TOGGLES: [u8; 11] = [0; 11];
    const SORT_KEY_COUNT: u8 = 1;
    const SORT_COLUMN: &[u8] = b"size";
    const SORT_ASCENDING: u8 = 0;
    const FIRST_PAGE_LIMIT: u8 = 50;
    const SOURCE_SCOPE_NONE: u8 = 0;

    let req = ClientRequest::Query {
        query_id: 7,
        raw_query: "rs".to_string(),
        defaults: crate::message::QueryDefaults::default(),
        sort_spec: SortSpec::single(SortColumn::Size, SortDirection::Ascending),
        first_page_limit: 50,
        source_scope: None,
    };
    let mut payload = vec![QUERY_VARIANT, QUERY_ID, RAW_QUERY.len() as u8];
    payload.extend_from_slice(RAW_QUERY);
    payload.extend_from_slice(&QUERY_DEFAULTS_TOGGLES);
    payload.extend_from_slice(&[SORT_KEY_COUNT, SORT_COLUMN.len() as u8]);
    payload.extend_from_slice(SORT_COLUMN);
    payload.extend_from_slice(&[SORT_ASCENDING, FIRST_PAGE_LIMIT, SOURCE_SCOPE_NONE]);

    let mut expected = (payload.len() as u32).to_le_bytes().to_vec();
    expected.extend_from_slice(&PROTOCOL_VERSION.to_le_bytes());
    expected.extend_from_slice(&payload);
    assert_eq!(encode_frame(&req).expect("encode"), expected);
}

#[test]
fn protocol_carries_config_revision_and_index_cursor_fields_at_the_end_of_the_payload() {
    assert_eq!(
        PROTOCOL_VERSION, 4,
        "folder identities are carried in search rows"
    );

    let toml: &[u8] = b"a = 1";
    let mut set_payload = vec![7u8, toml.len() as u8];
    set_payload.extend_from_slice(toml);
    set_payload.extend_from_slice(&[0xAC, 0x02]);
    let set = encode_frame(&ClientRequest::SetConfig {
        config_toml: "a = 1".to_string(),
        expected_revision: 300,
    })
    .expect("encode set_config");
    assert_eq!(&set[HEADER_SIZE..], set_payload.as_slice());

    let mut config_payload = vec![5u8, toml.len() as u8];
    config_payload.extend_from_slice(toml);
    config_payload.extend_from_slice(&[0xAC, 0x02]);
    let result = encode_frame(&crate::message::ResponsePayload::ConfigResult {
        config_toml: "a = 1".to_string(),
        revision: 300,
    })
    .expect("encode config_result");
    assert_eq!(&result[HEADER_SIZE..], config_payload.as_slice());

    let wait = encode_frame(&ClientRequest::WaitForIndexChange {
        since: crate::message::IndexCursor {
            epoch: 5,
            revision: 9,
        },
        timeout_ms: 100,
    })
    .expect("encode wait");
    assert_eq!(&wait[HEADER_SIZE..], &[20u8, 5, 9, 100]);

    let rev = encode_frame(&crate::message::ResponsePayload::IndexRevision {
        cursor: crate::message::IndexCursor {
            epoch: 5,
            revision: 10,
        },
    })
    .expect("encode index_revision");
    assert_eq!(&rev[HEADER_SIZE..], &[19u8, 5, 10]);
}

#[test]
fn a_scoped_query_appends_the_source_id_to_the_pinned_payload() {
    let req = ClientRequest::Query {
        query_id: 7,
        raw_query: "rs".to_string(),
        defaults: crate::message::QueryDefaults::default(),
        sort_spec: SortSpec::single(SortColumn::Size, SortDirection::Ascending),
        first_page_limit: 50,
        source_scope: Some(SourceId(1_000)),
    };
    let scoped = encode_frame(&req).expect("encode");
    let unscoped = encode_frame(&ClientRequest::Query {
        query_id: 7,
        raw_query: "rs".to_string(),
        defaults: crate::message::QueryDefaults::default(),
        sort_spec: SortSpec::single(SortColumn::Size, SortDirection::Ascending),
        first_page_limit: 50,
        source_scope: None,
    })
    .expect("encode");
    let scoped_payload = &scoped[HEADER_SIZE..];
    let unscoped_payload = &unscoped[HEADER_SIZE..];
    assert_eq!(scoped_payload.len(), unscoped_payload.len() + 2);
    assert_eq!(
        &scoped_payload[..unscoped_payload.len() - 1],
        &unscoped_payload[..unscoped_payload.len() - 1]
    );
    assert_eq!(
        &scoped_payload[unscoped_payload.len() - 1..],
        &[1, 0xE8, 0x07],
        "Some(SourceId(1000)) replaces the None tag with the id"
    );
}

#[test]
fn the_typed_sort_column_travels_as_its_key_string() {
    let enum_bytes = postcard::to_extend(&SortColumn::Size, Vec::new()).expect("encode enum");
    let string_bytes = postcard::to_extend(&"size".to_string(), Vec::new()).expect("encode string");
    assert_eq!(enum_bytes, string_bytes);

    let bogus = postcard::to_extend(&"bogus".to_string(), Vec::new()).expect("encode bogus");
    assert!(
        postcard::from_bytes::<SortColumn>(&bogus).is_err(),
        "an unknown key must not decode into a default"
    );
}

#[test]
fn try_decode_frame_rejects_trailing_bytes_after_payload() {
    let mut frame = encode_frame(&ClientRequest::GetStatus).unwrap();
    frame.push(0xAA);
    let new_len = (frame.len() - HEADER_SIZE) as u32;
    frame[0..4].copy_from_slice(&new_len.to_le_bytes());

    assert!(matches!(
        super::try_decode_frame::<ClientRequest>(&frame),
        Err(super::CodecError::TrailingBytes(1))
    ));
}
