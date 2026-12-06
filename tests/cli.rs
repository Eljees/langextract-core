use std::io::Write;
use std::process::{Command, Stdio};

fn run_cli(args: &[&str], stdin_data: Option<&str>) -> (String, String, bool) {
    let bin_path = env!("CARGO_BIN_EXE_langextract-core");
    let mut child = Command::new(bin_path)
        .args(args)
        .stdin(if stdin_data.is_some() {
            Stdio::piped()
        } else {
            Stdio::null()
        })
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("Failed to spawn process");

    if let Some(input) = stdin_data {
        if let Some(mut stdin) = child.stdin.take() {
            stdin.write_all(input.as_bytes()).unwrap();
        }
    }

    let output = child.wait_with_output().expect("Failed to read output");
    let stdout = String::from_utf8_lossy(&output.stdout).to_string();
    let stderr = String::from_utf8_lossy(&output.stderr).to_string();
    (stdout, stderr, output.status.success())
}

#[test]
fn test_clean_subcommand() {
    let input = "\x1b[31mHeader\x1b[0m\r\n\r\nLine 1\r\n\x07\x07\r\nLine 2\r\n";
    let (stdout, _stderr, success) = run_cli(&["clean"], Some(input));
    assert!(success);

    let v: serde_json::Value = serde_json::from_str(&stdout).unwrap();
    assert_eq!(v["text"], "Header\nLine 1\nLine 2");
    assert_eq!(v["lines_in"], 5);
    assert_eq!(v["lines_out"], 3);
}

#[test]
fn test_chunk_arabic_and_crlf() {
    let input = "مرحبا بكم\r\nفي Rust\r\nهذا اختبار للتقطيع";
    let (stdout, _stderr, success) = run_cli(
        &["chunk", "--max-chars", "10", "--overlap", "2"],
        Some(input),
    );
    assert!(success);

    let v: serde_json::Value = serde_json::from_str(&stdout).unwrap();
    let chunks = v["chunks"].as_array().unwrap();
    assert!(!chunks.is_empty());
    assert_eq!(chunks[0]["start_line"], 1);
    let chars: Vec<_> = input
        .char_indices()
        .map(|(byte, _)| byte)
        .chain([input.len()])
        .collect();
    for (id, chunk) in chunks.iter().enumerate() {
        let start = chars[id * 8];
        let end = chars[(id * 8 + 10).min(chars.len() - 1)];
        assert_eq!(chunk["id"], id);
        assert_eq!(chunk["start_byte"], start);
        assert_eq!(chunk["end_byte"], end);
        assert_eq!(chunk["text"], &input[start..end]);
        assert_eq!(
            chunk["start_line"],
            1 + input[..start].matches('\n').count()
        );
        assert_eq!(
            chunk["end_line"],
            1 + input.as_bytes()[..end - 1]
                .iter()
                .filter(|&&byte| byte == b'\n')
                .count()
        );
    }
    assert_eq!(chunks.last().unwrap()["end_byte"], input.len());
}

#[test]
fn test_align_exact_and_normalized() {
    let input = "الصف الأول\r\nhello\r\n  world\r\nLine three";
    let snippets = serde_json::json!(["الصف الأول", "hello world", "nonexistent"]).to_string();

    let (stdout, _stderr, success) = run_cli(&["align", "--snippets", &snippets], Some(input));
    assert!(success);

    let v: serde_json::Value = serde_json::from_str(&stdout).unwrap();
    let matches = v["matches"].as_array().unwrap();
    assert_eq!(matches.len(), 3);

    assert_eq!(matches[0]["matched"], true);
    assert_eq!(matches[0]["method"], "exact");
    assert_eq!(matches[0]["start_line"], 1);
    assert_eq!(matches[0]["confidence"], 1.0);
    assert_eq!(matches[0]["end_char"], "الصف الأول".chars().count());
    assert_eq!(matches[0]["end_byte"], "الصف الأول".len());

    assert_eq!(matches[1]["matched"], true);
    assert_eq!(matches[1]["method"], "normalized");
    assert_eq!(matches[1]["start_line"], 2);
    assert_eq!(matches[1]["confidence"], 1.0);
    assert_eq!(matches[1]["end_line"], 3);
    let prefix = "الصف الأول\r\n";
    let raw_match = "hello\r\n  world";
    assert_eq!(matches[1]["start_byte"], prefix.len());
    assert_eq!(matches[1]["end_byte"], prefix.len() + raw_match.len());
    assert_eq!(matches[1]["start_char"], prefix.chars().count());
    assert_eq!(
        matches[1]["end_char"],
        prefix.chars().count() + raw_match.chars().count()
    );

    assert_eq!(matches[2]["matched"], false);
    assert!(matches[2]["method"].is_null());
    for field in [
        "start_line",
        "end_line",
        "start_byte",
        "end_byte",
        "start_char",
        "end_char",
    ] {
        assert_eq!(matches[2].get(field), Some(&serde_json::Value::Null));
    }
    assert_eq!(matches[2]["confidence"], 0.0);
}

