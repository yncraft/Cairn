// Cairn - High-performance Windows file search engine
// Copyright (c) 2026 Cairn Contributors
// SPDX-License-Identifier: Apache-2.0

use super::staging::secure_staging_root;
use super::{explorer_executable, push_user_data_dirs, remove_retired_data_of};
use crate::identity::{APP_ID, PRODUCT_DIR_NAME};
use std::path::{Path, PathBuf};

fn app_data(profile: &Path, store: &str) -> PathBuf {
    profile.join("AppData").join(store)
}

#[test]
fn cleanup_expires_payloads_after_a_day_and_only_setup_logs_after_a_week() -> std::io::Result<()> {
    use std::fs::{self, OpenOptions};
    use std::os::windows::fs::OpenOptionsExt;
    use std::time::{Duration, SystemTime};
    use windows_sys::Win32::Storage::FileSystem::{
        FILE_FLAG_BACKUP_SEMANTICS, FILE_WRITE_ATTRIBUTES,
    };

    let temp = tempfile::tempdir()?;
    let root = temp.path();
    let now = SystemTime::now();
    let age = |path: &Path, days: u64| {
        OpenOptions::new()
            .access_mode(FILE_WRITE_ATTRIBUTES)
            .custom_flags(FILE_FLAG_BACKUP_SEMANTICS)
            .open(path)?
            .set_modified(now - Duration::from_secs(days * 24 * 60 * 60))
    };
    for name in ["payload-old", "payload-active", "other"] {
        fs::create_dir(root.join(name))?;
        fs::write(root.join(name).join("setup.msi"), b"payload")?;
    }
    age(&root.join("payload-old"), 2)?;
    age(&root.join("other"), 8)?;
    super::sweep_stale_staging(root);
    assert!(!root.join("payload-old").try_exists()?);
    assert!(root.join("payload-active/setup.msi").is_file());
    assert!(root.join("other/setup.msi").is_file());

    for (name, days) in [
        ("CairnSetup-old.log", 8),
        ("CairnSetup-recent.log", 2),
        ("other.log", 8),
    ] {
        fs::write(root.join(name), b"log")?;
        age(&root.join(name), days)?;
    }
    super::sweep_old_logs(root);
    assert!(!root.join("CairnSetup-old.log").try_exists()?);
    assert!(root.join("CairnSetup-recent.log").is_file());
    assert!(root.join("other.log").is_file());
    Ok(())
}

#[test]
fn every_profile_contributes_its_roaming_and_local_data_once() {
    let mut dirs = Vec::new();
    let profile = Path::new(r"C:\Users\Alice");
    push_user_data_dirs(&mut dirs, profile);
    push_user_data_dirs(&mut dirs, profile);
    let expected = [
        app_data(profile, "Roaming").join(PRODUCT_DIR_NAME),
        app_data(profile, "Roaming").join(APP_ID),
        app_data(profile, "Local").join(PRODUCT_DIR_NAME),
        app_data(profile, "Local").join(APP_ID),
    ]
    .map(|target| (profile.to_path_buf(), target));
    assert_eq!(dirs, expected);
}

#[test]
fn retired_data_goes_and_the_updater_downloads_stay() {
    let temp = tempfile::tempdir().expect("temp dir");
    let profile = temp.path().join("Alice");
    let settings = app_data(&profile, "Roaming")
        .join(PRODUCT_DIR_NAME)
        .join("settings.toml");
    let logs = app_data(&profile, "Local")
        .join(PRODUCT_DIR_NAME)
        .join("logs");
    let updater_file = app_data(&profile, "Local")
        .join(PRODUCT_DIR_NAME)
        .join("updates")
        .join("CairnSetup.exe");
    std::fs::create_dir_all(settings.parent().unwrap()).unwrap();
    std::fs::create_dir_all(&logs).unwrap();
    std::fs::create_dir_all(updater_file.parent().unwrap()).unwrap();
    std::fs::write(&settings, b"theme = \"dark\"").unwrap();
    std::fs::write(logs.join("app.log"), b"line").unwrap();
    std::fs::write(&updater_file, b"MZ").unwrap();

    let failures = remove_retired_data_of(&[("Alice".to_string(), profile)]);

    assert_eq!(failures, Vec::<String>::new());
    assert!(
        !settings.exists(),
        "the preferences of the replaced version go"
    );
    assert!(!logs.exists(), "the logs of the replaced version go");
    assert!(
        !settings.parent().unwrap().exists(),
        "a preferences folder left empty goes with them"
    );
    assert!(
        updater_file.is_file(),
        "the updater still reads its downloads"
    );
}

