# SPEC.md — `langextract-core` v0.1 (MIZAN-SPEC v1)

## 1. Goal & Non-Goals
- **Goal:** Build a standalone, zero-network Rust CLI (`langextract-core.exe`) that chunks large text/JSONL files, aligns LLM-extracted snippets back to exact UTF-8 line/char/byte spans, and cleans ANSI/noise — plugging into Mizan (`forensic-audit`, `Safy`) with 0 LLM tokens.
- **Non-Goals (v0.1):** No LLM API calls, no network I/O, no PyO3 Python wheel yet (v0.2), no edits to `Mizan Demo` or `~/.claude/brain` production files.

## 2. Interface Contract (I/O & Integration)
- **CLI Entrypoint:** `langextract-core.exe <subcommand> [--input <path>]` (reads `stdin` if `--input` omitted; writes UTF-8 JSON to `stdout`; errors to `stderr`, non-zero exit).
- **Subcommands:**
  1. `clean` -> `{"text":"...","lines_in":N,"lines_out":M}` (strips ANSI escapes, normalizes CRLF->LF, drops blank/noise lines).
  2. `chunk --max-chars 4000 --overlap 200` -> `{"chunks":[{"id":0,"start_line":1,"end_line":42,"start_byte":0,"end_byte":3980,"text":"..."}]}` (UTF-8 char-boundary safe, never splits Arabic/multi-byte codepoints).
  3. `align --snippets <json_path_or_arg>` -> `{"matches":[{"snippet":"...","matched":true,"method":"exact|normalized","start_line":L1,"end_line":L2,"start_char":C1,"end_char":C2,"confidence":1.0}]}` (returns `matched:false` with `null` spans when absent; never fabricates spans).
- **Integrates With:** Mizan `forensic-audit` skill and `Safy` log pipelines via `stdin/stdout JSON` (mirrors `mizan-storage` pattern in `~/.claude/brain/ops/plugins.json`).

## 3. Plugin Boundary & Fail-Open Fallback
- **Registry Entry (to be added by Mizan after v0.1 passes):**
  `{"langextract-core":{"enabled":true,"exe":"E:\\workspace\\langextract-core\\target\\release\\langextract-core.exe","repo":"E:\\workspace\\langextract-core","capability":"extract-spans","fallback":"python-local"}}`
- **Removability Guarantee:** Removing `langextract-core.exe` leaves Mizan 100% operational via `python-local` fallback.

## 4. Scope Lock (Files Allowed)
- Create/edit ONLY inside `E:\workspace\langextract-core\`: `Cargo.toml`, `src/**`, `tests/**`, `README.md`, `RESULT.md`.
- Forbidden: any file outside `E:\workspace\langextract-core\`.

## 5. Security, Privacy & Token Guardrails
- Zero unsafe Rust, zero network crates, zero external runtime dependencies.
- Keep `Cargo.toml` minimal (prefer `std` + `serde`/`serde_json` only).

## 6. Acceptance & Verify Gate (Deterministic)
- `cargo test` (100% pass) + `cargo build --release` (produces `target/release/langextract-core.exe`).
- Mandatory tests: Arabic UTF-8 multi-byte chunking & alignment, Windows CRLF line-number accuracy, ANSI stripping, missing-snippet `matched:false`, empty input.

## 7. Deliverable & Reporting
- Commit clean v0.1 on `main` (do NOT push), and write `<=20`-line `RESULT.md` with exact `cargo test` output, binary size, and benchmark ms on a 100 KB sample.
