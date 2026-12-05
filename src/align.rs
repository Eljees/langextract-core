use serde::Serialize;

#[derive(Debug, Serialize, PartialEq)]
pub struct AlignmentMatch {
    pub snippet: String,
    pub matched: bool,
    pub method: Option<String>,
    pub start_line: Option<usize>,
    pub end_line: Option<usize>,
    pub start_char: Option<usize>,
    pub end_char: Option<usize>,
    pub start_byte: Option<usize>,
    pub end_byte: Option<usize>,
    pub confidence: f64,
}

#[derive(Debug, Serialize, PartialEq)]
pub struct AlignResult {
    pub matches: Vec<AlignmentMatch>,
}

#[derive(Clone, Copy)]
struct InputChar {
    byte_offset: usize,

    line_number: usize,
}

fn collapse_whitespace(s: &str) -> String {
    let mut result = String::with_capacity(s.len());
    let mut in_whitespace = false;
    for c in s.trim().chars() {
        if c.is_whitespace() {
            if !in_whitespace {
                result.push(' ');
                in_whitespace = true;
            }
        } else {
            result.push(c);
            in_whitespace = false;
        }
    }
    result
}

fn normalized_source(input: &str) -> (String, Vec<usize>) {
    let mut text = String::new();
    let mut source_chars = Vec::new();
    let mut whitespace_start = None;
    for (index, ch) in input.chars().enumerate() {
        if ch.is_whitespace() {
            whitespace_start.get_or_insert(index);
        } else {
            if let Some(start) = whitespace_start.take() {
                if !text.is_empty() {
                    text.push(' ');
                    source_chars.push(start);
                }
            }
            text.push(ch);
            source_chars.resize(text.len(), index);
        }
    }
    (text, source_chars)
}

pub fn align_snippets(input: &str, snippets: &[String]) -> AlignResult {
    let mut input_chars = Vec::with_capacity(input.chars().count());
    let mut current_line = 1;

    for (byte_offset, ch) in input.char_indices() {
        input_chars.push(InputChar {
            byte_offset,

            line_number: current_line,
        });
        if ch == '\n' {
            current_line += 1;
        }
    }

    let mut normalized_input = None;
    let mut matches = Vec::with_capacity(snippets.len());

    for snippet in snippets {
        let span = if snippet.is_empty() {
            None
        } else if let Some(start_byte) = input.find(snippet) {
            let end_byte = start_byte + snippet.len();
            let start = input_chars.partition_point(|c| c.byte_offset < start_byte);
            let end = input_chars.partition_point(|c| c.byte_offset < end_byte);
            Some(("exact", start, end))
        } else {
            let needle = collapse_whitespace(snippet);
            if needle.is_empty() {
                None
            } else {
                let (haystack, source_chars) =
                    normalized_input.get_or_insert_with(|| normalized_source(input));
                haystack.find(&needle).map(|start| {
                    let last = start + needle.len() - 1;
                    ("normalized", source_chars[start], source_chars[last] + 1)
                })
            }
        };

        let mut record = AlignmentMatch {
            snippet: snippet.clone(),
            matched: false,
            method: None,
            start_line: None,
            end_line: None,
            start_char: None,
            end_char: None,
            start_byte: None,
            end_byte: None,
            confidence: 0.0,
        };
        if let Some((method, start, end)) = span {
            record.matched = true;
            record.method = Some(method.to_string());
            record.start_line = Some(input_chars[start].line_number);
            record.end_line = Some(input_chars[end - 1].line_number);
            record.start_char = Some(start);
            record.end_char = Some(end);
            record.start_byte = Some(input_chars[start].byte_offset);
            record.end_byte = Some(input_chars.get(end).map_or(input.len(), |c| c.byte_offset));
            record.confidence = 1.0;
        }
        matches.push(record);
    }

    AlignResult { matches }
}
