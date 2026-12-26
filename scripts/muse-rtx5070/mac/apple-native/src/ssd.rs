//! Gather only the requested rows from a local affine embedding. Positional
//! reads do not imply physical I/O: macOS can satisfy them from its page cache.
use super::{Plane, VOCAB};
use anyhow::{ensure, Context, Result};
use serde::Deserialize;
use std::{collections::HashMap, fs::File, io::Read, os::unix::fs::FileExt, path::PathBuf};

#[derive(Deserialize)]
struct Tensor {
    data_offsets: [u64; 2],
    shape: [u32; 2],
    dtype: String,
}

struct Table {
    file: File,
    first: u64,
    row_bytes: usize,
}

impl Table {
    fn new(file: &File, start: u64, t: Tensor, index: usize) -> Result<Self> {
        let dtype = if index == 0 { "U32" } else { "BF16" };
        ensure!(
            t.dtype == dtype && t.shape[0] == VOCAB,
            "invalid embedding shape or type"
        );
        let row_bytes = t.shape[1] as usize * if index == 0 { 4 } else { 2 };
        ensure!(
            (4..=65536).contains(&row_bytes) && row_bytes.is_multiple_of(4),
            "bad row size"
        );
        let [lo, hi] = t.data_offsets;
        ensure!(
            start.checked_add(hi).context("offset overflow")? <= file.metadata()?.len()
                && hi.checked_sub(lo) == Some(row_bytes as u64 * u64::from(VOCAB)),
            "invalid embedding extent"
        );
        Ok(Self {
            file: file.try_clone()?,
            first: start + lo,
            row_bytes,
        })
    }

    fn rows(&self, ids: &[u32]) -> Result<Vec<u32>> {
        let mut row = vec![0; self.row_bytes];
        let mut words = Vec::with_capacity(self.row_bytes / 4 * ids.len());
        for id in ids {
            ensure!(*id < VOCAB, "invalid embedding index");
            self.file.read_exact_at(
                &mut row,
                self.first + u64::from(*id) * self.row_bytes as u64,
            )?;
            words.extend(
                row.as_chunks::<4>()
                    .0
                    .iter()
                    .map(|&w| u32::from_le_bytes(w)),
            );
        }
        Ok(words)
    }
}

pub struct Disk([Table; 3]);

impl Disk {
    pub fn open(shards: &[PathBuf]) -> Result<Self> {
        let mut tables = HashMap::new();
        for shard in shards {
            let mut file = File::open(shard)?;
            let mut len = [0; 8];
            file.read_exact(&mut len)?;
            let n = u64::from_le_bytes(len);
            ensure!(
                (2..=32 * 1024 * 1024).contains(&n),
                "invalid safetensors header length"
            );
            let mut header = vec![0; n as usize];
            file.read_exact(&mut header)?;
            let tensors: HashMap<String, serde_json::Value> = serde_json::from_slice(&header)?;
            for (key, value) in tensors {
                let normalized = key.strip_prefix("language_model.").unwrap_or(&key);
                let suffix = normalized
                    .strip_prefix("model.embed_tokens.")
                    .or_else(|| normalized.strip_prefix("model.language_model.embed_tokens."));
                let Some(i) = ["weight", "scales", "biases"]
                    .iter()
                    .position(|&s| Some(s) == suffix)
                else {
                    continue;
                };
                let t = Table::new(&file, n + 8, serde_json::from_value(value)?, i)?;
                ensure!(tables.insert(i, t).is_none(), "duplicate embedding plane");
            }
        }
        let mut get = |n| tables.remove(&n).context("missing embedding plane");
        Ok(Self([get(0)?, get(1)?, get(2)?]))
    }

    pub fn gather(&self, ids: &[u32]) -> Result<Rows> {
        let [w, s, b] = &self.0;
        Ok(Rows([w.rows(ids)?, s.rows(ids)?, b.rows(ids)?]))
    }
}

pub struct Rows([Vec<u32>; 3]);

impl Rows {
    pub fn descriptors(&self) -> [Plane; 3] {
        self.0.each_ref().map(|v| Plane {
            data: v.as_ptr(),
            words: v.len(),
        })
    }

    pub fn bytes(&self) -> usize {
        self.0.iter().map(|v| v.len() * 4).sum()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;

    #[test]
    fn repeated_rows_and_eof() -> Result<()> {
        let path = std::env::temp_dir().join(format!("muse-gather-{}", std::process::id()));
        let mut f = File::options()
            .read(true)
            .write(true)
            .create_new(true)
            .open(&path)?;
        std::fs::remove_file(path)?;
        f.write_all(&[0; 12])?;
        f.write_all(&123u32.to_le_bytes())?;
        f.write_all(&456u32.to_le_bytes())?;
        // Header points past EOF. Reject this before any pointer crosses the ABI.
        let make = || Tensor {
            data_offsets: [0, u64::from(VOCAB) * 4],
            shape: [VOCAB, 1],
            dtype: "U32".into(),
        };
        assert!(Table::new(&f, 12, make(), 0).is_err());
        f.set_len(12 + u64::from(VOCAB) * 4)?;
        let table = Table::new(&f, 12, make(), 0)?;
        assert_eq!(table.rows(&[1, 0, 1])?, [456, 123, 456]);
        assert!(table.rows(&[VOCAB]).is_err());
        Ok(())
    }
}
