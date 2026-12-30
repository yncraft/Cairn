// Cairn - High-performance Windows file search engine
// Copyright (c) 2026 Cairn Contributors
// SPDX-License-Identifier: Apache-2.0

//! Named Pipe IPC client for Cairn GUI and CLI applications.

use cairn_protocol::codec::CodecError;
use cairn_protocol::framed::{BASE_IO_TIMEOUT, FramedPipeStream};
use cairn_protocol::message::{
    ClientRequest, ERROR_CODE_ADMIN_ONLY_QUERY, ERROR_CODE_CONFIG_REVISION_CONFLICT,
    ERROR_CODE_HANDSHAKE_REQUIRED, ERROR_CODE_PROTOCOL_VERSION_MISMATCH, ERROR_CODE_UNAUTHORIZED,
    Envelope, IndexCursor, MAX_WAIT_FOR_INDEX_CHANGE_MS, PIPE_NAME, PROTOCOL_VERSION,
    QueryDefaults, ResponsePayload, SortSpec, SourceId,
};
use std::time::{Duration, Instant};
use thiserror::Error;
use tokio::net::windows::named_pipe::{ClientOptions, NamedPipeClient};

#[derive(Error, Debug)]
pub enum ClientError {
    #[error("Service connection failed (pipe not available): {0}")]
    ConnectFailed(#[from] std::io::Error),
    #[error("Codec error: {0}")]
    Codec(#[from] CodecError),
    #[error("Server returned protocol error {code}: {message}")]
    ServerProtocolError { code: u32, message: String },
    #[error(
        "The Cairn service speaks protocol version {server_protocol_version}; this app speaks protocol version {client_protocol_version}. Update the app and the service together."
    )]
    IncompatibleProtocolVersion {
        /// The protocol version the service declared in its frame header or handshake.
        server_protocol_version: u32,
        /// The protocol version this build declares.
        client_protocol_version: u32,
    },
    #[error("The Cairn service refused the protocol handshake: {message}")]
    HandshakeRejected { message: String },
    #[error("The Cairn service denied this request: {message}")]
    Unauthorized { message: String },
    /// The service configuration changed after the caller read it, so a `SetConfig` based on
    /// the older revision was refused without being applied. Re-read the configuration and
    /// resubmit against the fresh revision.
    #[error("The service configuration changed since it was read: {message}")]
    ConfigRevisionConflict { message: String },
    #[error("Unexpected response payload received from service")]
    UnexpectedResponse,
    /// A response whose echoed identifier differs from the one the request carried.
    #[error("The service response does not match the request: {detail}")]
    ResponseMismatch { detail: String },
    #[error("Service connection closed unexpectedly")]
    ConnectionClosed,
    /// The request stream is no longer trustworthy because a write may have stopped mid-frame.
    #[error("Service connection was poisoned by an incomplete write and can no longer be used")]
    ConnectionPoisoned,
    #[error("Connection timeout")]
    Timeout,
}

const ERROR_PIPE_BUSY: i32 = 231;

fn pipe_is_busy(error: &std::io::Error) -> bool {
    error.raw_os_error() == Some(ERROR_PIPE_BUSY)
}

impl ClientError {
    /// The numeric service rejection code when the server answered with `ResponsePayload::Error`.
    pub fn server_protocol_code(&self) -> Option<u32> {
        match self {
            Self::ServerProtocolError { code, .. } => Some(*code),
            Self::ConfigRevisionConflict { .. } => Some(ERROR_CODE_CONFIG_REVISION_CONFLICT),
            _ => None,
        }
    }

    /// `true` when the service is reachable and healthy but speaks another protocol version, so a
    /// frontend can distinguish "service not running" from "service needs updating".
    pub fn is_protocol_incompatible(&self) -> bool {
        matches!(
            self,
            ClientError::IncompatibleProtocolVersion { .. } | ClientError::HandshakeRejected { .. }
        )
    }

    /// `true` when the connected Windows account lacks the rights the request needs.
    pub fn is_unauthorized(&self) -> bool {
        matches!(self, ClientError::Unauthorized { .. })
    }

