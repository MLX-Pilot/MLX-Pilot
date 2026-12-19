use super::{open_regular, MIB, PLE_FILE, Q3_FILE};
use mlx_ollama_core::gguf::{MetadataReader, STRING};
use serde::{Deserialize, Serialize};
use std::{
    collections::{BTreeMap, HashMap},
    fs::File,
    io::Read,
    path::{Path, PathBuf},
};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ModelInfo {
    pub architecture: String,
    pub quantization: String,
    pub layers: u32,
    pub embedding: u32,
    pub expert_hidden: u32,
    pub experts: u32,
    pub top_k: u32,
    pub max_context: u32,
    pub kv_heads: u32,
    pub attention_layers: u32,
    pub model_bytes: u64,
    pub ple_bytes: u64,
    pub expert_bytes: u64,
    pub tensor_count: u32,
    pub layouts: BTreeMap<String, u32>,
    pub q3_layers: Vec<u32>,
    pub slot_bytes_per_layer: Vec<u64>,
}

struct Tensor {
    shape: Vec<u64>,
    kind: u32,
    bytes: u64,
    offset: u64,
}

struct Directory {
    architecture: Option<String>,
    metadata: HashMap<String, u32>,
    tensors: HashMap<String, Tensor>,
}

// Strata 0.2.32, engine/include/strata/quant/strata-quant-common.h. ID 42 is Strata Q2_0.
fn tensor_bytes(shape: &[u64], kind: u32) -> Option<u64> {
    let (block, bytes): (u64, u64) = match kind {
        0 => (1, 4),
        8 => (32, 34),
        10 => (256, 84),
        11 => (256, 110),
        12 => (256, 144),
        13 => (256, 176),
        14 => (256, 210),
        30 => (1, 2),
        42 => (64, 18),
        _ => return None,
    };
    let (&columns, rows) = shape.split_first()?;
    if columns % block != 0 || shape.contains(&0) {
        return None;
    }
    rows.iter()
        .try_fold((columns / block).checked_mul(bytes)?, |size, &d| {
            size.checked_mul(d)
        })
}

fn directory(file: File, len: u64, count: u64) -> Option<Directory> {
    let mut reader = MetadataReader::new(file, len.min(32 * MIB));
    if reader.bytes::<4>()? != *b"GGUF" || reader.u32()? != 3 || reader.u64()? != count {
        return None;
    }
    let metadata_count = reader.u64()?;
    if metadata_count > 8192 {
        return None;
    }
    let mut result = Directory {
        architecture: None,
        metadata: HashMap::new(),
        tensors: HashMap::new(),
    };
    for _ in 0..metadata_count {
        let key = reader.string(4096)?;
        let kind = reader.u32()?;
        if key == "general.architecture" {
            if kind != STRING || result.architecture.is_some() {
                return None;
            }
            result.architecture = Some(reader.string(128)?);
        } else if kind == 4 {
            if result.metadata.insert(key, reader.u32()?).is_some() {
                return None;
            }
        } else {
            reader.skip_value(kind)?;
        }
    }
    if result
        .metadata
        .get("general.alignment")
        .copied()
        .unwrap_or(32)
        != 32
    {
        return None;
    }
    let mut ranges = Vec::new();
    for _ in 0..count {
        let key = reader.string(256)?;
        let rank = reader.u32()?;
        if !(1..=4).contains(&rank) {
            return None;
        }
        let shape = (0..rank)
            .map(|_| reader.u64())
            .collect::<Option<Vec<_>>>()?;
        let kind = reader.u32()?;
        let start = reader.u64()?;
        let bytes = tensor_bytes(&shape, kind)?;
        let end = start.checked_add(bytes)?;
        if start % 32 != 0
            || result
                .tensors
                .insert(
                    key,
                    Tensor {
                        shape,
                        kind,
                        bytes,
                        offset: start,
                    },
                )
                .is_some()
        {
            return None;
        }
        ranges.push((start, end));
    }
    let payload = len.checked_sub(reader.offset().next_multiple_of(32))?;
    ranges.sort_unstable();
    let mut previous = 0;
    for (start, end) in ranges {
        if start < previous || end > payload {
            return None;
        }
        previous = end;
    }
    for t in result.tensors.values_mut() {
        t.offset += len - payload;
    }
    (previous == payload).then_some(result)
}

