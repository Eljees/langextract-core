use serde::Serialize;
use std::collections::HashMap;
use std::hash::{BuildHasherDefault, Hasher};

pub const DEFAULT_FUZZY_THRESHOLD: f64 = 0.80;
const BLOCK_CHARS: usize = 128;

#[derive(Default)]
struct IdentityHasher(u64);

impl Hasher for IdentityHasher {
    #[inline]
    fn finish(&self) -> u64 {
        self.0
    }
    #[inline]
    fn write(&mut self, bytes: &[u8]) {
        for &b in bytes {
            self.0 = self.0.wrapping_mul(0x100000001b3) ^ b as u64;
        }
    }
    #[inline]
    fn write_u64(&mut self, i: u64) {
        self.0 = i;
    }
}

type FastMap<K, V> = HashMap<K, V, BuildHasherDefault<IdentityHasher>>;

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

#[inline]
fn is_cjk(ch: char) -> bool {
    matches!(
        ch,
        '\u{3040}'..='\u{30FF}'
            | '\u{3400}'..='\u{4DBF}'
            | '\u{4E00}'..='\u{9FFF}'
            | '\u{AC00}'..='\u{D7AF}'
            | '\u{F900}'..='\u{FAFF}'
    )
}

#[inline]
fn overlaps_any(start: usize, end: usize, used: &[(usize, usize)]) -> bool {
    used.iter().any(|&(u_start, u_end)| start < u_end && u_start < end)
}

fn find_exact_span(
    input: &str,
    snippet: &str,
    input_chars: &[InputChar],
    used: &[(usize, usize)],
) -> Option<(usize, usize)> {
    let mut search_from = 0usize;
    let mut first_hit = None;
    while let Some(rel) = input[search_from..].find(snippet) {
        let start_byte = search_from + rel;
        let end_byte = start_byte + snippet.len();
        let start = input_chars.partition_point(|c| c.byte_offset < start_byte);
        let end = input_chars.partition_point(|c| c.byte_offset < end_byte);
        if !overlaps_any(start, end, used) {
            return Some((start, end));
        }
        first_hit.get_or_insert((start, end));
        let step = input[start_byte..].chars().next().map_or(1, char::len_utf8);
        search_from = start_byte + step;
        if search_from >= input.len() {
            break;
        }
    }
    first_hit
}

fn find_normalized_span(
    haystack: &str,
    source_chars: &[usize],
    needle: &str,
    used: &[(usize, usize)],
) -> Option<(usize, usize)> {
    let mut search_from = 0usize;
    let mut first_hit = None;
    while let Some(rel) = haystack[search_from..].find(needle) {
        let start = search_from + rel;
        let last = start + needle.len() - 1;
        let span = (source_chars[start], source_chars[last] + 1);
        if !overlaps_any(span.0, span.1, used) {
            return Some(span);
        }
        first_hit.get_or_insert(span);
        let step = haystack[start..].chars().next().map_or(1, char::len_utf8);
        search_from = start + step;
        if search_from >= haystack.len() {
            break;
        }
    }
    first_hit
}

