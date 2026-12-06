"""Stress test langextract-core across multilingual edge cases (Arabic RTL, CJK, repeated mentions)."""

import json
import os
import subprocess
import sys
from pathlib import Path

sys.stdout.reconfigure(encoding="utf-8")


def get_align_fn():
    try:
        import langextract_core

        return lambda text, snippets: ("pyo3", langextract_core.align_snippets(text, snippets))
    except ModuleNotFoundError:
        pass

    root = Path(__file__).resolve().parents[1]
    exe = "langextract-core.exe" if os.name == "nt" else "langextract-core"
    bin_path = root / "target" / "release" / exe
    if not bin_path.exists():
        bin_path = root / "target" / "debug" / exe
    if not bin_path.exists():
        raise RuntimeError(f"Binary not found: {bin_path}. Run `cargo build --release` first.")

    def cli_align(text, snippets):
        proc = subprocess.run(
            [str(bin_path), "align", "--snippets", json.dumps(snippets)],
            input=text.encode("utf-8"),
            capture_output=True,
            check=True,
        )
        return json.loads(proc.stdout.decode("utf-8"))["matches"]

    return lambda text, snippets: ("cli", cli_align(text, snippets))


def run_suite_arabic(align_fn):
    text = (
        "تَقْرِيرُ المَـدْرَسَةِ الأَهْلِيَّةِ لِعَام 2026 في القاهرة.\n"
        "إِدارَةُ الأَعْمَالِ وَالمُؤَسَّسَاتِ تُقَدِّمُ خِدْمَاتٍ مُمَيَّزَةً.\n"
        "Contact support@example.com for 100% verification."
    )
    snippets = [
        "تقرير المدرسة الاهلية",
        "ادارة الاعمال",
        "2026 في القاهرة",
        "support@example.com for 100%",
        "شركة غير موجودة",
    ]
    _, matches = align_fn(text, snippets)
    passed, total = 0, len(snippets)

    if matches[0]["matched"]:
        passed += 1
    if matches[1]["matched"]:
        passed += 1
    if matches[2]["matched"]:
        passed += 1
    if matches[3]["matched"]:
        passed += 1
    if not matches[4]["matched"]:
        passed += 1

    return {"passed": passed, "failed": total - passed, "total": total}


def run_suite_cjk(align_fn):
    text = (
        "言語抽出コアはRust言語で実装された超高速テキストアライメントツールです。"
        "自然言語処理（NLP）タスクにおいて、抽出されたフレーズと原文の位置合わせを行います。"
        "人工智能和自然语言处理技术在多语言文本分析中发挥着重要作用。"
    )
    snippets = [
        "言語抽出コア",
        "Rust言語で実装",
        "自然言語処理",
        "人工智能和自然语言处理",
        "不存在的句子",
    ]
    _, matches = align_fn(text, snippets)
    passed, total = 0, len(snippets)

    for i in range(4):
        if matches[i]["matched"]:
            passed += 1
    if not matches[4]["matched"]:
        passed += 1

    return {"passed": passed, "failed": total - passed, "total": total}


def run_suite_repeated(align_fn):
    text = (
        "First mention of Acme Corp was in Q1.\n"
        "Second mention of Acme Corp was in Q2.\n"
        "Third mention of Acme Corp was in Q3."
    )
    snippets = ["Acme Corp", "Acme Corp", "Acme Corp"]
    _, matches = align_fn(text, snippets)
    passed, total = 0, len(snippets)

    prev_byte = -1
    for m in matches:
        if m["matched"] and m["start_byte"] is not None and m["start_byte"] > prev_byte:
            passed += 1
            prev_byte = m["start_byte"]

    return {"passed": passed, "failed": total - passed, "total": total}


def main():
    try:
        align_fn = get_align_fn()
        engine, _ = align_fn("test", ["test"])
    except Exception as exc:
        print(json.dumps({"status": "error", "message": str(exc)}))
        sys.exit(0)

    res_ar = run_suite_arabic(align_fn)
    res_cjk = run_suite_cjk(align_fn)
    res_rep = run_suite_repeated(align_fn)

    tot_pass = res_ar["passed"] + res_cjk["passed"] + res_rep["passed"]
    tot_fail = res_ar["failed"] + res_cjk["failed"] + res_rep["failed"]

    summary = {
        "engine": engine,
        "suites": {
            "arabic_rtl": res_ar,
            "cjk": res_cjk,
            "repeated_mentions": res_rep,
        },
        "total_passed": tot_pass,
        "total_failed": tot_fail,
        "status": "success",
    }
    print(json.dumps(summary, indent=2, ensure_ascii=False))
    sys.exit(0)


if __name__ == "__main__":
    main()
