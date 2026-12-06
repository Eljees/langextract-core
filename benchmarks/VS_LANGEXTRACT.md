# Head-to-Head Benchmark: `langextract-core` vs `google/langextract 1.7.2`

Median wall time over 3 runs on `win32`, Python `3.12.11`. Each deterministic mixed Arabic + English corpus tests 50 snippets (13 exact, 13 whitespace-normalized, 12 fuzzy/Arabic-normalized, 12 missing = 38 ground-truth matches).

| Corpus (UTF-8 bytes) | `google/langextract` (ms) | `langextract-core` PyO3 (ms) | **PyO3 Speedup** | `langextract-core` CLI (ms) | **CLI Speedup** | Google Matched / 38 | Rust Matched / 38 |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 100,000 | 1,463.5 | **11.0** | **133.5×** | 35.9 | 40.7× | 38 / 38 | **38 / 38** |
| 1,000,000 | 15,348.1 | **99.8** | **153.8×** | 117.9 | 130.2× | 38 / 38 | **38 / 38** |
