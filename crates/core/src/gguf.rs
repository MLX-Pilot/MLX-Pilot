//! Bounded GGUF header reader shared by the model catalog and the engine planner.

use std::io::{BufReader, Read, Seek};

pub const U16: u32 = 2;
pub const STRING: u32 = 8;
pub const ARRAY: u32 = 9;

pub struct MetadataReader<R> {
    input: BufReader<R>,
    offset: u64,
    limit: u64,
    string_count: u64,
}

impl<R: Read + Seek> MetadataReader<R> {
    pub fn new(input: R, limit: u64) -> Self {
        Self {
            input: BufReader::new(input),
            offset: 0,
            limit,
            string_count: 0,
        }
    }

    pub fn offset(&self) -> u64 {
        self.offset
    }

    fn advance(&mut self, size: u64) -> Option<()> {
        self.offset = self.offset.checked_add(size).filter(|n| *n <= self.limit)?;
        Some(())
    }

    pub fn bytes<const N: usize>(&mut self) -> Option<[u8; N]> {
        self.advance(N as u64)?;
        let mut bytes = [0; N];
        self.input.read_exact(&mut bytes).ok()?;
        Some(bytes)
    }

    pub fn u32(&mut self) -> Option<u32> {
        Some(u32::from_le_bytes(self.bytes()?))
    }

    pub fn u64(&mut self) -> Option<u64> {
        Some(u64::from_le_bytes(self.bytes()?))
    }

    pub fn string(&mut self, max: u64) -> Option<String> {
        let len = self.u64()?;
        if len > max || len > usize::MAX as u64 {
            return None;
        }
        self.advance(len)?;
        let mut bytes = vec![0; len as usize];
        self.input.read_exact(&mut bytes).ok()?;
        String::from_utf8(bytes).ok()
    }

    fn skip(&mut self, len: u64) -> Option<()> {
        self.advance(len)?;
        self.input.seek_relative(i64::try_from(len).ok()?).ok()
    }

    pub fn skip_value(&mut self, kind: u32) -> Option<()> {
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
