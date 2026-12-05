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