    /// `true` when a configuration submission was refused because its base revision was
    /// superseded, so the caller should re-read the configuration instead of treating the
    /// service as unreachable.
    pub fn is_config_revision_conflict(&self) -> bool {
        matches!(self, ClientError::ConfigRevisionConflict { .. })
    }
}

pub struct CairnClient {
    stream: FramedPipeStream<NamedPipeClient>,
    io_timeout: Duration,
    poisoned: bool,
    server_protocol_version: u32,
    caller_is_admin: bool,
}

impl std::fmt::Debug for CairnClient {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("CairnClient")
            .field("io_timeout", &self.io_timeout)
            .field("poisoned", &self.poisoned)
            .field("server_protocol_version", &self.server_protocol_version)
            .field("caller_is_admin", &self.caller_is_admin)
            .finish_non_exhaustive()
    }
}

impl CairnClient {
    pub(crate) const DEFAULT_IO_TIMEOUT: Duration = BASE_IO_TIMEOUT;

    /// Connects to the running Cairn service and negotiates the protocol version.
    pub async fn connect() -> Result<Self, ClientError> {
        Self::connect_to(PIPE_NAME).await
    }

    /// Connects to a specific pipe name. Development runs and integration tests serve a pipe other
    /// than the installed service's, and must exercise the same handshake and authorization path.
    pub async fn connect_to(pipe_name: &str) -> Result<Self, ClientError> {
        Self::connect_to_with_timeout(pipe_name, Self::DEFAULT_IO_TIMEOUT).await
    }

    /// Connects with one deadline covering both the handshake and later request exchanges.
    pub async fn connect_to_with_timeout(
        pipe_name: &str,
        io_timeout: Duration,
    ) -> Result<Self, ClientError> {
        let max_retries = 10;
        let deadline = Instant::now().checked_add(io_timeout);
        let mut delay = Duration::from_millis(50);
        let mut attempt = 0;

        loop {
            match Self::open_pipe_to(pipe_name) {
                Ok(pipe) => {
                    let mut client = Self {
                        stream: FramedPipeStream::new(pipe),
                        io_timeout,
                        poisoned: false,
                        server_protocol_version: 0,
                        caller_is_admin: false,
                    };
                    let remaining = deadline
                        .map_or(io_timeout, |d| d.saturating_duration_since(Instant::now()));
                    if remaining.is_zero() {
                        return Err(ClientError::Timeout);
                    }
                    client.hello_with_timeout(remaining).await?;
                    return Ok(client);
                }
                Err(e) => {
                    if !pipe_is_busy(&e) {
                        return Err(ClientError::ConnectFailed(e));
                    }
                    attempt += 1;
                    let remaining = deadline
                        .map_or(io_timeout, |d| d.saturating_duration_since(Instant::now()));
                    if attempt >= max_retries || remaining.is_zero() {
                        return Err(ClientError::ConnectFailed(e));
                    }
                    tokio::time::sleep(delay.min(remaining)).await;
                    delay = (delay * 2).min(Duration::from_millis(500));
                }
            }
        }
    }

    fn open_pipe_to(pipe_name: &str) -> std::io::Result<NamedPipeClient> {
        #[cfg(windows)]
        {
            use windows_sys::Win32::Storage::FileSystem::{
                SECURITY_IMPERSONATION, SECURITY_SQOS_PRESENT,
            };
            // See docs/engineering/ipc-security.md#3-授权与协议
            ClientOptions::new()
                .security_qos_flags(SECURITY_IMPERSONATION | SECURITY_SQOS_PRESENT)
                .open(pipe_name)
        }
        #[cfg(not(windows))]
        {
            ClientOptions::new().open(pipe_name)
        }
    }

    /// Protocol version reported by the service during the handshake (0 before `hello`).
    pub fn server_protocol_version(&self) -> u32 {
        self.server_protocol_version
    }

