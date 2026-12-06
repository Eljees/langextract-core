# Alignment benchmark

Median wall time over 3 runs on win32, Python 3.14.3. Each deterministic mixed Arabic/English corpus uses 50 snippets (13 exact, 13 whitespace-normalized, 12 fuzzy, 12 missing).

CLI timings include startup, UTF-8 encoding, I/O and JSON decoding. The difflib baseline builds a row index and scores candidates with SequenceMatcher.ratio() on rows sharing the rarest query token. The Rust core searches token windows across the full source with Levenshtein. All timed runs are checked against the expected spans outside the timing window.

| Corpus (UTF-8 bytes) | Rust CLI (ms) | Python difflib (ms) | difflib / CLI | PyO3 (ms) | difflib / PyO3 |
| ---: | ---: | ---: | ---: | ---: | ---: |
| 100,000 | 89.770 | 9.091 | 0.10× | 71.423 | 0.13× |
| 1,000,000 | 747.479 | 101.784 | 0.14× | 832.318 | 0.12× |
