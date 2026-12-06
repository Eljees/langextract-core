# `langextract-core` Launch Kit (GitHub README Hero + Show HN / Reddit + Google RFC)

---

## 1. GitHub README Hero & Benchmark Section

### `langextract-core` — 150× Faster Rust Grounding & Alignment Engine for `google/langextract`

**Zero-unsafe Rust core + ABI3 Python wheel + 360 KB standalone CLI** for exact, whitespace-normalized, and Unicode-aware fuzzy character-span grounding.

- **153.8× faster** than `google/langextract 1.7.2` on 1 MB mixed Arabic/English corpora (`15.35s -> 99.8ms`), with **100% identical 38/38 ground-truth recall**.
- **360 KB single binary / ABI3 wheel** vs **59 Python packages** (`pandas`, `numpy`, `google-cloud-storage`).
- **Solves real multilingual & production edge cases** out of the box:
  - **Arabic / RTL orthographic folding** (`أ/إ/آ -> ا`, `ى -> ي`, `ة -> ه`, tashkeel & tatweel stripping for matching while preserving exact original UTF-8 byte/char/line spans — `google/langextract#615`).
  - **Repeated-mention cursor tracking** — maps multiple mentions of the same entity to distinct non-overlapping spans (`google/langextract#664`).
  - **CJK zero-space exact & fuzzy alignment** for Chinese, Japanese, and Korean (`google/langextract#480`).
  - **Never fabricates spans** — returns `matched: false` with `null` spans below `--fuzzy-threshold`.

#### Verified Head-to-Head Benchmark (`benchmarks/bench_vs_langextract.py`)

Median wall time over 3 runs (`win32`, Python 3.12.11), 50 snippets per corpus (13 exact, 13 whitespace-normalized, 12 fuzzy/Arabic-normalized, 12 missing = 38 ground-truth matches):

| Corpus (UTF-8 bytes) | `google/langextract 1.7.2` | `langextract-core` (PyO3) | **PyO3 Speedup** | `langextract-core` (CLI) | **CLI Speedup** | Matched / 38 |
|---:|---:|---:|---:|---:|---:|---:|
| 100,000 (100 KB) | 1,463.5 ms | **11.0 ms** | **133.5×** | 35.9 ms | **40.7×** | **38 / 38** |
| 1,000,000 (1 MB) | 15,348.1 ms | **99.8 ms** | **153.8×** | 117.9 ms | **130.2×** | **38 / 38** |

---

## 2. Show HN / `r/rust` / `r/LocalLLaMA` Technical Launch Post

**Title:** `Show HN: langextract-core – 153× faster Rust/PyO3 grounding engine for Google's LangExtract (360 KB, zero unsafe)`

**Body:**
Google's `langextract` (39.5k stars) is great for grounding LLM extractions back to exact character spans, but in production on long or non-English documents it hits two real walls:
1. Pure-Python `RegexTokenizer` + `WordAligner` takes **15.35 seconds** to align 50 snippets on a 1 MB document (and installs **59 packages** including `pandas` and `numpy`).
2. Multilingual edge cases — Arabic tashkeel/hamza variants (`#615`), zero-space CJK (`#480`), and repeated mentions collapsing onto the first occurrence (`#664`) — are still open issues.

I built **`langextract-core`** in zero-unsafe Rust (`serde` + `serde_json` only; optional `pyo3` ABI3 wheel):
- First v0.2 pass used brute-force banded Levenshtein and was actually **8× slower** than a row-indexed Python `difflib` baseline (`832 ms` on 1 MB).
- Rather than shipping a weak benchmark, I added a 3-stage **100%-exact pruning pipeline** (zero recall loss):
  1. `IdentityHasher` token inverted index for exact normalized lookup and rarest-token seeding.
  2. **64K-bit global Ukkonen 3-gram count filter** — rejects impossible/missing snippets in nanoseconds using Ukkonen's Q-gram lemma (`min_shared = (M - 2) - 3E`).
  3. **512-bit block-level 3-gram pigeonhole pruning** — skips non-matching 128-char blocks in a few bitwise ops.
- Result: **8.2× internal Rust speedup** (`832 ms -> 99.8 ms` on 1 MB) and **153.8× faster than `google/langextract 1.7.2`** (`15,348 ms -> 99.8 ms`) with 38/38 exact span parity, plus Arabic/CJK/repeated-mention support.

Reproducible benchmarks, Rust CLI (`360 KB`), and PyO3 wheel are all in the repo. Feedback and edge-case corpora welcome!

---

## 3. Respectful GitHub Discussion / RFC Draft for `google/langextract`

**Title:** `RFC: Optional zero-unsafe Rust/PyO3 alignment & tokenization accelerator (150× speedup + Arabic/CJK/repeated-mention fixes)`

**Body:**
Hi maintainers — huge fan of `langextract`. While profiling long-document Arabic/English extraction pipelines, we noticed `WordAligner.align_extractions()` + `RegexTokenizer` taking ~15.3s on 1 MB documents (related to `#608`, `#410`) and ran into `#615` (Arabic folding), `#664` (repeated mentions), and `#480` (CJK zero-space alignment).

We prototyped a standalone, zero-unsafe Rust + PyO3 (ABI3) engine (`langextract-core`) with exact Ukkonen 3-gram / pigeonhole pruning:
- **100 KB (50 snippets):** `1,463.5 ms` -> `11.0 ms` (**133.5×**)
- **1 MB (50 snippets):** `15,348.1 ms` -> `99.8 ms` (**153.8×**)
- Matches all 38/38 ground-truth spans, handles Arabic orthographic folding (`#615`), zero-space CJK (`#480`), and non-overlapping repeated mentions (`#664`).

Would there be interest in supporting an optional native aligner/tokenizer backend via the existing plugin registry (`langextract[fast]`), keeping pure Python as the default with zero extra required dependencies? Happy to share the reproducible benchmark script and align the API with `WordAligner`.