    /// Whether the service classified *this process* as administrator or SYSTEM, derived from the
    /// access token on the server side. The service gates `admin_only_query` and other privileged
    /// requests on this identity.
    pub fn caller_is_admin(&self) -> bool {
        self.caller_is_admin
    }

    /// `true` when a completed or interrupted exchange left the stream unusable, so the
    /// connection must be discarded instead of reused.
    pub fn is_poisoned(&self) -> bool {
        self.poisoned
    }

    pub(crate) async fn hello_with_timeout(
        &mut self,
        timeout: Duration,
    ) -> Result<Envelope<ResponsePayload>, ClientError> {
        let pid = std::process::id();
        let resp = self
            .send_request_with_timeout(
                &ClientRequest::Hello {
                    client_protocol_version: PROTOCOL_VERSION as u32,
                    pid,
                },
                timeout,
            )
            .await?;

        match &resp.payload {
            ResponsePayload::HelloAck {
                server_protocol_version,
                caller_is_admin,
            } => {
                if *server_protocol_version != PROTOCOL_VERSION as u32 {
                    return Err(ClientError::IncompatibleProtocolVersion {
                        server_protocol_version: *server_protocol_version,
                        client_protocol_version: u32::from(PROTOCOL_VERSION),
                    });
                }
                self.server_protocol_version = *server_protocol_version;
                self.caller_is_admin = *caller_is_admin;
                Ok(resp)
            }
            _ => Err(ClientError::UnexpectedResponse),
        }
    }

    fn service_error(code: u32, message: String) -> ClientError {
        match code {
            ERROR_CODE_PROTOCOL_VERSION_MISMATCH | ERROR_CODE_HANDSHAKE_REQUIRED => {
                ClientError::HandshakeRejected { message }
            }
            ERROR_CODE_UNAUTHORIZED | ERROR_CODE_ADMIN_ONLY_QUERY => {
                ClientError::Unauthorized { message }
            }
            ERROR_CODE_CONFIG_REVISION_CONFLICT => ClientError::ConfigRevisionConflict { message },
            other => ClientError::ServerProtocolError {
                code: other,
                message,
            },
        }
    }

    /// Sends a query request and retrieves the first page of results.
    ///
    /// `defaults` carries the UI match toggles and the hidden/system filter as query-wide
    /// defaults; they are not part of `raw_query`. `source_scope` restricts the search to one
    /// indexed source; `None` searches every indexed source.
    pub async fn query(
        &mut self,
        query_id: u64,
        raw_query: &str,
        defaults: QueryDefaults,
        sort_spec: &SortSpec,
        first_page_limit: usize,
        source_scope: Option<SourceId>,
    ) -> Result<Envelope<ResponsePayload>, ClientError> {
        let envelope = self
            .send_request(&ClientRequest::Query {
                query_id,
                raw_query: raw_query.to_string(),
                defaults,
                sort_spec: sort_spec.clone(),
                first_page_limit,
                source_scope,
            })
            .await?;
        match &envelope.payload {
            ResponsePayload::QueryResult {
                query_id: echoed, ..
            } => {
                Self::expect_echoed("query_id", query_id, echoed)?;
                Ok(envelope)
            }
            _ => Err(ClientError::UnexpectedResponse),
        }
    }

    /// Cancels an in-flight query by id.
    ///
    /// The request must travel on its own connection: the service answers each connection in
    /// order, so a cancel queued behind the query it targets would not be read until that query
    /// finished.
    pub async fn cancel(
        &mut self,
        query_id: u64,
    ) -> Result<Envelope<ResponsePayload>, ClientError> {
        let envelope = self
            .send_request(&ClientRequest::Cancel { query_id })
            .await?;
        Self::expect_variant(envelope, |payload| {
            matches!(payload, ResponsePayload::CancelAck)
        })
    }

