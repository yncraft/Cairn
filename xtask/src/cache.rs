// Cairn - High-performance Windows file search engine
// Copyright (c) 2026 Cairn Contributors
// SPDX-License-Identifier: Apache-2.0

mod r2;
mod r2_store;
mod r2_xml;

use r2::R2Client;

const WRITE_LIMIT_BYTES: u64 = 8_000_000_000;
const GC_TARGET_BYTES: u64 = 7_500_000_000;

#[derive(Clone, Debug, Eq, PartialEq)]
struct ListedObject {
    key: String,
    size: u64,
    last_modified: String,
}

#[derive(Clone, Debug, Eq, PartialEq)]
struct DeleteFailure {
    key: String,
    code: String,
}

#[derive(Clone, Debug, Default, Eq, PartialEq)]
struct DeleteObjectsResult {
    deleted_keys: Vec<String>,
    failures: Vec<DeleteFailure>,
}

fn plan(mut inventory: Vec<ListedObject>, purge: bool) -> Vec<ListedObject> {
    let mut total: u64 = inventory.iter().map(|item| item.size).sum();
    if !purge && total < WRITE_LIMIT_BYTES {
        return Vec::new();
    }
    inventory.retain(|item| item.key.starts_with("forge/"));
    inventory.sort_unstable_by(|a, b| a.last_modified.cmp(&b.last_modified));
    let mut selected = Vec::new();
    for item in inventory {
        if !purge && total <= GC_TARGET_BYTES {
            break;
        }
        total -= item.size;
        selected.push(item);
    }
    selected
}