#[test]
fn preferences_the_replaced_version_still_holds_are_reported() {
    use std::os::windows::fs::OpenOptionsExt;
    use windows_sys::Win32::Storage::FileSystem::FILE_SHARE_READ;

    let temp = tempfile::tempdir().expect("temp dir");
    let profile = temp.path().join("Alice");
    let settings = app_data(&profile, "Roaming")
        .join(PRODUCT_DIR_NAME)
        .join("settings.toml");
    std::fs::create_dir_all(settings.parent().unwrap()).unwrap();
    std::fs::write(&settings, b"theme = \"dark\"").unwrap();
    let _held = std::fs::OpenOptions::new()
        .read(true)
        .share_mode(FILE_SHARE_READ)
        .open(&settings)
        .unwrap();

    let failures = remove_retired_data_of(&[("Alice".to_string(), profile)]);

    assert_eq!(failures.len(), 1, "{failures:?}");
    assert!(
        failures[0].starts_with(&format!("{}:", settings.display())),
        "{}",
        failures[0]
    );
    assert!(settings.is_file(), "a file in use is never forced");
    assert!(settings.parent().unwrap().is_dir());
}

#[test]
fn opening_a_missing_cleanup_path_fails_instead_of_wrapping_invalid_handle() {
    let missing = Path::new(r"C:\CairnSetupMissingDir\missing.bin");
    match super::open_cleanup_handle(missing) {
        Ok(_) => panic!("opening a missing path must fail"),
        Err(err) => assert!(matches!(err.kind(), std::io::ErrorKind::NotFound)),
    }
    match super::staging::open_staging_directory(missing, false) {
        Ok(_) => panic!("opening a missing staging directory must fail"),
        Err(err) => assert!(matches!(err.kind(), std::io::ErrorKind::NotFound)),
    }
}

#[test]
#[ignore = "requires elevated Administrator privileges"]
fn staging_root_is_locked_to_administrators() {
    for precreated in [false, true] {
        let temp = tempfile::tempdir().expect("temp dir");
        let root = temp.path().join("CairnSetup");
        if precreated {
            std::fs::create_dir(&root).expect("create root");
        }
        secure_staging_root(&root).unwrap_or_else(|error| {
            panic!("staging ACL could not be applied (precreated={precreated}): {error}")
        });
        std::fs::write(root.join("probe"), b"ok")
            .expect("the elevated process keeps access to a staging root it has secured");

        for logs_precreated in [false, true] {
            let logs = root.join(if logs_precreated {
                "logs"
            } else {
                "logs-created"
            });
            if logs_precreated {
                std::fs::create_dir(&logs).expect("create logs");
            }
            secure_staging_root(&logs).unwrap_or_else(|error| {
                panic!(
                    "logs ACL could not be applied (root_precreated={precreated}, logs_precreated={logs_precreated}): {error}"
                )
            });
            std::fs::write(logs.join("probe.log"), b"ok")
                .expect("the elevated process keeps access to a logs directory it has secured");
        }
    }
}

#[test]
fn a_junction_cannot_be_used_as_a_staging_directory() {
    let temp = tempfile::tempdir().expect("temp dir");
    let target = temp.path().join("target");
    std::fs::create_dir(&target).expect("target dir");
    let link = temp.path().join("CairnSetup");
    let status = std::process::Command::new("cmd")
        .args(["/C", "mklink", "/J"])
        .arg(&link)
        .arg(&target)
        .status()
        .expect("run mklink");
    assert!(status.success(), "mklink /J failed with status {status}");
    let error = secure_staging_root(&link).expect_err("a junction must be rejected");
    assert!(
        error.to_string().contains("reparse point"),
        "the junction was not rejected as a reparse point: {error}"
    );
}

