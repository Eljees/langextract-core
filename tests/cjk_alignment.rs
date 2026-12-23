use langextract_core::align_snippets;

#[test]
fn mixed_cjk_spans_preserve_character_and_byte_offsets() {
    let text = "導入:\nID= 型番(42):東京-7 完了.";
    let original = "型番(42):東京-7";

    // Align separately: both queries should locate the same source span.
    for (query, method) in [(original, "exact"), ("型番(42):東亰-7", "fuzzy")] {
        let result = align_snippets(text, &[query.to_owned()]);
        let hit = &result.matches[0];
        assert!(hit.matched, "no match for {query:?}");
        assert_eq!(hit.method.as_deref(), Some(method));
        assert_eq!((hit.start_char, hit.end_char), (Some(8), Some(19)));
        assert_eq!((hit.start_byte, hit.end_byte), (Some(12), Some(31)));
        assert_eq!((hit.start_line, hit.end_line), (Some(2), Some(2)));
        assert_eq!(
            &text[hit.start_byte.unwrap()..hit.end_byte.unwrap()],
            original
        );
        assert_eq!(
            text.chars()
                .skip(hit.start_char.unwrap())
                .take(hit.end_char.unwrap() - hit.start_char.unwrap())
                .collect::<String>(),
            original
        );
    }
}
