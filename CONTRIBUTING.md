# Contributing to `langextract-core`

Thanks for helping make multilingual grounding and alignment faster and more accurate!

## Quick Dev Setup

1. **Rust core tests:**
   ```bash
   cargo test --workspace
   cargo clippy --all-targets -- -D warnings
   ```

2. **Python PyO3 wheel + tests:**
   ```bash
   python -m venv .venv
   # activate .venv
   pip install maturin pytest
   maturin develop --release
   pytest
   ```

## Pull Request Checklist

- Keep `#[forbid(unsafe_code)]` intact across Rust crates.
- Add a unit test for any Arabic, CJK, or span-offset edge case you fix.
- Run `cargo fmt --check` and `cargo test` before opening your PR.
