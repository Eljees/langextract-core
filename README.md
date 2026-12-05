# langextract-core

`langextract-core` is a zero-network Rust CLI for text cleaning, Unicode scalar-safe chunking, and precise snippet alignment back to raw source text.

## Features & Guarantees

- **Zero Runtime Network**: Built strictly with standard library and `serde`/`serde_json`. Zero external network I/O or unsafe code.
- **Clean Policy**: Strips ANSI escape codes (CSI/OSC), normalizes CRLF and standalone CR to LF, and drops lines containing only whitespace or control characters. A final line terminator does not add an empty input line.
- **Unicode-Safe Chunking**: Scans text in O(N) time, respecting character scalar boundaries (never splitting multi-byte UTF-8 codepoints like Arabic).
- **Exact & Normalized Alignment**: Aligns snippets back to exact 1-based inclusive line numbers, 0-based half-open byte ranges, and 0-based scalar offsets. Uses the earliest exact match when available, then checks case-sensitive collapsed whitespace. Either match has confidence 1.0.
- **Missing Snippets**: Returns `matched: false`, `confidence: 0.0`, and `null` span fields when a snippet is absent or empty.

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
```
Output
```json
{"matches":[{"snippet":"snippet1","matched":true,"method":"exact","start_line":1,"end_line":1,"start_char":0,"end_char":8,"start_byte":0,"end_byte":8,"confidence":1.0}]}
```
