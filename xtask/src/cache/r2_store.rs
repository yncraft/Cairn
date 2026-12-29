// Cairn - High-performance Windows file search engine
// Copyright (c) 2026 Cairn Contributors
// SPDX-License-Identifier: Apache-2.0

use super::r2::R2Client;
use super::r2_xml::{escape_xml, parse_delete_objects, parse_list_objects};
use super::{DeleteFailure, DeleteObjectsResult, ListedObject};
use base64::Engine as _;
use base64::engine::general_purpose::STANDARD as BASE64;
use md5::{Digest as _, Md5};
use std::collections::{BTreeMap, BTreeSet};

impl R2Client {
    pub(super) fn inventory(&self) -> Result<Vec<ListedObject>, String> {
        let mut items = Vec::new();
        let mut continuation_token = String::new();
        loop {
            let mut query = vec![("list-type", "2"), ("max-keys", "1000")];
            if !continuation_token.is_empty() {
                query.push(("continuation-token", continuation_token.as_str()));
            }
            let response = self.raw_request("GET", "", &query, &BTreeMap::new(), &[], 30_000)?;
            if response.status != 200 {
                return Err(format!(
                    "R2 ListObjectsV2 failed with HTTP {}",
                    response.status
                ));
            }
            let xml = std::str::from_utf8(&response.body).map_err(|error| error.to_string())?;
            let page = parse_list_objects(xml)?;
            items.extend(page.items);
            let Some(next) = page.next else { break };
            if next == continuation_token {
                return Err("Repeated R2 continuation token".into());
            }
            continuation_token = next;
        }
        Ok(items)
    }

    pub(super) fn delete_objects(&self, keys: &[String]) -> Result<DeleteObjectsResult, String> {
        if keys.is_empty() {
            return Ok(DeleteObjectsResult::default());
        }
        let mut xml = String::from("<Delete><Quiet>false</Quiet>");
        for key in keys {
            xml.push_str(&format!("<Object><Key>{}</Key></Object>", escape_xml(key)));
        }
        xml.push_str("</Delete>");
        let body = xml.into_bytes();
        let content_md5 = BASE64.encode(Md5::digest(&body));
        let mut headers = BTreeMap::new();
        headers.insert("content-type".to_string(), "application/xml".to_string());
        headers.insert("content-md5".to_string(), content_md5);
        let response = self.raw_request("POST", "", &[("delete", "")], &headers, &body, 60_000)?;
        if response.status != 200 {
            return Err(format!(
                "R2 DeleteObjects failed with HTTP {}",
                response.status
            ));
        }
        let text = String::from_utf8_lossy(&response.body);
        let (deleted_keys, mut failures) = parse_delete_objects(&text, keys);
        let deleted_set = deleted_keys.iter().cloned().collect::<BTreeSet<_>>();
        let failed_set = failures
            .iter()
            .map(|failure| failure.key.clone())
            .collect::<BTreeSet<_>>();
        for key in keys {
            if !deleted_set.contains(key) && !failed_set.contains(key) {
                failures.push(DeleteFailure {
                    key: key.clone(),
                    code: "MissingFromResponse".to_string(),
                });
            }
        }
        Ok(DeleteObjectsResult {
            deleted_keys,
            failures,
        })
    }
}
