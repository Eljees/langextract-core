"""150x faster Rust grounding, chunking, and multilingual alignment core for google/langextract."""

from __future__ import annotations

from typing import Any, Sequence

from ._native import align_snippets, chunk_text, clean_text

__version__ = "0.3.0"
__all__ = [
    "__version__",
    "align_snippets",
    "chunk_text",
    "clean_text",
    "accelerate_langextract",
    "unpatch_langextract",
]

_ORIGINAL_ALIGN_EXTRACTIONS = None


def accelerate_langextract() -> bool:
    """Monkey-patch `google/langextract`'s `WordAligner.align_extractions` with the Rust engine.

    Returns True if patched, False if already patched. Raises ImportError if `langextract`
    is not installed in the current Python environment.
    """
    global _ORIGINAL_ALIGN_EXTRACTIONS
    from langextract.core import data as lx_data
    from langextract.resolver import WordAligner

    if _ORIGINAL_ALIGN_EXTRACTIONS is not None:
        return False

    _ORIGINAL_ALIGN_EXTRACTIONS = WordAligner.align_extractions

    def _fast_align_extractions(
        self: Any,
        extraction_groups: Sequence[Sequence[Any]],
        source_text: str,
        token_offset: int = 0,
        char_offset: int = 0,
        delim: str = "\u241f",
        enable_fuzzy_alignment: bool = True,
        fuzzy_alignment_threshold: float = 0.75,
        accept_match_lesser: bool = True,
        tokenizer_impl: Any = None,
        *,
        fuzzy_alignment_algorithm: str = "lcs",
        fuzzy_alignment_min_density: float = 1 / 3,
        exact_alignment_algorithm: str = "dp",
    ) -> Sequence[Sequence[Any]]:
        flat_extractions = []
        group_sizes = []
        for group in extraction_groups:
            group_sizes.append(len(group))
            flat_extractions.extend(group)

        if not flat_extractions:
            return extraction_groups

        snippets = [str(e.extraction_text) for e in flat_extractions]
        threshold = float(fuzzy_alignment_threshold) if enable_fuzzy_alignment else 1.0
        hits = align_snippets(source_text, snippets, threshold)

        for ext, hit in zip(flat_extractions, hits):
            if hit["matched"]:
                ext.char_interval = lx_data.CharInterval(
                    start_pos=char_offset + hit["start_char"],
                    end_pos=char_offset + hit["end_char"],
                )
                ext.alignment_status = (
                    lx_data.AlignmentStatus.MATCH_EXACT
                    if hit["method"] in ("exact", "normalized")
                    else lx_data.AlignmentStatus.MATCH_FUZZY
                )
            else:
                ext.char_interval = None
                ext.alignment_status = None

        out = []
        cursor = 0
        for size in group_sizes:
            out.append(list(flat_extractions[cursor : cursor + size]))
            cursor += size
        return out

    WordAligner.align_extractions = _fast_align_extractions
    return True


def unpatch_langextract() -> bool:
    """Restore `google/langextract`'s original Python `WordAligner.align_extractions`."""
    global _ORIGINAL_ALIGN_EXTRACTIONS
    if _ORIGINAL_ALIGN_EXTRACTIONS is None:
        return False
    from langextract.resolver import WordAligner

    WordAligner.align_extractions = _ORIGINAL_ALIGN_EXTRACTIONS
    _ORIGINAL_ALIGN_EXTRACTIONS = None
    return True