    pub async fn get_rows(
        &mut self,
        session_id: u64,
        offset: usize,
        limit: usize,
    ) -> Result<Envelope<ResponsePayload>, ClientError> {
        let envelope = self
            .send_request(&ClientRequest::GetRows {
                session_id,
                offset,
                limit,
            })
            .await?;
        match &envelope.payload {
            ResponsePayload::RowsResult {
                session_id: echoed_session,
                offset: echoed_offset,
                ..
            } => {
                Self::expect_echoed("session_id", session_id, echoed_session)?;
                Self::expect_echoed("offset", offset, echoed_offset)?;
                Ok(envelope)
            }
            _ => Err(ClientError::UnexpectedResponse),
        }
    }

    /// Reads the current state of every volume the service indexes. The state rides in the
    /// envelope's volume list; the payload only acknowledges the read.
    pub async fn get_status(&mut self) -> Result<Envelope<ResponsePayload>, ClientError> {
        let envelope = self.send_request(&ClientRequest::GetStatus).await?;
        Self::expect_variant(envelope, |payload| {
            matches!(payload, ResponsePayload::StatusAck)
        })
    }

    /// Waits on this connection until the service's [`IndexCursor`] differs from `since`, or until
    /// `timeout_ms` (clamped to [`MAX_WAIT_FOR_INDEX_CHANGE_MS`]) elapses. The call extends its
    /// read deadline by the clamped wait window so transport timeout does not cut the wait short.
    pub async fn wait_for_index_change(
        &mut self,
        since: IndexCursor,
        timeout_ms: u32,
    ) -> Result<Envelope<ResponsePayload>, ClientError> {
        let clamped_ms = timeout_ms.min(MAX_WAIT_FOR_INDEX_CHANGE_MS);
        let deadline = self
            .io_timeout
            .saturating_add(Duration::from_millis(u64::from(clamped_ms)));
        let envelope = self
            .send_request_with_timeout(
                &ClientRequest::WaitForIndexChange {
                    since,
                    timeout_ms: clamped_ms,
                },
                deadline,
            )
            .await?;
        Self::expect_variant(envelope, |payload| {
            matches!(payload, ResponsePayload::IndexRevision { .. })
        })
    }

    /// Reads the content-index lifecycle, including backfill progress and the last error.
    pub async fn get_content_index_status(
        &mut self,
    ) -> Result<Envelope<ResponsePayload>, ClientError> {
        let envelope = self
            .send_request(&ClientRequest::GetContentIndexStatus)
            .await?;
        Self::expect_variant(envelope, |payload| {
            matches!(payload, ResponsePayload::ContentIndexStatus { .. })
        })
    }

    pub async fn clear_content_index(&mut self) -> Result<Envelope<ResponsePayload>, ClientError> {
        let envelope = self.send_request(&ClientRequest::ClearContentIndex).await?;
        Self::expect_variant(envelope, |payload| {
            matches!(payload, ResponsePayload::ClearContentIndexAck { .. })
        })
    }

    pub async fn rescan(
        &mut self,
        volume_id: Option<u16>,
    ) -> Result<Envelope<ResponsePayload>, ClientError> {
        let envelope = self
            .send_request(&ClientRequest::Rescan { volume_id })
            .await?;
        match &envelope.payload {
            ResponsePayload::RescanAck {
                volume_id: echoed, ..
            } => {
                Self::expect_echoed("volume_id", volume_id, echoed)?;
                Ok(envelope)
            }
            _ => Err(ClientError::UnexpectedResponse),
        }
    }

    /// Lists all active indexed sources (NTFS volumes and folder sources).
    pub async fn get_sources(&mut self) -> Result<Envelope<ResponsePayload>, ClientError> {
        let envelope = self.send_request(&ClientRequest::GetSources).await?;
        Self::expect_variant(envelope, |payload| {
            matches!(payload, ResponsePayload::SourcesResult { .. })
        })
    }

    /// Registers a folder path as an indexed folder source and persists the configuration.
    pub async fn add_folder_source(
        &mut self,
        path: &str,
    ) -> Result<Envelope<ResponsePayload>, ClientError> {
        let envelope = self
            .send_request(&ClientRequest::AddFolderSource {
                path: path.to_string(),
            })
            .await?;
        Self::expect_variant(envelope, |payload| {
            matches!(payload, ResponsePayload::SourcesResult { .. })
        })
    }