fn align(input: &str, snippets: &[String], fuzzy_threshold: f64) -> AlignResult {
    let mut input_chars = Vec::with_capacity(input.len() / 2 + 1);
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
    let mut used_spans: Vec<(usize, usize)> = Vec::with_capacity(snippets.len());
    let mut matches = Vec::with_capacity(snippets.len());

    for snippet in snippets {
        let span = if snippet.is_empty() {
            None
        } else if let Some((start, end)) = find_exact_span(input, snippet, &input_chars, &used_spans)
        {
            Some(("exact", start, end, 1.0))
        } else {
            let needle = collapse_whitespace(snippet);
            if needle.is_empty() {
                None
            } else {
                let (haystack, source_chars) =
                    normalized_input.get_or_insert_with(|| normalized_source(input));
                find_normalized_span(haystack, source_chars, &needle, &used_spans)
                    .map(|(start, end)| ("normalized", start, end, 1.0))
            }
        };

        let span = span.or_else(|| {
            if fuzzy_threshold == 1.0 || snippet.trim().is_empty() {
                return None;
            }
            let needle = FuzzyText::new_query(snippet);
            if needle.chars.is_empty() {
                return None;
            }
            fuzzy_input
                .get_or_insert_with(|| FuzzyText::new_indexed(input))
                .best_match(&needle, fuzzy_threshold, &used_spans)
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
            used_spans.push((start, end));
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
    hash: u64,
}

type Mask512 = [u64; 8];
const GLOBAL_TRIGRAM_WORDS: usize = 1024; // 65,536 bits (8 KB)

#[inline]
fn hash_chars(slice: &[char]) -> u64 {
    let mut h: u64 = 0xcbf29ce484222325;
    for &c in slice {
        h ^= c as u64;
        h = h.wrapping_mul(0x100000001b3);
    }
    h
}

#[inline]
fn trigram_hash(a: char, b: char, c: char) -> u64 {
    let mut h: u64 = 0xcbf29ce484222325;
    h ^= a as u64;
    h = h.wrapping_mul(0x100000001b3);
    h ^= b as u64;
    h = h.wrapping_mul(0x100000001b3);
    h ^= c as u64;
    h = h.wrapping_mul(0x100000001b3);
    h ^ (h >> 33)
}

#[inline]
fn trigram_bit512(h: u64) -> (usize, u64) {
    let bit = (h as usize) & 511;
    (bit >> 6, 1u64 << (bit & 63))
}

#[inline]
fn trigram_bit_global(h: u64) -> (usize, u64) {
    let bit = (h as usize) & 65535;
    (bit >> 6, 1u64 << (bit & 63))
}

#[inline]
fn set_trigram512(mask: &mut Mask512, h: u64) {
    let (word, bit) = trigram_bit512(h);
    mask[word] |= bit;
}

#[inline]
fn mask_contains(haystack: &Mask512, needle: &Mask512) -> bool {
    (haystack[0] & needle[0]) == needle[0]
        && (haystack[1] & needle[1]) == needle[1]
        && (haystack[2] & needle[2]) == needle[2]
        && (haystack[3] & needle[3]) == needle[3]
        && (haystack[4] & needle[4]) == needle[4]
        && (haystack[5] & needle[5]) == needle[5]
        && (haystack[6] & needle[6]) == needle[6]
        && (haystack[7] & needle[7]) == needle[7]
}

fn build_piece_masks(needle: &[char], max_edits: usize) -> Option<Vec<Mask512>> {
    let pieces = max_edits.saturating_add(1);
    if needle.len() < pieces.saturating_mul(3) {
        return None;
    }
    let mut masks = Vec::with_capacity(pieces);
    for j in 0..pieces {
        let start = j * needle.len() / pieces;
        let end = (j + 1) * needle.len() / pieces;
        let mut m = [0u64; 8];
        for i in start..end.saturating_sub(2) {
            set_trigram512(&mut m, trigram_hash(needle[i], needle[i + 1], needle[i + 2]));
        }
        masks.push(m);
    }
    Some(masks)
}

struct FuzzyText {
    chars: Vec<char>,
    tokens: Vec<Token>,
    token_index: FastMap<u64, Vec<usize>>,
    block_masks: Vec<Mask512>,
    block_token_starts: Vec<usize>,
    global_trigrams: Vec<u64>,
}

impl FuzzyText {
    fn parse(text: &str) -> (Vec<char>, Vec<Token>) {
        let mut chars = Vec::with_capacity(text.len() / 2 + 1);
        let mut tokens = Vec::new();
        let mut source_index = 0;
        let mut input = text.chars().peekable();
        let mut saw_whitespace = false;

        while let Some(&peeked) = input.peek() {
            if peeked.is_whitespace() {
                input.next();
                source_index += 1;
                saw_whitespace = true;
                continue;
            }

            if is_cjk(peeked) {
                input.next();
                let source_start = source_index;
                source_index += 1;
                if saw_whitespace && !chars.is_empty() {
                    chars.push(' ');
                }
                saw_whitespace = false;
                let normalized_start = chars.len();
                chars.push(peeked);
                let hash = hash_chars(&chars[normalized_start..]);
                tokens.push(Token {
                    normalized_start,
                    normalized_end: chars.len(),
                    source_start,
                    source_end: source_index,
                    hash,
                });
                continue;
            }

            let source_start = source_index;
            if saw_whitespace && !chars.is_empty() {
                chars.push(' ');
            }
            saw_whitespace = false;
            let normalized_start = chars.len();
            while let Some(ch) = input.next_if(|&ch| !ch.is_whitespace() && !is_cjk(ch)) {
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
                let hash = hash_chars(&chars[normalized_start..]);
                tokens.push(Token {
                    normalized_start,
                    normalized_end: chars.len(),
                    source_start,
                    source_end: source_index,
                    hash,
                });
            } else {
                chars.truncate(tokens.last().map_or(0, |token| token.normalized_end));
            }
        }
        (chars, tokens)
    }

    fn new_query(text: &str) -> Self {
        let (chars, tokens) = Self::parse(text);
        Self {
            chars,
            tokens,
            token_index: FastMap::default(),
            block_masks: Vec::new(),
            block_token_starts: Vec::new(),
            global_trigrams: Vec::new(),
        }
    }

    fn new_indexed(text: &str) -> Self {
        let (chars, tokens) = Self::parse(text);
        let mut token_index: FastMap<u64, Vec<usize>> =
            FastMap::with_capacity_and_hasher(tokens.len() / 2 + 1, Default::default());
        let num_blocks = chars.len().div_ceil(BLOCK_CHARS);
        let mut block_token_starts = vec![0usize; num_blocks + 1];
        let mut next_block = 0usize;
        for (idx, token) in tokens.iter().enumerate() {
            token_index.entry(token.hash).or_default().push(idx);
            let b = token.normalized_start / BLOCK_CHARS;
            while next_block <= b {
                block_token_starts[next_block] = idx;
                next_block += 1;
            }
        }
        while next_block <= num_blocks {
            block_token_starts[next_block] = tokens.len();
            next_block += 1;
        }
        let mut block_masks = vec![[0u64; 8]; num_blocks];
        let mut global_trigrams = vec![0u64; GLOBAL_TRIGRAM_WORDS];
        if chars.len() >= 3 {
            for i in 0..=chars.len() - 3 {
                let h = trigram_hash(chars[i], chars[i + 1], chars[i + 2]);
                set_trigram512(&mut block_masks[i / BLOCK_CHARS], h);
                let (gw, gb) = trigram_bit_global(h);
                global_trigrams[gw] |= gb;
            }
        }
        Self {
            chars,
            tokens,
            token_index,
            block_masks,
            block_token_starts,
            global_trigrams,
        }
    }

    #[inline]
    fn block_union(&self, start_char: usize, max_len: usize) -> Mask512 {
        let start_block = start_char / BLOCK_CHARS;
        let end_char = start_char.saturating_add(max_len).min(self.chars.len());
        if end_char < start_char + 3 || self.block_masks.is_empty() {
            return [0u64; 8];
        }
        let last_trigram_start = end_char - 3;
        let end_block = (last_trigram_start / BLOCK_CHARS).min(self.block_masks.len() - 1);
        let mut acc = self.block_masks[start_block];
        for m in &self.block_masks[start_block + 1..=end_block] {
            for w in 0..8 {
                acc[w] |= m[w];
            }
        }
        acc
    }

    fn score_start(
        &self,
        index: usize,
        needle: &[char],
        threshold: f64,
        used: &[(usize, usize)],
        best: &mut Option<(usize, usize, f64)>,
        fallback_best: &mut Option<(usize, usize, f64)>,
        previous: &mut Vec<usize>,
        current: &mut Vec<usize>,
    ) {
        let first = &self.tokens[index];
        let floor = best.map_or(threshold, |(_, _, score)| score);
        let max_len = ((needle.len() as f64 / floor).ceil() as usize).min(self.chars.len());
        let max_edits = ((1.0 - floor) * max_len.max(needle.len()) as f64).ceil() as usize;
        let outside = max_edits + 1;
        let mut last = index;
        let source = &self.chars[first.normalized_start..];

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
            std::mem::swap(previous, current);

            let token = &self.tokens[last];
            if first.normalized_start + length != token.normalized_end {
                continue;
            }
            last += 1;
            if end == needle.len() && previous[end] <= max_edits {
                let width = length.max(needle.len());
                let score = (width - previous[end]) as f64 / width as f64;
                if score >= threshold {
                    let target = if overlaps_any(first.source_start, token.source_end, used) {
                        &mut *fallback_best
                    } else {
                        &mut *best
                    };
                    if target.is_none_or(|(prior_start, _, prior)| {
                        score > prior || (score == prior && first.source_start < prior_start)
                    }) {
                        *target = Some((first.source_start, token.source_end, score));
                    }
                }
            }
        }
    }

    fn best_match(
        &self,
        query: &FuzzyText,
        threshold: f64,
        used: &[(usize, usize)],
    ) -> Option<(usize, usize, f64)> {
        let needle = &query.chars;
        if needle.is_empty() || self.tokens.is_empty() {
            return None;
        }

        let mut fallback_best: Option<(usize, usize, f64)> = None;

        // 1. Exact normalization-equivalent check via rarest query token in token_index.
        if !query.tokens.is_empty() {
            let mut rarest: Option<(usize, &[usize])> = None;
            let mut all_present = true;
            for (q_idx, q_tok) in query.tokens.iter().enumerate() {
                match self.token_index.get(&q_tok.hash) {
                    Some(postings) => {
                        if rarest.is_none_or(|(_, r)| postings.len() < r.len()) {
                            rarest = Some((q_idx, postings.as_slice()));
                        }
                    }
                    None => {
                        all_present = false;
                        break;
                    }
                }
            }
            if all_present {
                if let Some((q_idx, postings)) = rarest {
                    for &pos in postings {
                        if pos < q_idx {
                            continue;
                        }
                        let start_idx = pos - q_idx;
                        let end_idx = start_idx + query.tokens.len() - 1;
                        if end_idx >= self.tokens.len() {
                            continue;
                        }
                        let first = &self.tokens[start_idx];
                        let last = &self.tokens[end_idx];
                        if last.normalized_end - first.normalized_start == needle.len()
                            && &self.chars[first.normalized_start..last.normalized_end] == needle
                        {
                            if !overlaps_any(first.source_start, last.source_end, used) {
                                return Some((first.source_start, last.source_end, 1.0));
                            }
                            fallback_best.get_or_insert((first.source_start, last.source_end, 1.0));
                        }
                    }
                }
            }
        }

        // 1b. Global 64K-bit Ukkonen 3-gram count check: reject impossible queries in nanoseconds.
        let query_trigram_bits: Vec<(usize, u64)> = if needle.len() >= 3 {
            let mut bits = Vec::with_capacity(needle.len() - 2);
            let mut global_hits = 0usize;
            for i in 0..=needle.len() - 3 {
                let h = trigram_hash(needle[i], needle[i + 1], needle[i + 2]);
                let (gw, gb) = trigram_bit_global(h);
                if (self.global_trigrams[gw] & gb) != 0 {
                    global_hits += 1;
                }
                bits.push(trigram_bit512(h));
            }
            let init_max_len =
                ((needle.len() as f64 / threshold).ceil() as usize).min(self.chars.len());
            let init_max_edits =
                ((1.0 - threshold) * init_max_len.max(needle.len()) as f64).ceil() as usize;
            let min_global = bits.len().saturating_sub(init_max_edits.saturating_mul(3));
            if global_hits < min_global {
                return fallback_best;
            }
            bits
        } else {
            Vec::new()
        };

        let mut previous = vec![0; needle.len() + 1];
        let mut current = vec![0; needle.len() + 1];
        let mut best: Option<(usize, usize, f64)> = None;

        // 2. Seeded fast path: check candidate starts suggested by the rarest matching query tokens
        //    to tighten `best` (and therefore `max_edits`) before block-pruned verification.
        let mut seed_starts: Vec<usize> = Vec::new();
        if !query.tokens.is_empty() {
            let mut token_postings: Vec<(usize, &[usize])> = query
                .tokens
                .iter()
                .enumerate()
                .filter_map(|(q_idx, q_tok)| {
                    self.token_index
                        .get(&q_tok.hash)
                        .map(|p| (q_idx, p.as_slice()))
                })
                .collect();
            token_postings.sort_unstable_by_key(|(_, p)| p.len());
            for (q_idx, postings) in token_postings.into_iter().take(4) {
                if postings.len() > 256 {
                    break;
                }
                for &pos in postings {
                    let base = pos.saturating_sub(q_idx);
                    let lo = base.saturating_sub(1);
                    let hi = (base + 1).min(self.tokens.len() - 1);
                    for s in lo..=hi {
                        seed_starts.push(s);
                    }
                }
            }
            seed_starts.sort_unstable();
            seed_starts.dedup();
            for &idx in &seed_starts {
                self.score_start(
                    idx,
                    needle,
                    threshold,
                    used,
                    &mut best,
                    &mut fallback_best,
                    &mut previous,
                    &mut current,
                );
            }
        }

        // 3. Exhaustive verification with 100%-exact Ukkonen + Pigeonhole block 3-gram pruning.
        let mut cached_floor = -1.0f64;
        let mut cached_max_len = 0usize;
        let mut cached_min_trigrams = 0usize;
        let mut piece_masks: Option<Vec<Mask512>> = None;

        for block in 0..self.block_masks.len() {
            let tok_start = self.block_token_starts[block];
            let tok_end = self.block_token_starts[block + 1];
            if tok_start == tok_end {
                continue;
            }
            let floor = best.map_or(threshold, |(_, _, score)| score);
            if floor != cached_floor {
                cached_floor = floor;
                cached_max_len =
                    ((needle.len() as f64 / floor).ceil() as usize).min(self.chars.len());
                let max_edits =
                    ((1.0 - floor) * cached_max_len.max(needle.len()) as f64).ceil() as usize;
                cached_min_trigrams = query_trigram_bits
                    .len()
                    .saturating_sub(max_edits.saturating_mul(3));
                piece_masks = build_piece_masks(needle, max_edits);
            }

            if cached_min_trigrams > 0 || piece_masks.is_some() {
                let block_start_char = block * BLOCK_CHARS;
                let union = self.block_union(block_start_char, BLOCK_CHARS + cached_max_len);
                let mut ok = true;
                if cached_min_trigrams > 0 {
                    let mut hits = 0usize;
                    for &(w, b) in &query_trigram_bits {
                        if (union[w] & b) != 0 {
                            hits += 1;
                            if hits >= cached_min_trigrams {
                                break;
                            }
                        }
                    }
                    ok = hits >= cached_min_trigrams;
                }
                if ok {
                    if let Some(ref masks) = piece_masks {
                        ok = masks.iter().any(|pm| mask_contains(&union, pm));
                    }
                }
                if !ok {
                    continue;
                }
            }

            for index in tok_start..tok_end {
                if seed_starts.binary_search(&index).is_ok() {
                    continue;
                }
                self.score_start(
                    index,
                    needle,
                    threshold,
                    used,
                    &mut best,
                    &mut fallback_best,
                    &mut previous,
                    &mut current,
                );
            }
        }

        best.or(fallback_best)
    }
}
