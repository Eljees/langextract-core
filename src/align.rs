use serde::Serialize;

pub const DEFAULT_FUZZY_THRESHOLD: f64 = 0.80;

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
    align(input, snippets, DEFAULT_FUZZY_THRESHOLD)
}

pub fn align_snippets_with_threshold(
    input: &str,
    snippets: &[String],
    fuzzy_threshold: f64,
) -> Result<AlignResult, &'static str> {
    if !(0.0..=1.0).contains(&fuzzy_threshold) {
        return Err("fuzzy_threshold must be between 0.0 and 1.0");
    }
    Ok(align(input, snippets, fuzzy_threshold))
}

fn align(input: &str, snippets: &[String], fuzzy_threshold: f64) -> AlignResult {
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
    let mut fuzzy_input = None;
    let mut matches = Vec::with_capacity(snippets.len());

    for snippet in snippets {
        let span = if snippet.is_empty() {
            None
        } else if let Some(start_byte) = input.find(snippet) {
            let end_byte = start_byte + snippet.len();
            let start = input_chars.partition_point(|c| c.byte_offset < start_byte);
            let end = input_chars.partition_point(|c| c.byte_offset < end_byte);
            Some(("exact", start, end, 1.0))
        } else {
            let needle = collapse_whitespace(snippet);
            if needle.is_empty() {
                None
            } else {
                let (haystack, source_chars) =
                    normalized_input.get_or_insert_with(|| normalized_source(input));
                haystack.find(&needle).map(|start| {
                    let last = start + needle.len() - 1;
                    (
                        "normalized",
                        source_chars[start],
                        source_chars[last] + 1,
                        1.0,
                    )
                })
            }
        };

        let span = span.or_else(|| {
            if fuzzy_threshold == 1.0 || snippet.trim().is_empty() {
                return None;
            }
            let needle = FuzzyText::new(snippet);
            if needle.chars.is_empty() {
                return None;
            }
            fuzzy_input
                .get_or_insert_with(|| FuzzyText::new(input))
                .best_match(&needle.chars, fuzzy_threshold)
                .map(|(start, end, score)| {
                    let ceiling = (1.0 - f64::EPSILON).max(fuzzy_threshold);
                    ("fuzzy", start, end, score.min(ceiling))
                })
        });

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
        if let Some((method, start, end, confidence)) = span {
            record.matched = true;
            record.method = Some(method.to_string());
            record.start_line = Some(input_chars[start].line_number);
            record.end_line = Some(input_chars[end - 1].line_number);
            record.start_char = Some(start);
            record.end_char = Some(end);
            record.start_byte = Some(input_chars[start].byte_offset);
            record.end_byte = Some(input_chars.get(end).map_or(input.len(), |c| c.byte_offset));
            record.confidence = confidence;
        }
        matches.push(record);
    }

    AlignResult { matches }
}

struct Token {
    normalized_start: usize,
    normalized_end: usize,
    source_start: usize,
    source_end: usize,
}

struct FuzzyText {
    chars: Vec<char>,
    tokens: Vec<Token>,
}

impl FuzzyText {
    fn new(text: &str) -> Self {
        let mut chars = Vec::new();
        let mut tokens = Vec::new();
        let mut source_index = 0;
        let mut input = text.chars().peekable();

        while input.peek().is_some() {
            if input.next_if(|ch| ch.is_whitespace()).is_some() {
                source_index += 1;
                continue;
            }

            let source_start = source_index;
            if !chars.is_empty() {
                chars.push(' ');
            }
            let normalized_start = chars.len();
            while let Some(ch) = input.next_if(|ch| !ch.is_whitespace()) {
                source_index += 1;
                let ch = match ch {
                    '\u{0640}' | '\u{064B}'..='\u{065F}' => continue,
                    'أ' | 'إ' | 'آ' => 'ا',
                    'ى' => 'ي',
                    'ة' => 'ه',
                    _ => ch,
                };
                chars.extend(ch.to_lowercase());
            }
            if normalized_start != chars.len() {
                tokens.push(Token {
                    normalized_start,
                    normalized_end: chars.len(),
                    source_start,
                    source_end: source_index,
                });
            } else {
                chars.truncate(tokens.last().map_or(0, |token| token.normalized_end));
            }
        }
        Self { chars, tokens }
    }

    fn best_match(&self, needle: &[char], threshold: f64) -> Option<(usize, usize, f64)> {
        // A normalization-equivalent window already has the highest possible score.
        for first in &self.tokens {
            let source = &self.chars[first.normalized_start..];
            if source.starts_with(needle) {
                let end = first.normalized_start + needle.len();
                if let Ok(index) = self.tokens.binary_search_by_key(&end, |t| t.normalized_end) {
                    return Some((first.source_start, self.tokens[index].source_end, 1.0));
                }
            }
        }

        // Length difference alone bounds the score. Round the search bounds outward
        // and apply the actual score test at each token boundary.
        let mut previous = vec![0; needle.len() + 1];
        let mut current = previous.clone();
        let mut best = None;

        for (index, first) in self.tokens.iter().enumerate() {
            let floor = best.map_or(threshold, |(_, _, score)| score);
            let max_len = ((needle.len() as f64 / floor).ceil() as usize).min(self.chars.len());
            let max_edits = ((1.0 - floor) * max_len.max(needle.len()) as f64).ceil() as usize;
            let outside = max_edits + 1;
            let mut last = index;
            let source = &self.chars[first.normalized_start..];

            // One banded Levenshtein pass scores every eligible window starting
            // at this token. Reuse the two rows for the next start.
            let initial_end = needle.len().min(max_edits);
            for (column, cell) in previous[..=initial_end].iter_mut().enumerate() {
                *cell = column;
            }
            if initial_end < needle.len() {
                previous[initial_end + 1] = outside;
            }

            for (offset, ch) in source.iter().take(max_len).enumerate() {
                let length = offset + 1;
                let start = length.saturating_sub(max_edits).max(1);
                let end = length.saturating_add(max_edits).min(needle.len());
                if start > end {
                    break;
                }
                current[start - 1] = if start == 1 && length <= max_edits {
                    length
                } else {
                    outside
                };
                if end < needle.len() {
                    current[end + 1] = outside;
                }
                let mut row_min = current[start - 1];
                for column in start..=end {
                    let substitution =
                        previous[column - 1] + usize::from(*ch != needle[column - 1]);
                    let distance = substitution.min(previous[column].min(current[column - 1]) + 1);
                    current[column] = distance;
                    row_min = row_min.min(distance);
                }
                if row_min > max_edits {
                    break;
                }
                std::mem::swap(&mut previous, &mut current);

                let token = &self.tokens[last];
                if first.normalized_start + length != token.normalized_end {
                    continue;
                }
                last += 1;
                if end == needle.len() && previous[end] <= max_edits {
                    let width = length.max(needle.len());
                    let score = (width - previous[end]) as f64 / width as f64;
                    if score >= threshold && best.is_none_or(|(_, _, prior)| score > prior) {
                        best = Some((first.source_start, token.source_end, score));
                    }
                }
            }
        }
        best
    }
}
