"""Head-to-head benchmark: langextract-core (Rust PyO3 + CLI) vs google/langextract 1.7.2 WordAligner.

Run with:
  uv run --with "langextract==1.7.2" --with target/wheels/<wheel>.whl python benchmarks/bench_vs_langextract.py
"""

import statistics
import sys
from pathlib import Path
from time import perf_counter

sys.stdout.reconfigure(encoding="utf-8")

ROOT = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(ROOT / "benchmarks"))
from bench_align import BINARY, cli_align, corpus  # noqa: E402

import langextract_core  # noqa: E402
from langextract.core import data as lx_data  # noqa: E402
from langextract.resolver import WordAligner  # noqa: E402

RUNS = 3


def run_google_langextract(text: str, snippets: list[str], threshold: float = 0.80):
    aligner = WordAligner()
    extractions = [
        lx_data.Extraction(extraction_class="fact", extraction_text=s)
        for s in snippets
    ]
    aligned = aligner.align_extractions(
        [extractions],
        source_text=text,
        enable_fuzzy_alignment=True,
        fuzzy_alignment_threshold=threshold,
    )
    return aligned[0]


def measure(fn):
    times = []
    last = None
    for _ in range(RUNS):
        t0 = perf_counter()
        last = fn()
        times.append((perf_counter() - t0) * 1000.0)
    return statistics.median(times), last


def main():
    lines = [
        "# Head-to-Head Benchmark: `langextract-core` vs `google/langextract 1.7.2`",
        "",
        f"Median wall time over {RUNS} runs on `{sys.platform}`, Python `{sys.version.split()[0]}`. "
        "Each deterministic mixed Arabic + English corpus tests 50 snippets "
        "(13 exact, 13 whitespace-normalized, 12 fuzzy/Arabic-normalized, 12 missing = 38 ground-truth matches).",
        "",
        "| Corpus (UTF-8 bytes) | `google/langextract` (ms) | `langextract-core` PyO3 (ms) | **PyO3 Speedup** | `langextract-core` CLI (ms) | **CLI Speedup** | Google Matched / 38 | Rust Matched / 38 |",
        "| ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |",
    ]

    for size in (100_000, 1_000_000):
        text, snippets, expected = corpus(size)
        g_ms, g_res = measure(lambda: run_google_langextract(text, snippets, 0.80))
        r_ms, r_res = measure(lambda: langextract_core.align_snippets(text, snippets, 0.80))
        c_ms, c_res = measure(lambda: cli_align(text, snippets))

        g_matched = sum(1 for e in g_res if e.char_interval is not None)
        r_matched = sum(1 for m in r_res if m["matched"])
        # Verify Rust matches ground truth 100%
        assert r_matched == sum(1 for _, sp in expected if sp is not None)
        assert sum(1 for m in c_res if m["matched"]) == r_matched

        lines.append(
            f"| {size:,} | {g_ms:,.1f} | **{r_ms:,.1f}** | **{g_ms / r_ms:,.1f}×** | "
            f"{c_ms:,.1f} | {g_ms / c_ms:,.1f}× | {g_matched} / 38 | **{r_matched} / 38** |"
        )

    out = "\n".join(lines) + "\n"
    (ROOT / "benchmarks" / "VS_LANGEXTRACT.md").write_text(out, encoding="utf-8")
    print(out, end="")


if __name__ == "__main__":
    main()
