// Cairn - High-performance Windows file search engine
// Copyright (c) 2026 Cairn Contributors
// SPDX-License-Identifier: Apache-2.0

use super::*;

#[test]
fn known_kinds_classify_from_names() {
    for (name, kind) in [
        ("pagefile.sys", FileKind::Driver),
        ("hiberfil.sys", FileKind::Driver),
        ("nvlddmkm.drv", FileKind::Driver),
        ("boot.efi", FileKind::Driver),
        ("explorer.exe", FileKind::Application),
        ("setup.msix", FileKind::Installer),
        ("KERNEL32.DLL", FileKind::Library),
        ("report.xlsx", FileKind::Spreadsheet),
        ("deck.pptx", FileKind::Presentation),
        ("notes.final.txt", FileKind::Document),
        ("main.rs", FileKind::SourceCode),
        ("settings.json", FileKind::Config),
        ("build.ps1", FileKind::Script),
        ("archive.tar.gz", FileKind::Archive),
        ("disc.vhdx", FileKind::DiscImage),
        ("photo.PSD", FileKind::Design),
        ("scan.PNG", FileKind::Image),
        ("clip.mkv", FileKind::Video),
        ("Track.FLAC", FileKind::Audio),
        ("text.ttf", FileKind::Font),
        ("app.sqlite3", FileKind::Database),
        ("Deploy.lnk", FileKind::Shortcut),
        ("build.log", FileKind::Log),
    ] {
        assert_eq!(FileKind::classify_file(name), kind, "{name}");
    }
}

#[test]
fn build_files_documents_and_dotfiles_beat_their_extension() {
    for name in [
        "Makefile",
        "dockerfile",
        "CMakeLists.txt",
        "Cargo.toml",
        "package.json",
    ] {
        assert_eq!(
            FileKind::classify_file(name),
            FileKind::SourceCode,
            "{name}"
        );
    }
    for name in ["README", "readme", "README.md", "LICENSE.txt", "NOTICE"] {
        assert_eq!(FileKind::classify_file(name), FileKind::Document, "{name}");
    }
    for name in [".gitignore", ".editorconfig", ".env"] {
        assert_eq!(FileKind::classify_file(name), FileKind::Config, "{name}");
    }
}

#[test]
fn unknown_and_missing_extensions_stay_other() {
    for name in [
        "data.bin",
        "data.xyz",
        "plainname",
        "",
        ".env.local",
        "trailing.",
    ] {
        assert_eq!(FileKind::classify_file(name), FileKind::Other, "{name}");
    }
}
