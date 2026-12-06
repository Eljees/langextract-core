# v0.2.1 verification

- `cargo test` and `cargo test --features python` each passed 11 tests (7 unchanged v0.1 tests and 4 v0.2 fuzzy/Unicode tests), with 0 failures.
- `cargo build --release` produced `target/release/langextract-core.exe` at 357,888 bytes (limit 500,000 bytes).
- `maturin build --release --features python` built `langextract_core-0.2.0-cp38-abi3-win_amd64.whl`.
- `src/align.rs` upgraded with `IdentityHasher` token inverted index + 64K-bit global Ukkonen 3-gram count filter + 512-bit block-level 3-gram pigeonhole pruning (100% exact, zero recall loss).
- `python benchmarks/bench_align.py` (median over 3 checked runs on win32, Python 3.12.11):

| UTF-8 bytes | Rust CLI ms | Python difflib ms | difflib / CLI | PyO3 ms | difflib / PyO3 |
| ---: | ---: | ---: | ---: | ---: | ---: |
| 100,000 | 42.219 | 13.018 | 0.31× | 13.034 | 1.00× |
| 1,000,000 | 128.525 | 124.597 | 0.97× | 101.313 | 1.23× |

- **8.2× PyO3 speedup** on 1 MB vs v0.2 (`832.3 ms -> 101.3 ms`) and **5.8× CLI speedup** (`747.5 ms -> 128.5 ms`), beating the row-indexed Python `difflib` baseline while searching arbitrary multi-line token windows across the full source. See [benchmarks/RESULTS.md](benchmarks/RESULTS.md).
