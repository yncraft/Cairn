# SPDX-License-Identifier: Apache-2.0

function Test-CacheInputPath([string]$Path) {
    return ($Path -cmatch '^(.*/)?Cargo\.toml$') -or
        ($Path -cmatch '^(Cargo\.lock|rust-toolchain\.toml|forge-toolchain\.toml|\.cargo/config\.toml|desktop/\.cargo/config\.toml|desktop/nsh\.json|desktop/nsh\.lock|xtask/nsh\.lock|xtask/src/nsh_hosts\.rs)$') -or
        ($Path -cmatch '^(crates|desktop/ext)/')
}
