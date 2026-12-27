//! Header-only accounting for dense, single-file Muse Glimmer 1.5 GGUF v3.
//! Deliberately reject unexpected layouts instead of inferring type from a filename.
#[path = "../../../../crates/core/src/gguf.rs"]
mod gguf;

use gguf::{MetadataReader, STRING};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::{
    collections::{BTreeMap, HashSet},
    env,
    fs::File,
    io::{Read, Seek},
};

// ggml/src/ggml-common.h, llama.cpp b13514. Count block scales as well as codes.
fn tensor(kind: u32, cols: u64, rows: u64) -> Option<(&'static str, u64)> {
    let (name, block, bytes) = match kind {
        0 => ("F32", 1, 4),
        1 => ("F16", 1, 2),
        8 => ("Q8_0", 32, 34),
        10 => ("Q2_K", 256, 84),
        11 => ("Q3_K", 256, 110),
        12 => ("Q4_K", 256, 144),
        13 => ("Q5_K", 256, 176),
        14 => ("Q6_K", 256, 210),
        16 => ("IQ2_XXS", 256, 66),
        17 => ("IQ2_XS", 256, 74),
        18 => ("IQ3_XXS", 256, 98),
        21 => ("IQ3_S", 256, 110),
        22 => ("IQ2_S", 256, 82),
        23 => ("IQ4_XS", 256, 136),
        30 => ("BF16", 1, 2),
        _ => return None,
    };
    if cols == 0 || rows == 0 || !cols.is_multiple_of(block) {
        return None;
    }
    Some((
        name,
        cols.checked_mul(rows)?
            .checked_div(block)?
            .checked_mul(bytes)?,
    ))
}

fn shape(r: &mut MetadataReader<impl Read + Seek>) -> Option<(u64, u64)> {
    let dims = r.u32()?;
    if !(1..=4).contains(&dims) {
        return None;
    }
    let cols = r.u64()?;
    let rows = if dims > 1 { r.u64()? } else { 1 };
    // UD-IQ2_XXS stores trailing unit axes, UD-Q4_K_XL omits them.
    for _ in 2..dims {
        if r.u64()? != 1 {
            return None;
        }
    }
    Some((cols, rows))
}

