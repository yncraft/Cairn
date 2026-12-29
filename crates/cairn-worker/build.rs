// Cairn - High-performance Windows file search engine
// Copyright (c) 2026 Cairn Contributors
// SPDX-License-Identifier: Apache-2.0

include!("../../crates/cairn-shared/build_winres.rs");
include!("../../crates/cairn-shared/identity.rs");

fn main() {
    configure_program();
    println!("cargo::rerun-if-changed=../cairn-shared/identity.rs");

    #[cfg(windows)]
    if should_embed_winres() {
        build_resource("Cairn Service Worker", Some(WORKER_EXE_NAME))
            .compile()
            .expect("compile Cairn Service Worker resources");
    }
}
