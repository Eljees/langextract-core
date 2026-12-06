# langextract-core

`langextract-core` is an Apache-2.0 Rust library and CLI for text cleaning, Unicode scalar-safe chunking, and snippet alignment back to raw source text.

## Features & Guarantees

- **Zero Runtime Network**: The default build uses the standard library, `serde`, and `serde_json`. Python bindings are opt-in.
- **Clean Policy**: Strips ANSI escape codes (CSI/OSC), normalizes CRLF and standalone CR to LF, and drops lines containing only whitespace or control characters. A final line terminator does not add an empty input line.
- **Unicode-Safe Chunking**: Scans text in O(N) time, respecting character scalar boundaries (never splitting multi-byte UTF-8 codepoints like Arabic).
- **Exact & Normalized Alignment**: Aligns snippets back to exact 1-based inclusive line numbers, 0-based half-open byte ranges, and 0-based scalar offsets. Uses the earliest exact match when available, then checks case-sensitive collapsed whitespace. Either match has confidence 1.0.
- **Fuzzy Alignment**: If both earlier tiers miss, the core scores whitespace-delimited token windows with Unicode scalar Levenshtein similarity. Fuzzy scoring collapses whitespace, lowercases Unicode, folds Arabic hamza-on-alef, alef maksura and taa marbuta, and removes tashkeel (U+064B–U+065F) and tatweel. Returned spans index the raw source, including any original diacritics and whitespace inside the span.
- **Threshold**: Fuzzy similarity is `1 - distance / max(snippet length, window length)`. The default is `0.80`. Scores at the threshold qualify, and ties prefer the earliest source start, then the earliest end. Normalization-equivalent fuzzy matches report confidence just below `1.0`.
- **Missing Snippets**: Returns `matched: false`, `confidence: 0.0`, and `null` method and span fields for empty snippets or snippets that fail every matching tier.

The CLI reads UTF-8 from standard input when you omit `--input`. It writes JSON to standard output and reports errors to standard error with a nonzero exit code.

## Offsets

- **`start_byte` / `end_byte`**: 0-based half-open byte range `[start, end)` in the raw UTF-8 input string.
- **`start_char` / `end_char`**: 0-based half-open Unicode scalar offset `[start, end)` in the raw input string.
- **`start_line` / `end_line`**: 1-based inclusive line range containing the matched or chunked text.

## Usage

### 1. Clean Text
```bash
langextract-core clean --input file.txt
cat log.txt | langextract-core clean
```
Output
```json
{"text":"cleaned text","lines_in":10,"lines_out":8}
```

### 2. Chunk Text
```bash
langextract-core chunk --max-chars 4000 --overlap 200 --input file.txt
```
Output
```json
{"chunks":[{"id":0,"start_line":1,"end_line":42,"start_byte":0,"end_byte":3980,"text":"..."}]}
```

### 3. Align Snippets
```bash
langextract-core align --snippets '["snippet1"]' --input raw.txt
langextract-core align --snippets snippets.json --input raw.txt --fuzzy-threshold 0.90
```
Output
```json
{"matches":[{"snippet":"snippet1","matched":true,"method":"exact","start_line":1,"end_line":1,"start_char":0,"end_char":8,"start_byte":0,"end_byte":8,"confidence":1.0}]}
```

Set `--fuzzy-threshold 1.0` for v0.1 exact and whitespace-normalized matching behavior. The accepted range is `0.0` through `1.0`.

### Rust library

The `langextract_core` crate exports `clean_text`, `chunk_text`, `align_snippets`, and `align_snippets_with_threshold`. The first three use the same behavior as the CLI with its default alignment threshold. The configurable alignment function returns an error for thresholds outside the accepted range.

### Optional Python bindings

Build a wheel with `maturin build --release` and install it with `pip`. Maturin enables the Cargo `python` feature using the settings in `pyproject.toml`.

```python
from langextract_core import align_snippets, chunk_text, clean_text

cleaned = clean_text("  \nhello\n")
chunks = chunk_text("hello", max_chars=4000, overlap=200)
matches = align_snippets("إِدَارَةُ المَـدْرَسَةِ", ["اداره المدرسه"], fuzzy_threshold=0.80)
```

`clean_text` returns a dictionary. `chunk_text` and `align_snippets` return lists of dictionaries matching the records inside the CLI JSON envelopes.

### Verification

Run `cargo test`, `cargo build --release`, and `python benchmarks/bench_align.py`. The benchmark writes [benchmarks/RESULTS.md](benchmarks/RESULTS.md) and includes the Python binding when it is importable.