#[test]
fn the_shell_is_launched_by_absolute_path() {
    let explorer = explorer_executable();
    assert!(explorer.is_absolute(), "{}", explorer.display());
    assert_eq!(
        explorer.file_name(),
        Some(std::ffi::OsStr::new("explorer.exe"))
    );
}

#[test]
fn remove_dir_tree_safe_blocks_reparse_junction_and_removes_regular_subtrees() {
    let temp = tempfile::tempdir().expect("temp dir");
    let root = temp.path().join("Profile");
    let outside = temp.path().join("OutsideTarget");
    let outside_sentinel = outside.join("keep.txt");
    let data_dir = root.join("AppData").join("Local").join("Cairn");
    std::fs::create_dir_all(&outside).unwrap();
    std::fs::write(&outside_sentinel, b"do-not-delete").unwrap();
    std::fs::create_dir_all(data_dir.parent().unwrap()).unwrap();

    let status = std::process::Command::new("cmd")
        .args(["/C", "mklink", "/J"])
        .arg(&data_dir)
        .arg(&outside)
        .status()
        .expect("mklink /J");
    assert!(status.success(), "mklink failed: {status}");
    let err = super::remove_dir_tree_safe(&root, &data_dir).expect_err("junction refused");
    assert_eq!(err.kind(), std::io::ErrorKind::InvalidInput);
    assert!(outside_sentinel.exists());
    std::fs::remove_dir(&data_dir).unwrap();

    std::fs::create_dir_all(data_dir.join("sub")).unwrap();
    std::fs::write(data_dir.join("sub").join("cache.idx"), b"abc").unwrap();
    let nested_link = data_dir.join("child_link");
    let nested_status = std::process::Command::new("cmd")
        .args(["/C", "mklink", "/J"])
        .arg(&nested_link)
        .arg(&outside)
        .status()
        .expect("mklink nested");
    assert!(nested_status.success(), "nested mklink failed");
    super::remove_dir_tree_safe(&root, &data_dir).expect("regular data subtree removes safely");
    assert!(!data_dir.exists());
    assert!(outside_sentinel.exists());
}

#[test]
fn remove_dir_tree_safe_accepts_short_paths_and_still_blocks_junctions() {
    use windows_sys::Win32::Storage::FileSystem::GetShortPathNameW;

    let temp = tempfile::tempdir().expect("temp dir");
    let root = temp.path().join("LongRunnerProfileDirectory");
    let target = root.join("AppData").join("Local").join("CairnLongFolder");
    std::fs::create_dir_all(target.join("nested")).unwrap();
    std::fs::write(target.join("nested").join("data.bin"), b"ok").unwrap();

    let wide_root = crate::win32_wide::to_wide_os_nul_checked(root.as_os_str())
        .expect("temporary path contains no NUL");
    // SAFETY: `wide_root` is NUL-terminated and the query buffer is writable.
    let short_units = super::query_utf16_path(|pointer, capacity| unsafe {
        GetShortPathNameW(wide_root.as_ptr(), pointer, capacity)
    })
    .expect("GetShortPathNameW failed");
    let short_root =
        PathBuf::from(String::from_utf16(&short_units).expect("short path is valid UTF-16"));
    let short_target = short_root
        .join("AppData")
        .join("Local")
        .join(".")
        .join("CairnLongFolder");

    super::remove_dir_tree_safe(&short_root, &short_target)
        .expect("8.3 short path should expand to the same long directory");
    assert!(!target.exists());

    let outside = temp.path().join("OutsideTarget");
    std::fs::create_dir_all(&outside).unwrap();
    std::fs::create_dir_all(target.parent().unwrap()).unwrap();
    let status = std::process::Command::new("cmd")
        .args(["/C", "mklink", "/J"])
        .arg(&target)
        .arg(&outside)
        .status()
        .expect("mklink /J");
    assert!(status.success(), "mklink failed: {status}");
    let err = super::remove_dir_tree_safe(&short_root, &short_target)
        .expect_err("junction via short path must still be refused");
    assert_eq!(err.kind(), std::io::ErrorKind::InvalidInput);
    std::fs::remove_dir(&target).unwrap();
}
