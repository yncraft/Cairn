// Cairn - High-performance Windows file search engine
// Copyright (c) 2026 Cairn Contributors
// SPDX-License-Identifier: Apache-2.0

include!("../../crates/cairn-shared/build_winres.rs");

fn main() {
    configure_program();

    #[cfg(windows)]
    if should_embed_winres() {
        build_resource("Cairn Install Guard", None)
            .compile()
            .expect("compile Cairn Install Guard resources");
    }
}
