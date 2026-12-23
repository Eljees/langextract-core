import pytest

from langextract_core import align_snippets


@pytest.mark.parametrize(
    ("query", "method"),
    [("型番(42):東京-7", "exact"), ("型番(42):東亰-7", "fuzzy")],
)
def test_mixed_cjk_alignment_offsets(query, method):
    text = "導入:\nID= 型番(42):東京-7 完了."
    original = "型番(42):東京-7"

    (hit,) = align_snippets(text, [query])
    assert hit["matched"]
    assert hit["method"] == method
    assert (hit["start_char"], hit["end_char"]) == (8, 19)
    assert (hit["start_byte"], hit["end_byte"]) == (12, 31)
    assert (hit["start_line"], hit["end_line"]) == (2, 2)
    assert text[hit["start_char"]:hit["end_char"]] == original
    assert (
        text.encode("utf-8")[hit["start_byte"]:hit["end_byte"]].decode("utf-8")
        == original
    )
