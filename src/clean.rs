use serde::Serialize;

#[derive(Debug, Serialize, PartialEq, Eq)]
pub struct CleanResult {
    pub text: String,
    pub lines_in: usize,
    pub lines_out: usize,
}

pub fn strip_ansi(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    let mut chars = input.chars().peekable();
    while let Some(ch) = chars.next() {
        if ch == '\x1B' {
            if let Some(&next_ch) = chars.peek() {
                if next_ch == '[' {
                    chars.next();
                    while let Some(&c) = chars.peek() {
                        if ('@'..='~').contains(&c) {
                            chars.next();
                            break;
                        } else {
                            chars.next();
                        }
                    }
                } else if next_ch == ']' {
                    chars.next();
                    while let Some(c) = chars.next() {
                        if c == '\x07' {
                            break;
                        }
                        if c == '\x1B' {
                            if let Some(&'\\') = chars.peek() {
                                chars.next();
                                break;
                            }
                        }
                    }
                }
            }
        } else {
            out.push(ch);
        }
    }
    out
}

pub fn clean_text(input: &str) -> CleanResult {
    let normalized = input.replace("\r\n", "\n").replace('\r', "\n");
    let mut lines_in = 0;
    let mut lines_out = 0;
    let mut text = String::new();

    for line in normalized.lines() {
        lines_in += 1;
        let line = strip_ansi(line);
        if line.chars().all(|c| c.is_control() || c.is_whitespace()) {
            continue;
        }
        if lines_out > 0 {
            text.push('\n');
        }
        text.push_str(&line);
        lines_out += 1;
    }

    CleanResult {
        text,
        lines_in,
        lines_out,
    }
}
