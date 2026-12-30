// Cairn - High-performance Windows file search engine
// Copyright (c) 2026 Cairn Contributors
// SPDX-License-Identifier: Apache-2.0

use super::*;
use crate::codec::{HEADER_SIZE, encode_frame};

const PUBLISHED_RESPONSE_SLOTS: [(&str, u8); 20] = [
    ("hello_ack", 0),
    ("query_result", 1),
    ("rows_result", 2),
    ("status_ack", 3),
    ("rescan_ack", 4),
    ("config_result", 5),
    ("set_config_ack", 6),
    ("reload_config_ack", 7),
    ("content_index_status", 8),
    ("cancel_content_index_ack", 9),
    ("clear_content_index_ack", 10),
    ("retired_tree", 11),
    ("error", 12),
    ("cancel_ack", 13),
    ("sources_result", 14),
    ("rescan_source_ack", 15),
    ("property_index_status", 16),
    ("index_journal_result", 17),
    ("index_journal_status", 18),
    ("index_revision", 19),
];

const PUBLISHED_REQUEST_SLOTS: [(&str, u8); 21] = [
    ("hello", 0),
    ("query", 1),
    ("cancel", 2),
    ("get_rows", 3),
    ("get_status", 4),
    ("rescan", 5),
    ("get_config", 6),
    ("set_config", 7),
    ("reload_config", 8),
    ("get_content_index_status", 9),
    ("cancel_content_index", 10),
    ("clear_content_index", 11),
    ("get_sources", 12),
    ("add_folder_source", 13),
    ("remove_folder_source", 14),
    ("rescan_source", 15),
    ("get_property_index_status", 16),
    ("set_property_index_enabled", 17),
    ("get_index_journal", 18),
    ("set_index_journal_enabled", 19),
    ("wait_for_index_change", 20),
];

fn published_responses() -> Vec<(&'static str, ResponsePayload)> {
    vec![
        (
            "hello_ack",
            ResponsePayload::HelloAck {
                server_protocol_version: PROTOCOL_VERSION as u32,
                caller_is_admin: false,
            },
        ),
        (
            "query_result",
            ResponsePayload::QueryResult {
                query_id: 1,
                session_id: 2,
                total_matches: 0,
                total_bytes: 0,
                first_page: Vec::new(),
                applied_sort: SortSpec::default(),
                degraded: None,
                index_cursor: IndexCursor::ZERO,
            },
        ),
        (
            "rows_result",
            ResponsePayload::RowsResult {
                session_id: 1,
                offset: 0,
                rows: Vec::new(),
            },
        ),
        ("status_ack", ResponsePayload::StatusAck),
        (
            "rescan_ack",
            ResponsePayload::RescanAck {
                volume_id: None,
                success: true,
            },
        ),
        (
            "config_result",
            ResponsePayload::ConfigResult {
                config_toml: String::new(),
                revision: 0,
            },
        ),
        (
            "set_config_ack",
            ResponsePayload::SetConfigAck {
                success: true,
                message: String::new(),
            },
        ),
        (
            "reload_config_ack",
            ResponsePayload::ReloadConfigAck {
                success: true,
                message: String::new(),
            },
        ),
        (
            "content_index_status",
            ResponsePayload::ContentIndexStatus {
                status: ContentIndexStatus::default(),
            },
        ),
        (
            "cancel_content_index_ack",
            ResponsePayload::CancelContentIndexAck { success: true },
        ),
        (
            "clear_content_index_ack",
            ResponsePayload::ClearContentIndexAck { success: true },
        ),
        ("retired_tree", ResponsePayload::RetiredTree),
        (
            "error",
            ResponsePayload::Error {
                code: ERROR_CODE_PROTOCOL_VERSION_MISMATCH,
                message: String::new(),
            },
        ),
        ("cancel_ack", ResponsePayload::CancelAck),
        (
            "sources_result",
            ResponsePayload::SourcesResult {
                sources: Vec::new(),
            },
        ),
        (
            "rescan_source_ack",
            ResponsePayload::RescanSourceAck {
                source_id: SourceId(0),
                success: true,
            },
        ),
        (
            "property_index_status",
            ResponsePayload::PropertyIndexStatus {
                status: PropertyIndexStatus::default(),
            },
        ),
        (
            "index_journal_result",
            ResponsePayload::IndexJournalResult {
                status: IndexJournalStatus::default(),
                entries: Vec::new(),
            },
        ),
        (
            "index_journal_status",
            ResponsePayload::IndexJournalStatus {
                status: IndexJournalStatus::default(),
            },
        ),
        (
            "index_revision",
            ResponsePayload::IndexRevision {
                cursor: IndexCursor {
                    epoch: 1,
                    revision: 1,
                },
            },
        ),
    ]
}

