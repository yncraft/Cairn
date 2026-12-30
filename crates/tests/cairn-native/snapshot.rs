// Cairn - High-performance Windows file search engine
// Copyright (c) 2026 Cairn Contributors
// SPDX-License-Identifier: Apache-2.0

#[test]
fn preview_uses_the_matching_page_and_unicode_character_offsets() {
    let row = FileRowData {
        name: "报告.pdf".into(),
        snippets: [
            " 𐐀架构 Alpha ",
            "  ",
            "𐐀架构 Alpha",
            "Beta",
            "架构",
            "fourth",
        ]
        .map(String::from)
        .to_vec(),
        ..FileRowData::default()
    };
    let snapshot = SearchSnapshot {
        result: Ok(Matches {
            index_cursor: IndexCursor::ZERO,
            service: ServiceSession::default(),
            session_id: 1,
            count: PAGE_SIZE as u32 + 1,
            total_bytes: 0,
            degraded: None,
            pages: BTreeMap::from([(1, prepare_page(vec![row]))]),
            options: SearchOptions {
                text: "content:alpha !content:Beta content:架构".into(),
                ..SearchOptions::default()
            },
            terms: OnceLock::new(),
        }),
    };
    let index = PAGE_SIZE as u32;
    assert!(snapshot.preview(index - 1).is_empty());
    let result = snapshot.row(index).unwrap();
    assert_eq!(result.icon, ResultIcon::FileText);
    assert_eq!(result.snippet_count, 3);
    let snippets = snapshot.preview(index);
    assert_eq!(
        snippets.iter().map(|s| s.text.as_str()).collect::<Vec<_>>(),
        ["𐐀架构 Alpha", "Beta", "架构"]
    );
    assert_eq!(
        snippets[0].highlights,
        [
            HighlightRange { start: 1, end: 3 },
            HighlightRange { start: 4, end: 9 }
        ]
    );
    assert!(snippets[1].highlights.is_empty());
}

#[test]
fn highlight_offsets_round_trip_nonempty_utf8_slices() {
    let text = "a中𐐀e\u{301}";
    for start in 0..=text.len() + 1 {
        for end in 0..=text.len() + 1 {
            let spans = char_ranges(text, &[(start, end)]);
            let expected = text.get(start..end).filter(|s| !s.is_empty());
            let actual = spans.first().map(|span| {
                text.chars()
                    .skip(span.start as usize)
                    .take((span.end - span.start) as usize)
                    .collect::<String>()
            });
            assert_eq!(actual.as_deref(), expected, "{start}..{end}");
        }
    }
}
