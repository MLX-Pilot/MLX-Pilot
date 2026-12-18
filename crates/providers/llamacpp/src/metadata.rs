use std::collections::HashMap;
use std::fs::{self, File, Metadata};
use std::io::{BufReader, Read, Seek};
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::SystemTime;

type Template = (Option<String>, Option<String>);

#[derive(Debug)]
struct CachedTemplate {
    stamp: (u64, SystemTime),
    template: Option<Template>,
}

#[derive(Debug, Default)]
pub(super) struct TemplateCache(Mutex<HashMap<PathBuf, CachedTemplate>>);

impl TemplateCache {
    pub(super) fn read(&self, path: PathBuf) -> Option<Template> {
        let current = fs::metadata(&path).ok()?;
        if !current.is_file() {
            return None;
        }
        let stamp = file_stamp(&current);
        if let Some(stamp) = stamp {
            if let Some(cached) = self.0.lock().ok()?.get(&path) {
                if cached.stamp == stamp {
                    return cached.template.clone();
                }
            }
        }

        let file = File::open(&path).ok()?;
        let meta = file.metadata().ok()?;
        let template = read_template(file, meta.len());
        if let Some(stamp) = stamp.filter(|stamp| Some(*stamp) == file_stamp(&meta)) {
            let mut cache = self.0.lock().ok()?;
            if cache.len() >= 128 && !cache.contains_key(&path) {
                if let Some(old) = cache.keys().next().cloned() {
                    cache.remove(&old);
                }
            }
            cache.insert(
                path,
                CachedTemplate {
                    stamp,
                    template: template.clone(),
                },
            );
        }
        template
    }
}

fn file_stamp(metadata: &Metadata) -> Option<(u64, SystemTime)> {
    if !metadata.is_file() {
        return None;
    }
    Some((metadata.len(), metadata.modified().ok()?))
}

pub fn is_sidecar(path: &Path) -> bool {
    let name = path
        .file_name()
        .and_then(|name| name.to_str())
        .unwrap_or_default()
        .to_ascii_lowercase();
    let Some(stem) = name.strip_suffix(".gguf") else {
        return false;
    };
    ["mmproj", "mtp-", "dspark", "imatrix"]
        .iter()
        .any(|prefix| stem.starts_with(prefix))
        || stem.ends_with("-mmproj")
        || stem.strip_prefix("qwen4-35b-a3b-").is_some_and(|part| {
            part.starts_with("ple-")
                || part.starts_with("ngram-")
                || ((part.starts_with("gsq-rco-") || part.starts_with("ud-"))
                    && part.ends_with("-00002-of-00002"))
        })
}

pub(super) fn is_vision_projector(path: &Path) -> bool {
    (|| {
        let file = File::open(path).ok()?;
        let mut reader = MetadataReader {
            limit: file.metadata().ok()?.len().min(8 * 1024 * 1024),
            input: BufReader::new(file),
            offset: 0,
            string_count: 0,
        };
        if &reader.bytes::<4>()? != b"GGUF" || !matches!(reader.u32()?, 2 | 3) || reader.u64()? == 0
        {
            return None;
        }
        let count = reader.u64()?;
        if count > 8192 {
            return None;
        }
        for _ in 0..count {
            let key = reader.string(4096)?;
            let kind = reader.u32()?;
            if key == "general.architecture" && kind == STRING {
                return Some(reader.string(128)? == "clip");
            }
            reader.skip_value(kind)?;
        }
        None
    })()
    .unwrap_or(false)
}

const U16: u32 = 2;
const STRING: u32 = 8;
const ARRAY: u32 = 9;

fn read_template(file: impl Read + Seek, len: u64) -> Option<Template> {
    let mut reader = MetadataReader {
        input: BufReader::new(file),
        offset: 0,
        limit: len.min(128 * 1024 * 1024),
        string_count: 0,
    };
    if &reader.bytes::<4>()? != b"GGUF" || !matches!(reader.u32()?, 2 | 3) {
        return None;
    }
    let tensor_count = reader.u64()?;
    let count = reader.u64()?;
    if count > 8192 {
        return None;
    }
    if tensor_count == 0 {
        return Some((None, None));
    }

    let (mut name, mut template) = (None, None);
    for _ in 0..count {
        let key = reader.string(4096)?;
        let kind = reader.u32()?;
        match key.as_str() {
            "general.name" if kind == STRING && name.is_none() => name = Some(reader.string(4096)?),
            "tokenizer.chat_template" if kind == STRING && template.is_none() => {
                template = Some(reader.string(128 * 1024)?);
            }
            "general.name" | "tokenizer.chat_template" => return None,
            "general.architecture" | "general.type" if kind == STRING => {
                if matches!(reader.string(128)?.as_str(), "clip" | "adapter") {
                    return Some((None, None));
                }
            }
            "split.no" if kind == U16 => {
                if u16::from_le_bytes(reader.bytes()?) != 0 {
                    return Some((None, None));
                }
            }
            _ => reader.skip_value(kind)?,
        }
    }
    Some((name, template))
}