// The executor dereferences the prepared offsets rather than the source GGUF directory.
pub(super) fn verify_prepared(paths: &[PathBuf]) -> Result<(), String> {
    let find = |name: &str| {
        paths
            .iter()
            .find(|p| p.file_name().is_some_and(|n| n.eq_ignore_ascii_case(name)))
    };
    let Some(source) = find(Q3_FILE) else {
        return Ok(());
    };
    let trunk = find("trunk40-GSQ-RCO-Q3_K.gguf").ok_or("Missing Q3_K trunk")?;
    let index = find("native_experts.txt").ok_or("Missing Q3_K expert index")?;
    let (file, meta) = open_regular(source)?;
    let original = directory(file, meta.len(), 911).ok_or("Invalid Q3_K directory")?;
    let (file, meta) = open_regular(trunk)?;
    let prepared = directory(file, meta.len(), 1021).ok_or("Invalid Q3_K trunk")?;
    let (mut file, meta) = open_regular(index)?;
    if meta.len() > 64 * 1024 {
        return Err("Oversized expert index".into());
    }
    let mut index = String::new();
    file.read_to_string(&mut index).map_err(|e| e.to_string())?;
    verify_index(&original, &prepared, &index)
        .ok_or_else(|| "Q3_K expert index and GGUF layout mismatch".into())
}

fn verify_index(original: &Directory, prepared: &Directory, index: &str) -> Option<()> {
    if prepared.architecture.as_deref() != Some("qwen4exp")
        || prepared.metadata.get("qwen4exp.block_count") != Some(&40)
    {
        return None;
    }
    let mut entries = index
        .lines()
        .map(str::trim)
        .filter(|l| !l.is_empty() && !l.starts_with('#'));
    let mut offset = 0;
    for layer in 0..40 {
        let expert = |part: &str| {
            let key = format!("blk.{layer}.ffn_{part}_exps.weight");
            let actual = prepared.tensors.get(&key)?;
            let source = original.tensors.get(&key)?;
            (source.shape == actual.shape && source.kind == actual.kind).then_some(actual)
        };
        let (gate, up, down) = (expert("gate")?, expert("up")?, expert("down")?);
        let bytes = gate.bytes.checked_add(up.bytes)?.checked_add(down.bytes)?;
        let expected = [
            layer,
            u64::from(gate.kind),
            u64::from(down.kind),
            offset,
            bytes / 256,
            gate.offset,
            up.offset,
            down.offset,
        ];
        if !entries
            .next()?
            .split_whitespace()
            .map(|s| s.parse::<u64>().ok())
            .eq(expected.map(Some))
        {
            return None;
        }
        offset = offset.checked_add(bytes)?;
    }
    (entries.next().is_none()).then_some(())
}

fn quant(kind: u32) -> Option<&'static str> {
    match kind {
        10 => Some("Q2_K"),
        11 => Some("Q3_K"),
        13 => Some("Q5_K"),
        42 => Some("Q2_0"),
        _ => None,
    }
}

fn analyze(main: Directory, model_bytes: u64, ple_bytes: u64) -> Option<ModelInfo> {
    let architecture = main.architecture?;
    if architecture != "qwen4exp" {
        return None;
    }
    let field = |name: &str| main.metadata.get(&format!("qwen4exp.{name}")).copied();
    for (key, expected) in [
        ("block_count", 41),
        ("nextn_predict_layers", 1),
        ("embedding_length", 2048),
        ("expert_count", 256),
        ("expert_used_count", 8),
        ("expert_feed_forward_length", 512),
        ("attention.head_count", 16),
        ("attention.head_count_kv", 2),
        ("attention.key_length", 256),
        ("attention.value_length", 256),
        ("full_attention_interval", 4),
    ] {
        if field(key)? != expected {
            return None;
        }
    }
    let mut result = ModelInfo {
        architecture,
        quantization: "GSQ-RCO-Q3_K".into(),
        layers: 40,
        embedding: field("embedding_length")?,
        expert_hidden: field("expert_feed_forward_length")?,
        experts: field("expert_count")?,
        top_k: field("expert_used_count")?,
        max_context: field("context_length")?,
        kv_heads: field("attention.head_count_kv")?,
        attention_layers: 40 / field("full_attention_interval")?,
        model_bytes,
        ple_bytes,
        expert_bytes: 0,
        tensor_count: main.tensors.len() as u32,
        layouts: BTreeMap::new(),
        q3_layers: Vec::new(),
        slot_bytes_per_layer: Vec::new(),
    };
    for layer in 0..=result.layers {
        let get = |name: &str| {
            main.tensors
                .get(&format!("blk.{layer}.ffn_{name}_exps.weight"))
        };
        let (gate, up, down) = (get("gate")?, get("up")?, get("down")?);
        if gate.kind != up.kind
            || gate.shape != [2048, 512, 256]
            || up.shape != gate.shape
            || down.shape != [512, 2048, 256]
        {
            return None;
        }
        if layer == result.layers {
            if (gate.kind, down.kind) != (12, 12) {
                return None;
            }
            continue; // The MTP layer has a separate pool.
        }
        let key = format!("{}/{}", quant(gate.kind)?, quant(down.kind)?);
        *result.layouts.entry(key).or_default() += 1;
        if (gate.kind, down.kind) == (11, 11) {
            result.q3_layers.push(layer);
        }
        let bytes = gate.bytes.checked_add(up.bytes)?.checked_add(down.bytes)?;
        result.expert_bytes = result.expert_bytes.checked_add(bytes)?;
        result
            .slot_bytes_per_layer
            .push(bytes / u64::from(result.experts));
    }
    for (pair, n) in [
        ("Q3_K/Q3_K", 17),
        ("Q2_K/Q3_K", 13),
        ("Q2_K/Q2_K", 4),
        ("Q3_K/Q2_K", 2),
        ("Q2_0/Q3_K", 1),
        ("Q2_0/Q2_K", 1),
        ("Q3_K/Q2_0", 1),
        ("Q5_K/Q2_K", 1),
    ] {
        if result.layouts.get(pair) != Some(&n) {
            return None;
        }
    }
    Some(result)
}

