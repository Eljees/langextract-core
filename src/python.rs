use crate::{align_snippets_with_threshold, chunk_text, clean_text, DEFAULT_FUZZY_THRESHOLD};
use pyo3::exceptions::PyValueError;
use pyo3::prelude::*;
use pyo3::types::PyDict;

macro_rules! record_dict {
    ($py:expr, $record:ident, $($field:ident),+ $(,)?) => {{
        let dict = PyDict::new($py);
        $(dict.set_item(stringify!($field), $record.$field)?;)+
        Ok(dict)
    }};
}

#[pyfunction(name = "clean_text")]
fn py_clean_text<'py>(py: Python<'py>, text: &str) -> PyResult<Bound<'py, PyDict>> {
    let record = py.detach(|| clean_text(text));
    record_dict!(py, record, text, lines_in, lines_out)
}

#[pyfunction(name = "chunk_text", signature = (text, max_chars = 4000, overlap = 200))]
fn py_chunk_text<'py>(
    py: Python<'py>,
    text: &str,
    max_chars: usize,
    overlap: usize,
) -> PyResult<Vec<Bound<'py, PyDict>>> {
    let result = py
        .detach(|| chunk_text(text, max_chars, overlap))
        .map_err(PyValueError::new_err)?;
    result
        .chunks
        .into_iter()
        .map(|record| {
            record_dict!(py, record, id, start_line, end_line, start_byte, end_byte, text)
        })
        .collect()
}

#[pyfunction(name = "align_snippets", signature = (text, snippets, fuzzy_threshold = DEFAULT_FUZZY_THRESHOLD))]
fn py_align_snippets<'py>(
    py: Python<'py>,
    text: &str,
    snippets: Vec<String>,
    fuzzy_threshold: f64,
) -> PyResult<Vec<Bound<'py, PyDict>>> {
    let result = py
        .detach(|| align_snippets_with_threshold(text, &snippets, fuzzy_threshold))
        .map_err(PyValueError::new_err)?;
    result
        .matches
        .into_iter()
        .map(|record| {
            record_dict!(
                py, record, snippet, matched, method, start_line, end_line, start_char, end_char,
                start_byte, end_byte, confidence,
            )
        })
        .collect()
}

#[pymodule]
fn langextract_core(module: &Bound<'_, PyModule>) -> PyResult<()> {
    module.add_function(wrap_pyfunction!(py_clean_text, module)?)?;
    module.add_function(wrap_pyfunction!(py_chunk_text, module)?)?;
    module.add_function(wrap_pyfunction!(py_align_snippets, module)?)?;
    Ok(())
}