fn inspect(input: impl Read + Seek, file_bytes: u64) -> Option<Value> {
    let mut r = MetadataReader::new(input, file_bytes.min(128 << 20));
    if r.bytes::<4>()? != *b"GGUF" || r.u32()? != 3 {
        return None;
    }
    let n = r.u64()?;
    let kv = r.u64()?;
    if n != 52 * 14 + 3 || kv > 65_536 {
        return None;
    }
    let mut template = None;
    let mut arch = None;
    let mut alignment = 32;
    for _ in 0..kv {
        let key = r.string(1024)?;
        let kind = r.u32()?;
        match (key.as_str(), kind) {
            ("tokenizer.chat_template", STRING) => template = Some(r.string(1 << 20)?),
            ("general.architecture", STRING) => arch = Some(r.string(128)?),
            ("general.alignment", 4) => alignment = u64::from(r.u32()?),
            _ => r.skip_value(kind)?,
        }
    }
    if arch.as_deref() != Some("muse-glimmer") || !alignment.is_power_of_two() {
        return None;
    }
    let template = template?;
    let mut seen = HashSet::new();
    let mut entries = BTreeMap::new();
    let mut sizes = BTreeMap::new();
    let mut matrix_bytes = 0u64;
    let mut matrix_params = 0u64;
    let mut payload = 0u64;
    for _ in 0..n {
        let name = r.string(256)?;
        let label = name.strip_suffix(".weight")?;
        let (cols, rows) = shape(&mut r)?;
        let rank = if rows == 1 { 1 } else { 2 };
        let (dtype, bytes) = tensor(r.u32()?, cols, rows)?;
        let offset = r.u64()?;
        let group = match (label, rank) {
            ("output", 2) => "output",
            ("output_norm", 1) => "norm",
            ("token_embd", 2) => "embedding",
            _ => {
                let (idx, role) = label.strip_prefix("blk.")?.split_once('.')?;
                let layer = idx.parse::<u32>().ok()?;
                if layer >= 52 || idx != layer.to_string() {
                    return None;
                }
                match (role, rank) {
                    ("ffn_down", 2) if (cols, rows) == (19968, 6656) => "ffn_down",
                    ("ffn_gate" | "ffn_up", 2) if (cols, rows) == (6656, 19968) => "ffn_gate_up",
                    ("attn_q" | "attn_k" | "attn_v" | "attn_gate" | "attn_output", 2) => {
                        "attention"
                    }
                    (
                        "attn_norm"
                        | "attn_q_norm"
                        | "attn_k_norm"
                        | "ffn_norm"
                        | "post_attention_norm"
                        | "post_ffw_norm",
                        1,
                    ) => "norm",
                    _ => return None,
                }
            }
        };
        if !seen.insert(name) || sizes.insert(offset, bytes).is_some() {
            return None;
        }
        payload = payload.checked_add(bytes)?;
        if rank == 2 && group != "embedding" {
            matrix_bytes = matrix_bytes.checked_add(bytes)?;
            matrix_params = matrix_params.checked_add(cols.checked_mul(rows)?)?;
        }
        let (count, total) = entries.entry((group, dtype)).or_insert((0, 0u64));
        *count += 1;
        *total += bytes;
    }
    let start = r.offset().checked_next_multiple_of(alignment)?;
    let mut end = 0;
    for (offset, bytes) in sizes {
        if offset != end {
            return None;
        }
        end = offset
            .checked_add(bytes)?
            .checked_next_multiple_of(alignment)?;
    }
    if start.checked_add(end)? != file_bytes {
        return None;
    }
    let groups: Vec<_> = entries.into_iter().map(|((group, dtype), (count, total))|
        json!({"group": group, "type": dtype, "tensors": count, "bytes": total})).collect();
    Some(json!({
        "architecture": arch, "file_bytes": file_bytes, "tensors": n,
        "payload_bytes": payload, "data_offset": start, "groups": groups,
        "chat_template_sha256": format!("{:x}", Sha256::digest(template.as_bytes())),
        "chat_template_bytes": template.len(),
        "dense_matrix_bytes": matrix_bytes, "dense_matrix_params": matrix_params
    }))
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut args = env::args_os().skip(1);
    if args.len() != 1 {
        return Err("usage: muse-matrix-bytes FILE.gguf".into());
    }
    let path = args.next().unwrap();
    let file = File::open(path)?;
    let size = file.metadata()?.len();
    let result = inspect(file, size).ok_or("unsupported, corrupt or incomplete dense Muse GGUF")?;
    println!("{}", serde_json::to_string_pretty(&result)?);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Cursor;

    #[test]
    fn quantized_block_sizes_and_dimensions() {
        assert_eq!(tensor(16, 6656, 19968), Some(("IQ2_XXS", 26 * 19968 * 66)));
        assert_eq!(tensor(12, 19968, 6656), Some(("Q4_K", 78 * 6656 * 144)));
        assert_eq!(tensor(16, 255, 256), None);
        assert_eq!(tensor(0, u64::MAX, 1), None);
        assert_eq!(tensor(999, 1, 1), None);
    }

    #[test]
    fn allows_only_trailing_unit_axes() {
        let parse = |dims: &[u64]| {
            let mut data = (dims.len() as u32).to_le_bytes().to_vec();
            for dim in dims {
                data.extend(dim.to_le_bytes());
            }
            shape(&mut MetadataReader::new(Cursor::new(data), 64))
        };
        assert_eq!(parse(&[6656]), Some((6656, 1)));
        assert_eq!(parse(&[6656, 19968]), parse(&[6656, 19968, 1, 1]));
        assert_eq!(parse(&[6656, 19968, 2]), None);
        assert_eq!(parse(&[]), None);
    }

    #[test]
    fn rejects_short_or_non_muse_files() {
        assert!(inspect(Cursor::new(b"GGUF"), 4).is_none());
        assert!(inspect(Cursor::new(b"GGUF\x03\0\0\0"), 8).is_none());
        assert!(inspect(Cursor::new([0; 24]), 24).is_none());
    }
}