fn check_fuzzy_span(prefix: &str, source: &str, snippet: &str, end_line: usize) {
    let input = format!("{prefix}{source}\r\nunrelated");
    let snippets = serde_json::json!([snippet]).to_string();
    let (stdout, stderr, success) = run_cli(&["align", "--snippets", &snippets], Some(&input));
    assert!(success, "{stderr}");
    let result: serde_json::Value = serde_json::from_str(&stdout).unwrap();
    let hit = &result["matches"][0];
    assert_eq!(hit["matched"], true);
    assert_eq!(hit["method"], "fuzzy");
    assert_eq!(hit["start_line"], 2);
    assert_eq!(hit["end_line"], end_line);
    assert_eq!(hit["start_byte"], prefix.len());
    assert_eq!(hit["end_byte"], prefix.len() + source.len());
    assert_eq!(hit["start_char"], prefix.chars().count());
    assert_eq!(
        hit["end_char"],
        prefix.chars().count() + source.chars().count()
    );
    assert!((0.80..1.0).contains(&hit["confidence"].as_f64().unwrap()));
}

#[test]
fn fuzzy_english_maps_multiline_span_with_an_inserted_word() {
    check_fuzzy_span(
        "😀 مقدمة\r\n",
        "The archive securely stores every\r\n  signed receipt for later review",
        "the archive securely stores signed reciept for later review",
        3,
    );
}

#[test]
fn fuzzy_arabic_maps_hamza_tashkeel_tatweel_and_taa_marbuta() {
    check_fuzzy_span("😀 header\r\n", "إِدَارَةُ المَـدْرَسَةِ", "اداره المدرسه", 2);
}

#[test]
fn fuzzy_threshold_rejects_low_scores_and_one_disables_fallback() {
    let input = "إدارة\nsome words\tcarry over";
    let snippets = r#"["اداره","some words carry over","unsuitable"]"#;
    for (threshold, index) in [("0.95", 2), ("1.0", 0)] {
        let (stdout, stderr, success) = run_cli(
            &[
                "align",
                "--snippets",
                snippets,
                "--fuzzy-threshold",
                threshold,
            ],
            Some(input),
        );
        assert!(success, "{stderr}");
        let result: serde_json::Value = serde_json::from_str(&stdout).unwrap();
        let missing = &result["matches"][index];
        assert_eq!(missing["matched"], false);
        assert_eq!(missing["confidence"], 0.0);
        for key in [
            "method",
            "start_line",
            "end_line",
            "start_char",
            "end_char",
            "start_byte",
            "end_byte",
        ] {
            assert!(missing.get(key).unwrap().is_null(), "{key}");
        }
        assert_eq!(result["matches"][1]["method"], "normalized");
        if threshold == "0.95" {
            assert_eq!(result["matches"][0]["method"], "fuzzy");
        }
    }
}

#[test]
fn fuzzy_threshold_validates_input_and_accepts_the_score_boundary() {
    let snippets = r#"["abcde"]"#;
    let args = ["align", "--snippets", snippets, "--fuzzy-threshold"];
    for invalid in ["NaN", "inf", "-0.1", "1.01", "invalid"] {
        let (_, stderr, success) = run_cli(&[&args[..], &[invalid]].concat(), None);
        assert!(!success);
        assert!(stderr.contains("--fuzzy-threshold"));
    }
    let (stdout, stderr, success) = run_cli(&[&args[..], &["0.80"]].concat(), Some("abXde abYde"));
    assert!(success, "{stderr}");
    let result: serde_json::Value = serde_json::from_str(&stdout).unwrap();
    let hit = &result["matches"][0];
    assert_eq!(hit["method"], "fuzzy");
    assert_eq!(hit["confidence"], 0.8);
    assert_eq!(hit["start_byte"], 0);
    assert_eq!(hit["end_byte"], 5);
}