    /// Unregisters a folder source by path and persists the configuration.
    pub async fn remove_folder_source(
        &mut self,
        path: &str,
    ) -> Result<Envelope<ResponsePayload>, ClientError> {
        let envelope = self
            .send_request(&ClientRequest::RemoveFolderSource {
                path: path.to_string(),
            })
            .await?;
        Self::expect_variant(envelope, |payload| {
            matches!(payload, ResponsePayload::SourcesResult { .. })
        })
    }

    pub async fn rescan_source(
        &mut self,
        source_id: SourceId,
    ) -> Result<Envelope<ResponsePayload>, ClientError> {
        let envelope = self
            .send_request(&ClientRequest::RescanSource { source_id })
            .await?;
        match &envelope.payload {
            ResponsePayload::RescanSourceAck {
                source_id: echoed, ..
            } => {
                Self::expect_echoed("source_id", source_id, echoed)?;
                Ok(envelope)
            }
            _ => Err(ClientError::UnexpectedResponse),
        }
    }

    pub async fn get_property_index_status(
        &mut self,
    ) -> Result<Envelope<ResponsePayload>, ClientError> {
        let envelope = self
            .send_request(&ClientRequest::GetPropertyIndexStatus)
            .await?;
        Self::expect_variant(envelope, |payload| {
            matches!(payload, ResponsePayload::PropertyIndexStatus { .. })
        })
    }

    /// Enables or disables extended-property indexing and persists the setting.
    pub async fn set_property_index_enabled(
        &mut self,
        enabled: bool,
    ) -> Result<Envelope<ResponsePayload>, ClientError> {
        let envelope = self
            .send_request(&ClientRequest::SetPropertyIndexEnabled { enabled })
            .await?;
        Self::expect_variant(envelope, |payload| {
            matches!(payload, ResponsePayload::PropertyIndexStatus { .. })
        })
    }

    /// Reads bounded index journal entries recorded strictly after `after_seq`.
    pub async fn get_index_journal(
        &mut self,
        after_seq: u64,
        limit: usize,
    ) -> Result<Envelope<ResponsePayload>, ClientError> {
        let envelope = self
            .send_request(&ClientRequest::GetIndexJournal { after_seq, limit })
            .await?;
        Self::expect_variant(envelope, |payload| {
            matches!(payload, ResponsePayload::IndexJournalResult { .. })
        })
    }

    /// Enables or disables bounded index journal recording and persists the setting.
    pub async fn set_index_journal_enabled(
        &mut self,
        enabled: bool,
    ) -> Result<Envelope<ResponsePayload>, ClientError> {
        let envelope = self
            .send_request(&ClientRequest::SetIndexJournalEnabled { enabled })
            .await?;
        Self::expect_variant(envelope, |payload| {
            matches!(payload, ResponsePayload::IndexJournalStatus { .. })
        })
    }

    /// Retrieves service configuration TOML string.
    pub async fn get_config(&mut self) -> Result<Envelope<ResponsePayload>, ClientError> {
        let envelope = self.send_request(&ClientRequest::GetConfig).await?;
        Self::expect_variant(envelope, |payload| {
            matches!(payload, ResponsePayload::ConfigResult { .. })
        })
    }

    /// Submits a full service configuration to the service.
    ///
    /// Index configuration is a local-user operation: the service validates the document, persists
    /// it with its SYSTEM/Administrators descriptor and applies it without a UAC prompt.
    /// `expected_revision` must be the revision `ConfigResult` returned for the document this
    /// submission is based on; when another writer has since changed the configuration the
    /// service refuses the submission with [`ClientError::ConfigRevisionConflict`] and the
    /// document is not applied. `Ok((false, message))` carries a policy refusal (a standard
    /// user changing `admin_only_query`, for example) or an invalid document.
    pub async fn submit_service_config(
        &mut self,
        config_toml: &str,
        expected_revision: u64,
    ) -> Result<(bool, String), ClientError> {
        let envelope = self
            .send_request(&ClientRequest::SetConfig {
                config_toml: config_toml.to_string(),
                expected_revision,
            })
            .await?;
        match envelope.payload {
            ResponsePayload::SetConfigAck { success, message } => Ok((success, message)),
            _ => Err(ClientError::UnexpectedResponse),
        }
    }

