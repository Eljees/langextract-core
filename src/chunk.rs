use serde::Serialize;

#[derive(Debug, Serialize, PartialEq, Eq)]
pub struct Chunk {
    pub id: usize,
    pub start_line: usize,
    pub end_line: usize,
    pub start_byte: usize,
    pub end_byte: usize,
    pub text: String,
}

#[derive(Debug, Serialize, PartialEq, Eq)]
pub struct ChunkResult {
    pub chunks: Vec<Chunk>,
}

#[derive(Clone, Copy)]
struct CharMeta {
    byte_offset: usize,
    line_number: usize,
}

pub fn chunk_text(input: &str, max_chars: usize, overlap: usize) -> Result<ChunkResult, String> {
    if max_chars == 0 {
        return Err("max_chars must be greater than 0".to_string());
    }
    if overlap >= max_chars {
        return Err("overlap must be strictly less than max_chars".to_string());
    }
    if input.is_empty() {
        return Ok(ChunkResult { chunks: vec![] });
    }

    let mut char_metas: Vec<CharMeta> = Vec::with_capacity(input.chars().count());
    let mut current_line = 1;

    for (byte_idx, ch) in input.char_indices() {
        char_metas.push(CharMeta {
            byte_offset: byte_idx,
            line_number: current_line,
        });
        if ch == '\n' {
            current_line += 1;
        }
    }

    let total_chars = char_metas.len();
    let step = max_chars - overlap;
    let mut chunks = Vec::new();
    let mut id = 0;
    let mut start_idx = 0;

    while start_idx < total_chars {
        let end_idx = start_idx.saturating_add(max_chars).min(total_chars);
        let start_byte = char_metas[start_idx].byte_offset;
        let end_byte = if end_idx < total_chars {
            char_metas[end_idx].byte_offset
        } else {
            input.len()
        };

        let start_line = char_metas[start_idx].line_number;
        let end_line = char_metas[end_idx - 1].line_number;

        let text = input[start_byte..end_byte].to_string();

        chunks.push(Chunk {
            id,
            start_line,
            end_line,
            start_byte,
            end_byte,
            text,
        });

        id += 1;
        if end_idx == total_chars {
            break;
        }
        start_idx += step;
    }

    Ok(ChunkResult { chunks })
}
