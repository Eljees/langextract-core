"""Run from any directory after building the release CLI with Cargo."""

import json
import os
import re
import statistics
import subprocess
import sys
from collections import defaultdict
from difflib import SequenceMatcher
from pathlib import Path
from time import perf_counter

sys.stdout.reconfigure(encoding="utf-8")

ROOT = Path(__file__).resolve().parents[1]
BINARY = ROOT / "target" / "release" / ("langextract-core.exe" if os.name == "nt" else "langextract-core")
TRANSLATION = str.maketrans("أإآىة", "ااايه", "ـ" + "".join(map(chr, range(0x064B, 0x0660))))
RUNS = 3


def normalize(text):
    return " ".join(text.translate(TRANSLATION).lower().split())


def corpus(size):
    rows = []
    used = 0
    while True:
        i = len(rows)
        english = ("archive", "report", "ledger", "record")[i // 2 % 4]
        arabic = ("العَامَّةِ", "المَحَلِّيَّةِ", "المَرْكَزِيَّةِ", "الخَاصَّةِ")[i // 2 % 4]
        row = (
            f"Topic{i:06} The {english}  stores signed receipts for district {i % 97}."
            if i % 2 == 0
            else f"Topic{i:06} إِدَارَةُ  المَـدْرَسَةِ {arabic} تَحفَظُ السِّجِلَّات في المنطقة {i % 97}."
        )
        width = len(row.encode("utf-8")) + 1
        if used + width > size:
            break
        used += width
        rows.append(row)

    text = "\n".join(rows) + "\n" + " " * (size - used)
    assert len(text.encode("utf-8")) == size
    snippets, expected = [], []
    starts = [0]
    for row in rows:
        starts.append(starts[-1] + len(row) + 1)

    for i in range(50):
        group = i % 4
        index = ((i + 1) * len(rows) // 51) & ~1
        index += (i // 4) % 2
        row = rows[index]
        span = (starts[index], starts[index + 1] - 1)
        if group == 0:
            snippet, method = row, "exact"
        elif group == 1:
            snippet, method = " ".join(row.split()), "normalized"
        elif group == 2:
            snippet = normalize(row).replace("signed receipts", "singed receipt")
            method = "fuzzy"
        else:
            snippet, method, span = f"♠♣☂Ω unmatched kryptonite marker {i:06}", None, None
        snippets.append(snippet)
        expected.append((method, span))
    return text, snippets, expected


def difflib_align(text, snippets):
    """Use exact/whitespace row lookup, then SequenceMatcher on token-indexed rows."""
    exact, whitespace = {}, {}
    fuzzy, spans = [], []
    by_token = defaultdict(list)
    for match in re.finditer(r"[^\n]+", text):
        row = match.group()
        if not row.strip():
            continue
        span = match.span()
        exact.setdefault(row, span)
        whitespace.setdefault(" ".join(row.split()), span)
        key = normalize(row)
        for token in set(key.split()):
            by_token[token].append(len(fuzzy))
        fuzzy.append(key)
        spans.append(span)

    results = []
    for snippet in snippets:
        span = exact.get(snippet) or whitespace.get(" ".join(snippet.split()))
        if span is None:
            key = normalize(snippet)
            postings = [by_token[token] for token in key.split() if token in by_token]
            best = 0.80
            for index in min(postings, key=len, default=()):
                score = SequenceMatcher(None, key, fuzzy[index], autojunk=False).ratio()
                if score >= best and (span is None or score > best):
                    best, span = score, spans[index]
        results.append(span)
    return results


def cli_align(text, snippets):
    result = subprocess.run(
        [str(BINARY), "align", "--snippets", json.dumps(snippets)],
        input=text.encode("utf-8"),
        capture_output=True,
        check=True,
    )
    return json.loads(result.stdout)["matches"]


def check_core(text, matches, expected):
    char_to_byte = [0]
    for ch in text:
        char_to_byte.append(char_to_byte[-1] + len(ch.encode("utf-8")))
    assert len(matches) == len(expected)
    for hit, (method, span) in zip(matches, expected):
        assert hit["matched"] == (span is not None), hit
        assert hit["method"] == method, hit
        if span is None:
            assert hit["confidence"] == 0.0, hit
            assert all(hit[key] is None for key in (
                "start_char", "end_char", "start_byte", "end_byte", "start_line", "end_line"
            )), hit
        else:
            start, end = span
            line = text.count("\n", 0, start) + 1
            assert (hit["start_char"], hit["end_char"]) == span, hit
            assert (hit["start_byte"], hit["end_byte"]) == (char_to_byte[start], char_to_byte[end]), hit
            assert (hit["start_line"], hit["end_line"]) == (line, line), hit


def measure(operation, check):
    samples = []
    for _ in range(RUNS):
        start = perf_counter()
        result = operation()
        samples.append((perf_counter() - start) * 1000)
        check(result)
    return statistics.median(samples)


def main():
    if not BINARY.is_file():
        raise SystemExit("Build the release CLI first with cargo build --release.")
    try:
        from langextract_core import align_snippets as binding_align
    except ModuleNotFoundError as error:
        if error.name != "langextract_core":
            raise
        binding_align = None

    columns = ["Corpus (UTF-8 bytes)", "Rust CLI (ms)", "Python difflib (ms)", "difflib / CLI"]
    if binding_align is not None:
        columns += ["PyO3 (ms)", "difflib / PyO3"]
    report = [
        "# Alignment benchmark",
        "",
        f"Median wall time over {RUNS} runs on {sys.platform}, Python {sys.version.split()[0]}. "
        "Each deterministic mixed Arabic/English corpus uses 50 snippets "
        "(13 exact, 13 whitespace-normalized, 12 fuzzy, 12 missing).",
        "",
        "CLI timings include startup, UTF-8 encoding, I/O and JSON decoding. "
        "The difflib baseline builds a row index and scores candidates with "
        "SequenceMatcher.ratio() on rows sharing the rarest query token. "
        "The Rust core searches token windows across the full source with Levenshtein. "
        "All timed runs are checked against the expected spans outside the timing window.",
        "",
        "| " + " | ".join(columns) + " |",
        "| " + " | ".join(["---:"] * len(columns)) + " |",
    ]
    for size in (100_000, 1_000_000):
        text, snippets, expected = corpus(size)

        def check_baseline(results):
            assert results == [span for _, span in expected], results

        cli = measure(lambda: cli_align(text, snippets), lambda hits: check_core(text, hits, expected))
        baseline = measure(lambda: difflib_align(text, snippets), check_baseline)
        row = [f"{size:,}", f"{cli:.3f}", f"{baseline:.3f}", f"{baseline / cli:.2f}×"]
        if binding_align is not None:
            binding = measure(
                lambda: binding_align(text, snippets), lambda hits: check_core(text, hits, expected)
            )
            row += [f"{binding:.3f}", f"{baseline / binding:.2f}×"]
        report.append("| " + " | ".join(row) + " |")

    if binding_align is None:
        report += ["", "The optional PyO3 module was unavailable in this Python environment."]
    output = "\n".join(report) + "\n"
    (ROOT / "benchmarks" / "RESULTS.md").write_text(output, encoding="utf-8")
    print(output, end="")


if __name__ == "__main__":
    main()