#[test]
fn test_chunk_invalid_overlap() {
    let (stdout, stderr, success) = run_cli(
        &["chunk", "--max-chars", "10", "--overlap", "10"],
        Some("test"),
    );
    assert!(!success);
    assert!(stderr.contains("overlap must be strictly less than max_chars"));
    assert!(stdout.is_empty());
}

#[test]
fn test_missing_subcommand() {
    let (_stdout, stderr, success) = run_cli(&[], None);
    assert!(!success);
    assert!(stderr.contains("Missing subcommand"));
}

#[test]
fn test_empty_input_all_commands() {
    for (args, expected) in [
        (
            vec!["clean"],
            serde_json::json!({"text": "", "lines_in": 0, "lines_out": 0}),
        ),
        (vec!["chunk"], serde_json::json!({"chunks": []})),
        (
            vec!["align", "--snippets", "[\"\",\"missing\"]"],
            serde_json::json!({
                "matches": (["", "missing"].map(|snippet| serde_json::json!({
                    "snippet": snippet, "matched": false, "method": null, "confidence": 0.0,
                    "start_byte": null, "end_byte": null, "start_char": null, "end_char": null,
                    "start_line": null, "end_line": null
                })))
            }),
        ),
    ] {
        let (stdout, stderr, success) = run_cli(&args, None);
        assert!(success, "{stderr}");
        assert_eq!(
            serde_json::from_str::<serde_json::Value>(&stdout).unwrap(),
            expected
        );
    }
}

#[test]
fn test_ansi_and_control_lines_preserve_following_text() {
    let (stdout, stderr, success) = run_cli(
        &["clean"],
        Some("\x1b]title\x07\r\n \x07 \r\n\x1b[\r\nkeep"),
    );
    assert!(success, "{stderr}");
    assert_eq!(
        serde_json::from_str::<serde_json::Value>(&stdout).unwrap(),
        serde_json::json!({"text": "keep", "lines_in": 4, "lines_out": 1})
    );
}

#[test]
fn repeated_mentions_advance_to_distinct_spans() {
    let input = "Line 1: Aspirin 100mg daily.\nLine 2: Patient tolerates Aspirin 100mg well.\nLine 3: Continue Aspirin 100mg.";
    let snippets = r#"["Aspirin 100mg","Aspirin 100mg","Aspirin 100mg","Asprin 100mg","Asprin 100mg"]"#;
    let (stdout, stderr, success) = run_cli(&["align", "--snippets", snippets], Some(input));
    assert!(success, "{stderr}");
    let result: serde_json::Value = serde_json::from_str(&stdout).unwrap();
    let m = result["matches"].as_array().unwrap();
    assert_eq!(m[0]["start_line"], 1);
    assert_eq!(m[1]["start_line"], 2);
    assert_eq!(m[2]["start_line"], 3);
    // All 3 occurrences already claimed; fuzzy fallback still resolves deterministically.
    assert_eq!(m[3]["matched"], true);
    assert_eq!(m[3]["method"], "fuzzy");
    assert_eq!(m[4]["matched"], true);
}

#[test]
fn cjk_zero_space_exact_and_fuzzy_alignment() {
    let input = "東京の病院は新しい医療記録システムを導入しました。\n北京的研究团队发布了结构化抽取工具。";
    let snippets = r#"["医療記録システム","医療記録シスデム","结构化抽取工具"]"#;
    let (stdout, stderr, success) = run_cli(&["align", "--snippets", snippets], Some(input));
    assert!(success, "{stderr}");
    let result: serde_json::Value = serde_json::from_str(&stdout).unwrap();
    let m = result["matches"].as_array().unwrap();
    assert_eq!(m[0]["matched"], true);
    assert_eq!(m[0]["method"], "exact");
    assert_eq!(m[0]["start_line"], 1);
    let s0 = m[0]["start_byte"].as_u64().unwrap() as usize;
    let e0 = m[0]["end_byte"].as_u64().unwrap() as usize;
    assert_eq!(&input[s0..e0], "医療記録システム");

    assert_eq!(m[1]["matched"], true);
    assert_eq!(m[1]["method"], "fuzzy");
    assert_eq!(m[1]["start_line"], 1);
    let s1 = m[1]["start_byte"].as_u64().unwrap() as usize;
    let e1 = m[1]["end_byte"].as_u64().unwrap() as usize;
    assert_eq!(&input[s1..e1], "医療記録システム");

    assert_eq!(m[2]["matched"], true);
    assert_eq!(m[2]["start_line"], 2);
}