struct MetadataReader<R> {
    input: BufReader<R>,
    offset: u64,
    limit: u64,
    string_count: u64,
}

impl<R: Read + Seek> MetadataReader<R> {
    fn advance(&mut self, size: u64) -> Option<()> {
        self.offset = self.offset.checked_add(size).filter(|n| *n <= self.limit)?;
        Some(())
    }

    fn bytes<const N: usize>(&mut self) -> Option<[u8; N]> {
        self.advance(N as u64)?;
        let mut bytes = [0; N];
        self.input.read_exact(&mut bytes).ok()?;
        Some(bytes)
    }

    fn u32(&mut self) -> Option<u32> {
        Some(u32::from_le_bytes(self.bytes()?))
    }

    fn u64(&mut self) -> Option<u64> {
        Some(u64::from_le_bytes(self.bytes()?))
    }

    fn string(&mut self, max: u64) -> Option<String> {
        let len = self.u64()?;
        if len > max {
            return None;
        }
        self.advance(len)?;
        let mut bytes = vec![0; len as usize];
        self.input.read_exact(&mut bytes).ok()?;
        String::from_utf8(bytes).ok()
    }

    fn skip(&mut self, len: u64) -> Option<()> {
        self.advance(len)?;
        self.input.seek_relative(len as i64).ok()
    }

    fn skip_value(&mut self, kind: u32) -> Option<()> {
        let (kind, count) = if kind == ARRAY {
            (self.u32()?, self.u64()?)
        } else {
            (kind, 1)
        };
        let size = match kind {
            0 | 1 | 7 => 1, // u8, i8, bool
            U16 | 3 => 2,   // u16, i16
            4..=6 => 4,     // u32, i32, f32
            10..=12 => 8,   // u64, i64, f64
            STRING => {
                self.string_count = self
                    .string_count
                    .checked_add(count)
                    .filter(|total| *total <= 4_000_000)?;
                for _ in 0..count {
                    let len = self.u64()?;
                    self.skip(len)?;
                }
                return Some(());
            }
            _ => return None,
        };
        self.skip(count.checked_mul(size)?)
    }
}

#[cfg(test)]
mod tests {
    use std::io::Cursor;

    use super::*;

    fn string(out: &mut Vec<u8>, value: &str) {
        out.extend_from_slice(&(value.len() as u64).to_le_bytes());
        out.extend_from_slice(value.as_bytes());
    }

    fn fixture(split: u16) -> Vec<u8> {
        let mut out = b"GGUF".to_vec();
        out.extend_from_slice(&3_u32.to_le_bytes());
        out.extend_from_slice(&1_u64.to_le_bytes());
        out.extend_from_slice(&4_u64.to_le_bytes());

        string(&mut out, "general.name");
        out.extend_from_slice(&STRING.to_le_bytes());
        string(&mut out, "Qwen3 0.6B");

        string(&mut out, "tokenizer.ggml.tokens");
        out.extend_from_slice(&ARRAY.to_le_bytes());
        out.extend_from_slice(&STRING.to_le_bytes());
        out.extend_from_slice(&2_u64.to_le_bytes());
        string(&mut out, &"x".repeat(2 * 1024 * 1024));
        string(&mut out, "a");

        string(&mut out, "tokenizer.chat_template");
        out.extend_from_slice(&STRING.to_le_bytes());
        string(&mut out, "{% if enable_thinking is false %}{% endif %}");

        string(&mut out, "split.no");
        out.extend_from_slice(&U16.to_le_bytes());
        out.extend_from_slice(&split.to_le_bytes());
        out
    }

    #[test]
    fn reads_template_after_large_tokenizer_without_using_the_file_name() {
        let file = tempfile::NamedTempFile::new().unwrap();
        let data = fixture(0);
        fs::write(file.path(), &data).unwrap();
        let cache = TemplateCache::default();
        let result = cache.read(file.path().to_owned()).unwrap();
        assert_eq!(result.0.as_deref(), Some("Qwen3 0.6B"));
        assert!(result.1.unwrap().contains("enable_thinking"));

        let mut changed = fixture(1);
        changed.push(0);
        fs::write(file.path(), &changed).unwrap();
        assert_eq!(cache.read(file.path().to_owned()), Some((None, None)));
    }

    #[test]
    fn rejects_truncation_and_unknown_types() {
        let mut data = fixture(0);
        data.pop();
        assert_eq!(read_template(Cursor::new(&data), data.len() as u64), None);
        let kind = 24 + 8 + "general.name".len();
        data[kind] = 200;
        assert_eq!(read_template(Cursor::new(&data), data.len() as u64), None);
    }
}