fn published_requests() -> Vec<(&'static str, ClientRequest)> {
    vec![
        (
            "hello",
            ClientRequest::Hello {
                client_protocol_version: PROTOCOL_VERSION as u32,
                pid: 1,
            },
        ),
        (
            "query",
            ClientRequest::Query {
                query_id: 1,
                raw_query: String::new(),
                defaults: QueryDefaults::default(),
                sort_spec: SortSpec::single(SortColumn::Name, SortDirection::Ascending),
                first_page_limit: 0,
                source_scope: None,
            },
        ),
        ("cancel", ClientRequest::Cancel { query_id: 1 }),
        (
            "get_rows",
            ClientRequest::GetRows {
                session_id: 1,
                offset: 0,
                limit: 0,
            },
        ),
        ("get_status", ClientRequest::GetStatus),
        ("rescan", ClientRequest::Rescan { volume_id: None }),
        ("get_config", ClientRequest::GetConfig),
        (
            "set_config",
            ClientRequest::SetConfig {
                config_toml: String::new(),
                expected_revision: 0,
            },
        ),
        ("reload_config", ClientRequest::ReloadConfig),
        (
            "get_content_index_status",
            ClientRequest::GetContentIndexStatus,
        ),
        ("cancel_content_index", ClientRequest::CancelContentIndex),
        ("clear_content_index", ClientRequest::ClearContentIndex),
        ("get_sources", ClientRequest::GetSources),
        (
            "add_folder_source",
            ClientRequest::AddFolderSource {
                path: String::new(),
            },
        ),
        (
            "remove_folder_source",
            ClientRequest::RemoveFolderSource {
                path: String::new(),
            },
        ),
        (
            "rescan_source",
            ClientRequest::RescanSource {
                source_id: SourceId(0),
            },
        ),
        (
            "get_property_index_status",
            ClientRequest::GetPropertyIndexStatus,
        ),
        (
            "set_property_index_enabled",
            ClientRequest::SetPropertyIndexEnabled { enabled: false },
        ),
        (
            "get_index_journal",
            ClientRequest::GetIndexJournal {
                after_seq: 0,
                limit: 0,
            },
        ),
        (
            "set_index_journal_enabled",
            ClientRequest::SetIndexJournalEnabled { enabled: false },
        ),
        (
            "wait_for_index_change",
            ClientRequest::WaitForIndexChange {
                since: IndexCursor::ZERO,
                timeout_ms: 0,
            },
        ),
    ]
}

fn wire_slot<T: Serialize>(payload: &T) -> u8 {
    let frame = encode_frame(payload).expect("encode");
    frame[HEADER_SIZE]
}

#[test]
fn every_published_response_keeps_the_wire_slot_it_was_published_with() {
    let responses = published_responses();
    assert_eq!(
        responses.len(),
        PUBLISHED_RESPONSE_SLOTS.len(),
        "every published slot needs a payload that occupies it"
    );
    for ((name, payload), (slot_name, slot)) in
        responses.iter().zip(PUBLISHED_RESPONSE_SLOTS.iter())
    {
        assert_eq!(
            name, slot_name,
            "the published order must not be reshuffled"
        );
        assert_eq!(
            wire_slot(payload),
            *slot,
            "{name} moved off its published wire slot"
        );
    }
}

#[test]
fn every_published_request_keeps_the_wire_slot_it_was_published_with() {
    let requests = published_requests();
    assert_eq!(
        requests.len(),
        PUBLISHED_REQUEST_SLOTS.len(),
        "every published slot needs a request that occupies it"
    );
    for ((name, request), (slot_name, slot)) in requests.iter().zip(PUBLISHED_REQUEST_SLOTS.iter())
    {
        assert_eq!(
            name, slot_name,
            "the published order must not be reshuffled"
        );
        assert_eq!(
            wire_slot(request),
            *slot,
            "{name} moved off its published wire slot"
        );
    }
}