/// Inspect headers only. The authorized build verifies the corresponding payload hashes.
pub fn inspect(model: &Path) -> Result<ModelInfo, String> {
    if model.file_name().and_then(|n| n.to_str()) != Some(Q3_FILE) {
        return Err(
            "Only Qwen4 35B A3B GSQ-RCO Q3_K with the Q8_0 n-gram table is supported".into(),
        );
    }
    let (file, meta) = open_regular(model)?;
    let (ple, pmeta) = open_regular(&model.with_file_name(PLE_FILE))?;
    if (meta.len(), pmeta.len()) != (16_614_736_160, 21_760_487_616) {
        return Err("Unexpected Q3_K or PLE file size".into());
    }
    let table = directory(ple, pmeta.len(), 1).ok_or("Invalid GGUF n-gram table")?;
    let embedding = table
        .tensors
        .get("per_layer_token_embd.weight")
        .ok_or("Missing PLE tensor")?;
    if embedding.shape != [128, 160_003_584] || embedding.kind != 8 {
        return Err("Incompatible PLE layout".into());
    }
    let main = directory(file, meta.len(), 911).ok_or("Invalid Q3_K tensor directory")?;
    analyze(main, meta.len(), pmeta.len())
        .ok_or_else(|| "Unsupported Qwen4 architecture or MoE layout".into())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn quant_block_sizes_and_overflow() {
        assert_eq!(tensor_bytes(&[256, 2], 11), Some(220));
        assert_eq!(tensor_bytes(&[64, 2], 42), Some(36));
        assert_eq!(tensor_bytes(&[128], 11), None);
        assert_eq!(tensor_bytes(&[32, 0], 8), None);
        assert_eq!(tensor_bytes(&[256, u64::MAX], 13), None);
        assert_eq!(tensor_bytes(&[256], 99), None);
    }

    #[test]
    fn rejects_truncation_and_overlapping_intervals() {
        let mut file = b"GGUF".to_vec();
        file.extend(3u32.to_le_bytes());
        file.extend(2u64.to_le_bytes());
        file.extend(0u64.to_le_bytes());
        for (name, offset) in [(b'a', 0u64), (b'b', 32)] {
            file.extend(1u64.to_le_bytes());
            file.push(name);
            file.extend(1u32.to_le_bytes());
            file.extend(8u64.to_le_bytes());
            file.extend(0u32.to_le_bytes());
            file.extend(offset.to_le_bytes());
        }
        let offset = file.len() - 8;
        file.resize(file.len().next_multiple_of(32) + 64, 0);
        let parse = |bytes: &[u8]| {
            let f = tempfile::NamedTempFile::new().unwrap();
            std::fs::write(f.path(), bytes).unwrap();
            directory(f.reopen().unwrap(), bytes.len() as u64, 2)
        };
        assert!(parse(&file).is_some());
        assert!(parse(&file[..file.len() - 1]).is_none());
        file[offset] = 0;
        assert!(parse(&file).is_none());
    }
}
