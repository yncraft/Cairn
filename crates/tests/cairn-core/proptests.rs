// Cairn - High-performance Windows file search engine
// Copyright (c) 2026 Cairn Contributors
// SPDX-License-Identifier: Apache-2.0

use super::*;
use proptest::prelude::*;

proptest! {
    #[test]
    fn test_random_query_parsing_does_not_panic(s in "\\PC*") {
        let _ = parse_query(&s);
    }

    #[test]
    fn test_random_namepool_insert(s in "[a-zA-Z0-9_.-]{1,100}") {
        let mut pool = NamePool::default();
        let (off, len, ext) = pool.insert(&s);
        let retrieved = pool.get_name(off, len);
        prop_assert_eq!(retrieved, &s);
        if let Some(dot_pos) = s.rfind('.')
            && dot_pos + 1 < s.len() {
                prop_assert_eq!(pool.get_ext(off, len, ext), &s[dot_pos + 1..]);
            }
    }
}