pub(crate) fn maintain(purge: bool, dry_run: bool) -> Result<(), String> {
    let config = |name: &str| std::env::var(name).map_err(|err| format!("{name}: {err}"));
    let client = R2Client::new(
        &config("FORGE_STORE_S3_ENDPOINT")?,
        &config("FORGE_STORE_S3_BUCKET")?,
        &config("FORGE_STORE_S3_ACCESS_KEY_ID")?,
        &config("FORGE_STORE_S3_SECRET_ACCESS_KEY")?,
    )?;
    let inventory = client.inventory()?;
    let total: u64 = inventory.iter().map(|item| item.size).sum();
    let selected = plan(inventory, purge);
    let bytes: u64 = selected.iter().map(|item| item.size).sum();
    println!(
        "Bucket: {total} bytes. Selected under forge/: {} objects, {bytes} bytes.",
        selected.len()
    );
    if !dry_run {
        for chunk in selected.chunks(1000) {
            let keys: Vec<_> = chunk.iter().map(|item| item.key.clone()).collect();
            let result = client.delete_objects(&keys)?;
            if !result.failures.is_empty() || result.deleted_keys.len() != keys.len() {
                return Err(format!(
                    "R2 removed {} of {} selected objects",
                    result.deleted_keys.len(),
                    keys.len()
                ));
            }
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use r2::{SignRequest, canonical_request_for_test, fixed_time, hmac_sha256_for_tests};
    use r2_xml::{parse_delete_objects, parse_list_objects};
    use std::collections::BTreeMap;

    #[test]
    fn the_whole_bucket_counts_but_only_forge_objects_can_be_deleted() {
        let item = |key: &str, day: &str, size| ListedObject {
            key: key.to_owned(),
            last_modified: day.to_owned(),
            size,
        };
        let inventory = vec![
            item("ci-cache/other", "01", 6_000_000_000),
            item("forge/new", "03", 1_000_000_000),
            item("forge/old", "02", 1_000_000_000),
            item("forge-backup/other", "01", 1),
        ];
        assert!(plan(inventory[..2].to_vec(), false).is_empty());
        let gc = plan(inventory.clone(), false);
        assert_eq!(gc.len(), 1);
        assert_eq!(gc[0].key, "forge/old");
        let all = plan(inventory, true);
        assert_eq!(
            all.iter().map(|item| item.key.as_str()).collect::<Vec<_>>(),
            ["forge/old", "forge/new"]
        );
    }

    #[test]
    fn sigv4_signing_formats_paths_queries_and_headers() {
        let headers = BTreeMap::from([("x-amz-meta-lock-hash".to_string(), "abc".to_string())]);
        let (path, signed_headers) = canonical_request_for_test(
            "https://example.r2.cloudflarestorage.com/",
            "my bucket",
            "AKID",
            "SECRET",
            SignRequest {
                method: "GET",
                key: "target/pr/windows-lint.tar.zst",
                query: &[("partNumber", "2"), ("uploadId", "a b")],
                headers: &headers,
                body: b"",
                now: fixed_time(1_700_000_000),
            },
        );
        assert_eq!(
            path,
            "/my%20bucket/target/pr/windows-lint.tar.zst?partNumber=2&uploadId=a%20b"
        );
        assert_eq!(signed_headers["x-amz-date"], "20231114T221320Z");
        assert_eq!(
            signed_headers["x-amz-content-sha256"],
            "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855"
        );
        let authorization = &signed_headers["authorization"];
        assert!(
            authorization.contains("Credential=AKID/20231114/auto/s3/aws4_request"),
            "{authorization}"
        );
        assert!(
            authorization.contains(
                "SignedHeaders=host;x-amz-content-sha256;x-amz-date;x-amz-meta-lock-hash"
            ),
            "{authorization}"
        );
        let digest = hmac_sha256_for_tests(b"Jefe", b"what do ya want for nothing?");
        assert_eq!(
            r2::hex_lower(&digest),
            "5bdcc146bf60754e6a042426089575c75a003f089d2739839dec58b964ec3843"
        );
    }

    #[test]
    fn r2_xml_parsers_handle_entities_deleted_and_failed_keys() {
        let xml = r#"<?xml version="1.0" encoding="UTF-8"?>
<ListBucketResult>
  <Contents><Key>ci-cache/a&amp;b.tar.zst</Key><Size>42</Size><LastModified>2026-12-18T16:08:31.000Z</LastModified></Contents>
  <Contents><Key>ci-cache/second.tar.zst</Key><Size>7</Size><LastModified>2026-12-17T16:08:31.000Z</LastModified></Contents>
  <IsTruncated>true</IsTruncated>
  <NextContinuationToken>token&amp;1</NextContinuationToken>
</ListBucketResult>"#;
        let page = parse_list_objects(xml).expect("list page");
        assert_eq!(page.next.as_deref(), Some("token&1"));
        let items = page.items;
        assert_eq!(items.len(), 2);
        assert_eq!(items[0].key, "ci-cache/a&b.tar.zst");
        assert_eq!(items[0].size, 42);
        assert_eq!(items[1].key, "ci-cache/second.tar.zst");
        assert_eq!(items[1].size, 7);

        let delete_xml = r#"<DeleteResult>
<Deleted><Key>a</Key></Deleted>
<Deleted><Key>not-requested</Key></Deleted>
<Error><Key>b</Key><Code>AccessDenied</Code></Error>
</DeleteResult>"#;
        let requested = vec!["a".to_string(), "b".to_string(), "c".to_string()];
        let (deleted, failures) = parse_delete_objects(delete_xml, &requested);
        assert_eq!(deleted, vec!["a".to_string()]);
        assert!(
            failures
                .iter()
                .any(|failure| failure.key == "b" && failure.code == "AccessDenied")
        );
        assert!(!deleted.contains(&"not-requested".to_string()));
    }

    #[test]
    fn inventory_rejects_partial_pages_instead_of_undercounting_usage() {
        for xml in [
            "<ListBucketResult><IsTruncated>false</IsTruncated>",
            "<ListBucketResult><IsTruncated>true</IsTruncated></ListBucketResult>",
            "<ListBucketResult><Contents><Key>a</Key><Size>?</Size></Contents><IsTruncated>false</IsTruncated></ListBucketResult>",
            "<ListBucketResult><Contents><Key>a</Key></Contents><IsTruncated>false</IsTruncated></ListBucketResult>",
        ] {
            assert!(parse_list_objects(xml).is_err(), "{xml}");
        }
    }
}
