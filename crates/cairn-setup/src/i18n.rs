// Cairn - High-performance Windows file search engine
// Copyright (c) 2026 Cairn Contributors
// SPDX-License-Identifier: Apache-2.0

//! The installer's two Fluent bundles. The setup window follows the Windows UI language; it has no
//! language selector of its own.

use cairn_i18n::i18n::Messages;
use fluent_bundle::FluentArgs;

const ZH_CN_SOURCE: &str = include_str!("../locales/zh-CN.ftl");
const EN_US_SOURCE: &str = include_str!("../locales/en-US.ftl");

pub struct I18n {
    lang: String,
    messages: Messages,
}

impl I18n {
    pub fn new(lang: &str) -> Self {
        Self {
            lang: if lang.starts_with("zh") {
                "zh-CN".to_string()
            } else {
                "en-US".to_string()
            },
            messages: Messages::new(ZH_CN_SOURCE, EN_US_SOURCE),
        }
    }

    pub fn get(&self, key: &str) -> String {
        self.format(key, &[])
    }

    pub fn format(&self, key: &str, args: &[(&str, &str)]) -> String {
        if args.is_empty() {
            return self
                .messages
                .value(&self.lang, key)
                .unwrap_or_else(|| key.to_string());
        }
        let mut fluent_args = FluentArgs::new();
        for (name, value) in args {
            fluent_args.set(*name, *value);
        }
        self.messages
            .format(&self.lang, key, Some(&fluent_args))
            .unwrap_or_else(|| key.to_string())
    }
}

#[cfg(test)]
#[path = "../../tests/cairn-setup/i18n/tests.rs"]
mod tests;
