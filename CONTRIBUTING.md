# Contributing

Cairn is a local file search and indexing workbench for Windows built with Rust and NSH.

## Prerequisites

- Windows 10 / 11 (x64) and PowerShell 7+
- Rust stable pinned in [rust-toolchain.toml](rust-toolchain.toml)
- NSH CLI matching `./scripts/nsh-version.ps1` on `PATH`
- [WiX and its Util extension](scripts/install-wix.ps1) for installer packaging

## Local Checks

Before submitting, run `./scripts/xtask.ps1 verify` and `./scripts/xtask.ps1 test-desktop --all`. See the [testing guide](docs/engineering/testing.md) for Forge setup and tests that require elevation.

## Pull Requests and Changelog

Use Conventional Commits for commits and pull request titles. Validate data at the Win32, MFT, IPC and user input boundaries.

1. Branch from `main` with a descriptive name (`feature/...`, `fix/...`).
2. Write PR titles, descriptions (following [.github/pull_request_template.md](.github/pull_request_template.md)), and [CHANGELOG.md](CHANGELOG.md) in English.
3. Record user-facing changes under `## Unreleased` in [CHANGELOG.md](CHANGELOG.md); omit pure dependency, doc, CI, test, or internal-refactor entries. Release automation is defined in [release.md](docs/engineering/release.md).
