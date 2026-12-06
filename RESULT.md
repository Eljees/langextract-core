# v0.2 verification

- `cargo test` passed 11 tests (7 unchanged v0.1 tests and 4 new tests), with 0 failures.
- `cargo build --release` produced `target/release/langextract-core.exe` at 333,312 bytes (limit 500,000 bytes).
- `cargo test --features python` passed 11 tests, with 0 failures. Maturin built an ABI3 wheel for Windows x64. All three APIs passed smoke checks on CPython 3.14.3, and 2,100 fuzzy results matched exhaustive token-window scoring.
- `python benchmarks/bench_align.py` passed. Median wall time over 3 checked runs per corpus.

| UTF-8 bytes | Rust CLI ms | Python difflib ms | difflib / CLI | PyO3 ms | difflib / PyO3 |
| ---: | ---: | ---: | ---: | ---: | ---: |
| 100,000 | 89.770 | 9.091 | 0.10× | 71.423 | 0.13× |
| 1,000,000 | 747.479 | 101.784 | 0.14× | 832.318 | 0.12× |

The row-indexed difflib baseline was faster on both corpora. Rust considers token windows across the full source. See [benchmarks/RESULTS.md](benchmarks/RESULTS.md) for the benchmark method.