    pub(crate) fn expect_variant(
        envelope: Envelope<ResponsePayload>,
        accepted: impl FnOnce(&ResponsePayload) -> bool,
    ) -> Result<Envelope<ResponsePayload>, ClientError> {
        if accepted(&envelope.payload) {
            Ok(envelope)
        } else {
            Err(ClientError::UnexpectedResponse)
        }
    }

    pub(crate) fn expect_echoed<T: PartialEq + std::fmt::Debug>(
        field: &'static str,
        requested: T,
        echoed: &T,
    ) -> Result<(), ClientError> {
        if *echoed == requested {
            Ok(())
        } else {
            Err(ClientError::ResponseMismatch {
                detail: format!("{field}: requested {requested:?}, service echoed {echoed:?}"),
            })
        }
    }

    /// Sends one request frame and reads the matching response envelope.
    ///
    /// A service-level `ResponsePayload::Error` reply is reported through
    /// `ClientError::service_error` classification; payload validation against the request
    /// variant is left to the typed helpers in this module.
    pub async fn send_request(
        &mut self,
        req: &ClientRequest,
    ) -> Result<Envelope<ResponsePayload>, ClientError> {
        self.send_request_with_timeout(req, self.io_timeout).await
    }

    async fn send_request_with_timeout(
        &mut self,
        req: &ClientRequest,
        timeout: Duration,
    ) -> Result<Envelope<ResponsePayload>, ClientError> {
        if self.poisoned {
            return Err(ClientError::ConnectionPoisoned);
        }
        if let Err(error) = self.stream.stage_frame(PROTOCOL_VERSION, req) {
            self.stream.discard_staged_frame();
            return Err(ClientError::Codec(error));
        }
        self.poisoned = true;
        let exchange = tokio::time::timeout(timeout, async {
            self.stream
                .write_staged_frame()
                .await
                .map_err(ClientError::ConnectFailed)?;
            self.read_response_inner().await
        })
        .await;
        let envelope = match exchange {
            Ok(Ok(envelope)) => {
                self.poisoned = false;
                envelope
            }
            Ok(Err(error)) => {
                self.poisoned = true;
                return Err(error);
            }
            Err(_) => {
                self.poisoned = true;
                self.stream.discard_staged_frame();
                self.stream.reset_read_buf();
                return Err(ClientError::Timeout);
            }
        };
        if let ResponsePayload::Error { code, message } = envelope.payload {
            return Err(Self::service_error(code, message));
        }
        Ok(envelope)
    }

    async fn read_response_inner(&mut self) -> Result<Envelope<ResponsePayload>, ClientError> {
        let mut temp_buf = [0u8; 8192];
        loop {
            match self.stream.try_decode::<Envelope<ResponsePayload>>() {
                Ok(Some(envelope)) => return Ok(envelope),
                Ok(None) => {}
                Err(CodecError::IncompatibleVersion { received }) => {
                    self.stream.reset_read_buf();
                    return Err(ClientError::IncompatibleProtocolVersion {
                        server_protocol_version: u32::from(received),
                        client_protocol_version: u32::from(PROTOCOL_VERSION),
                    });
                }
                Err(other) => {
                    self.stream.reset_read_buf();
                    return Err(ClientError::Codec(other));
                }
            }

            match self.stream.read_more(&mut temp_buf).await {
                Ok(0) => {
                    self.stream.reset_read_buf();
                    return Err(ClientError::ConnectionClosed);
                }
                Ok(_) => {}
                Err(error) => {
                    self.stream.reset_read_buf();
                    return Err(ClientError::ConnectFailed(error));
                }
            }
        }
    }
}

#[cfg(test)]
#[path = "../../tests/cairn-client/client/tests.rs"]
mod tests;
