// Cairn - High-performance Windows file search engine
// Copyright (c) 2026 Cairn Contributors
// SPDX-License-Identifier: Apache-2.0

const ICON: &str = "../../assets/icons/cairn.ico";

pub fn configure_program() {
    if std::env::var("PROFILE").as_deref() == Ok("release")
        && std::env::var("CARGO_CFG_TARGET_ENV").as_deref() == Ok("msvc")
    {
        println!("cargo::rustc-link-arg-bins=/DEBUG:FULL");
        println!("cargo::rustc-link-arg-bins=/PDBALTPATH:%_PDB%");
    }
    println!("cargo::rerun-if-changed={ICON}");
    println!("cargo::rerun-if-changed=build.rs");
    println!("cargo::rerun-if-changed=../cairn-shared/build_winres.rs");
    println!("cargo::rerun-if-env-changed=CAIRN_EMBED_WINRES");
}

#[cfg(windows)]
pub fn should_embed_winres() -> bool {
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") {
        return false;
    }
    if std::env::var("PROFILE").as_deref() == Ok("release") {
        return true;
    }
    std::env::var("CAIRN_EMBED_WINRES").ok().is_some_and(|v| {
        let trimmed = v.trim();
        !trimmed.is_empty() && trimmed != "0" && !trimmed.eq_ignore_ascii_case("false")
    })
}

#[cfg(windows)]
pub fn build_resource(
    file_description: &str,
    original_filename: Option<&str>,
) -> winresource::WindowsResource {
    let mut res = winresource::WindowsResource::new();
    let version = cairn_product::version();
    let numeric = version.split('.').fold(0u64, |value, part| {
        (value << 16) | u64::from(part.parse::<u16>().expect("numeric product version"))
    }) << 16;
    res.set("FileVersion", version);
    res.set("ProductVersion", version);
    res.set_version_info(winresource::VersionInfo::FILEVERSION, numeric);
    res.set_version_info(winresource::VersionInfo::PRODUCTVERSION, numeric);
    res.set_icon(ICON);
    res.set("FileDescription", file_description);
    res.set("ProductName", "Cairn");
    res.set("CompanyName", "Cairn Contributors");
    if let Some(original_filename) = original_filename {
        res.set("OriginalFilename", original_filename);
    }
    res.set("LegalCopyright", "Copyright (c) 2026 Cairn Contributors");
    res
}
