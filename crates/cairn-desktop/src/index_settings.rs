// Cairn - High-performance Windows file search engine
// Copyright (c) 2026 Cairn Contributors
// SPDX-License-Identifier: Apache-2.0

#![forbid(unsafe_code)]

use cairn_client::{ClientError, ServiceSession};
use cairn_protocol::message::ResponsePayload;
use serde::Deserialize;

#[derive(Debug, Deserialize)]
pub struct IndexSettings {
    pub content_index_enabled: bool,
    pub property_index_enabled: bool,
}

#[derive(Debug, thiserror::Error)]
pub enum SettingsError {
    #[error(transparent)]
    Client(#[from] ClientError),
    #[error("{0}")]
    Refused(String),
    #[error(transparent)]
    Read(#[from] toml::de::Error),
    #[error(transparent)]
    Encode(#[from] toml::ser::Error),
}

async fn live_config(session: &ServiceSession) -> Result<(String, u64), ClientError> {
    match session.get_config().await?.payload {
        ResponsePayload::ConfigResult {
            config_toml,
            revision,
        } => Ok((config_toml, revision)),
        _ => Err(ClientError::UnexpectedResponse),
    }
}

pub async fn read(session: &ServiceSession) -> Result<IndexSettings, SettingsError> {
    let (document, _) = live_config(session).await?;
    Ok(toml::from_str(&document)?)
}

fn edit_content(document: &str, enabled: bool) -> Result<String, SettingsError> {
    let mut settings = document.parse::<toml::Table>()?;
    settings.insert(
        "content_index_enabled".to_string(),
        toml::Value::Boolean(enabled),
    );
    Ok(toml::to_string_pretty(&settings)?)
}

fn acknowledgement(reply: Result<(bool, String), ClientError>) -> Result<(), SettingsError> {
    match reply? {
        (true, _) => Ok(()),
        (false, reason) => Err(SettingsError::Refused(reason)),
    }
}

pub async fn set_content(session: &ServiceSession, enabled: bool) -> Result<(), SettingsError> {
    let (document, revision) = live_config(session).await?;
    let updated = edit_content(&document, enabled)?;
    acknowledgement(session.submit_service_config(&updated, revision).await)
}

pub async fn clear_content(session: &ServiceSession) -> Result<(), SettingsError> {
    match session.clear_content_index().await?.payload {
        ResponsePayload::ClearContentIndexAck { success: true } => Ok(()),
        ResponsePayload::ClearContentIndexAck { success: false } => Err(SettingsError::Refused(
            "The service did not accept the content index clear".into(),
        )),
        _ => Err(ClientError::UnexpectedResponse.into()),
    }
}

#[cfg(test)]
#[path = "../../tests/cairn-desktop/index_settings/tests.rs"]
mod tests;
