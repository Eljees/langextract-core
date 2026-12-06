#![forbid(unsafe_code)]

pub mod align;
pub mod chunk;
pub mod clean;

#[cfg(feature = "python")]
mod python;

pub use align::{align_snippets, align_snippets_with_threshold, DEFAULT_FUZZY_THRESHOLD};
pub use chunk::chunk_text;
pub use clean::clean_text;
