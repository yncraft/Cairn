// Cairn - High-performance Windows file search engine
// Copyright (c) 2026 Cairn Contributors
// SPDX-License-Identifier: Apache-2.0

fn main() {
    println!("cargo:rerun-if-changed=../../locales/zh-CN.ftl");
    println!("cargo:rerun-if-changed=../../locales/en-US.ftl");
}
