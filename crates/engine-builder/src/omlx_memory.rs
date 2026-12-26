//! Admission for one private oMLX 0.8.7 Qwen4 text worker, PLE mapped from SSD.
//! The runner owns the process watchdog. This policy performs no I/O.
use crate::metal_memory::host;
use anyhow::{ensure, Context, Result};
use serde::{Deserialize, Serialize};

const MIB: u64 = 1 << 20;
const GIB: u64 = 1 << 30;
const EXPERTS: u64 = 256;
const TOP_K: u64 = 8;
const GUARD: u64 = 18 * GIB;
const CHUNKS: [u64; 3] = [256 * MIB, 128 * MIB, 64 * MIB];

#[derive(Clone, Copy, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Machine {
    pub physical_bytes: u64,
    pub working_set_bytes: u64,
}

impl Machine {
    pub fn detect() -> Result<Self> {
        let h = host()?.context("oMLX planning requires Apple Silicon with unified memory")?;
        Ok(Self {
            physical_bytes: h.physical,
            working_set_bytes: h.working_set,
        })
    }
}

#[derive(Clone, Copy, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Sample {
    pub elapsed_ms: u64,
    pub page_size_bytes: u64,
    pub free_pages: u64,
    pub inactive_pages: u64,
    pub compressor_pages: u64,
    pub swapouts: u64,
    pub pressure: u32,
    pub gpu_used_bytes: Option<u64>,
}

#[derive(Clone, Copy, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Request {
    pub bits: u8,
    pub expert_bytes: u64,
    pub other_bytes: u64,
    pub largest_tensor_bytes: u64,
    pub context: u64,
    pub resident_slots: Option<u64>,
    pub chunk_bytes: Option<u64>,
    pub kv_bits: Option<u8>,
    #[serde(default)]
    pub allow_kv8: bool,
}

#[derive(Debug, Serialize, PartialEq)]
#[serde(tag = "action", rename_all = "snake_case")]
pub enum Decision {
    Defer {
        reason: &'static str,
        budget_bytes: u64,
    },
    Load {
        budget_bytes: u64,
        estimated_peak_bytes: u64,
        largest_tensor_bytes: u64,
        resident_slots: u64,
        resident_bytes: u64,
        chunk_bytes: u64,
        manual_chunk: bool,
        kv_bits: u8,
        kv_bytes: u64,
        context: u64,
        reserve_bytes: u64,
        reason: &'static str,
    },
}

// QSA has ten full KV layers. Charge the raw index and three int64 MRoPE
// coordinates in *all* layers. Affine groups of 64 keep a half scale and bias.
// The last KV layer stays BF16, even when the other nine are quantized.
fn kv_bytes(context: u64, bits: u8) -> u64 {
    let elements = 2 * 2 * 256;
    let per_layer = if bits == 16 {
        elements * 2
    } else {
        elements * u64::from(bits) / 8 + (elements / 64) * 4
    };
    context.div_ceil(256) * 256 * (10 * (128 * 2 + 3 * 8) + 9 * per_layer + elements * 2)
}

fn validate(r: Request) -> Result<()> {
    ensure!(matches!(r.bits, 3 | 4), "unsupported Qwen4 weights");
    ensure!(
        (4096..=32768).contains(&r.context)
            && matches!(r.kv_bits, None | Some(4 | 8 | 16))
            && !(r.allow_kv8 && r.kv_bits.is_some()),
        "invalid context or conflicting KV settings"
    );
    ensure!(
        r.expert_bytes > 0
            && r.expert_bytes.is_multiple_of(EXPERTS)
            && r.other_bytes > 0
            && r.largest_tensor_bytes > 0
            && r.largest_tensor_bytes <= r.other_bytes.max(r.expert_bytes)
            && r.expert_bytes.checked_add(r.other_bytes).is_some(),
        "invalid tensor inventory"
    );
    if let Some(n) = r.resident_slots {
        ensure!((TOP_K..=EXPERTS).contains(&n), "invalid expert slots");
    }
    if let Some(n) = r.chunk_bytes {
        ensure!(CHUNKS.contains(&n), "invalid chunk size");
    }
    Ok(())
}

/// Trusted catalogue sizes for the two complete text checkpoints in the
/// 20 December manifest. The private loader always inspects the actual shards.
#[derive(Clone, Copy, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Preview {
    pub bits: u8,
    pub context: u64,
    pub resident_slots: Option<u64>,
    pub chunk_mib: Option<u64>,
    pub kv_bits: Option<u8>,
    #[serde(default)]
    pub allow_kv8: bool,
}

impl Preview {
    pub fn request(self) -> Result<Request> {
        let (expert_bytes, other_bytes, largest_tensor_bytes) = match self.bits {
            3 => (14_092_861_440, 1_271_543_040, 190_709_760),
            4 => (18_119_393_280, 1_621_875_968, 254_279_680),
            _ => anyhow::bail!("unsupported Qwen4 text checkpoint"),
        };
        let request = Request {
            bits: self.bits,
            expert_bytes,
            other_bytes,
            largest_tensor_bytes,
            context: self.context,
            resident_slots: self.resident_slots,
            chunk_bytes: self.chunk_mib.map(|n| n.saturating_mul(MIB)),
            kv_bits: self.kv_bits,
            allow_kv8: self.allow_kv8,
        };
        validate(request)?;
        Ok(request)
    }
}

#[derive(Debug, Serialize)]
pub struct Estimate {
    pub resident_slots: u64,
    pub resident_bytes: u64,
    pub estimated_peak_bytes: u64,
    pub chunk_bytes: u64,
    pub kv_bits: u8,
    pub kv_bytes: u64,
    pub reserve_bytes: u64,
}

impl Request {
    /// Baseline for a deferred preview, before the VM activity surcharge.
    pub fn reference(self) -> Result<Estimate> {
        validate(self)?;
        Ok(self.estimate(
            self.resident_slots.unwrap_or(EXPERTS),
            self.kv_bits.unwrap_or(16),
            self.chunk_bytes.unwrap_or(CHUNKS[0]),
            false,
        ))
    }

    fn estimate(self, slots: u64, bits: u8, chunk: u64, stressed: bool) -> Estimate {
        let resident_bytes = self.other_bytes + (self.expert_bytes / EXPERTS) * slots;
        let reserve_bytes =
            (1408 + if stressed { 512 } else { 0 } + if slots < EXPERTS { 128 } else { 0 }) * MIB;
        let kv_bytes = kv_bytes(self.context, bits);
        let estimated_peak_bytes = resident_bytes
            .saturating_add(reserve_bytes)
            .saturating_add(kv_bytes)
            .saturating_add(chunk.max(self.largest_tensor_bytes));
        Estimate {
            resident_slots: slots,
            resident_bytes,
            chunk_bytes: chunk,
            kv_bits: bits,
            kv_bytes,
            estimated_peak_bytes,
            reserve_bytes,
        }
    }
}

/// Use the lower envelope, not the most favorable reading. Do not add process
/// RSS to global AGX usage or subtract already compressed memory a second time.
pub fn plan(machine: Machine, samples: &[Sample], r: Request) -> Result<Decision> {
    validate(r)?;
    let physical = machine.physical_bytes;
    let metal = machine.working_set_bytes;
    ensure!(
        physical > 0 && metal > 0 && metal <= physical,
        "invalid Metal limits"
    );
    ensure!(
        (2..=8).contains(&samples.len()),
        "need recent memory samples"
    );
    let first = samples[0];
    let page = first.page_size_bytes;
    ensure!(matches!(page, 4096 | 16384), "unknown VM page size");
    let pages = physical / page;
    let mut available = physical;
    let mut gpu = 0;
    let mut growth = 0;
    let mut previous = first;
    for (i, s) in samples.iter().enumerate() {
        ensure!(
            s.page_size_bytes == page
                && s.compressor_pages <= pages
                && s.inactive_pages <= pages
                && s.free_pages <= pages - s.inactive_pages
                && s.elapsed_ms <= 6000
                && (i == 0 || s.elapsed_ms > previous.elapsed_ms)
                && s.swapouts >= previous.swapouts
                && s.gpu_used_bytes.is_none_or(|v| v <= physical),
            "invalid or stale memory sample"
        );
        if s.pressure != 1 {
            return Ok(Decision::Defer {
                reason: if s.pressure >= 4 {
                    "critical_pressure"
                } else {
                    "pressure_not_normal"
                },
                budget_bytes: 0,
            });
        }
        available = available.min((s.free_pages + s.inactive_pages) * page);
        // Without AGX telemetry retain extra Metal headroom instead of assuming zero.
        gpu = gpu.max(s.gpu_used_bytes.unwrap_or(GIB));
        growth = growth.max(s.compressor_pages.saturating_sub(first.compressor_pages) * page);
        previous = *s;
    }
    ensure!(
        previous.elapsed_ms - first.elapsed_ms >= 200,
        "sampling interval too short"
    );
    let swapped = (previous.swapouts - first.swapouts).saturating_mul(page);
    if swapped >= 64 * MIB || growth >= 256 * MIB {
        return Ok(Decision::Defer {
            reason: "vm_churn",
            budget_bytes: 0,
        });
    }
    // Alternative ceilings on the same RAM. Keep the oMLX custom guard enabled.
    let budget = (GUARD * 97 / 100)
        .min(physical - physical / 4)
        .min(metal.saturating_sub(gpu))
        .min(available.saturating_sub(GIB));
    let stressed = swapped >= 8 * MIB || growth >= 64 * MIB;
    // Working estimates for allocator, prefill, mapped PLE rows, linear state
    // and temporary copies. Recheck pressure at materialization, not per token.
    let tiers = if r.bits == 4 {
        &[256, 192, 160][..]
    } else {
        &[256, 232, 204, 192, 160][..]
    };
    let slots = r
        .resident_slots
        .as_ref()
        .map_or(tiers, std::slice::from_ref);
    let start = if swapped >= 32 * MIB || growth >= 128 * MIB {
        2
    } else {
        usize::from(stressed)
    };
    let chunks = r
        .chunk_bytes
        .as_ref()
        .map_or(&CHUNKS[start..], std::slice::from_ref);
    let kv_modes = if r.allow_kv8 && r.context > 4096 {
        &[16, 8][..]
    } else {
        &[16][..]
    };
    let modes = r.kv_bits.as_ref().map_or(kv_modes, std::slice::from_ref);
    // Preserve the fastest viable residency. Shrink staging before considering
    // opt-in KV compression or introducing additional SSD misses.
    for &n in slots {
        for &bits in modes {
            for &chunk in chunks {
                let e = r.estimate(n, bits, chunk, stressed);
                if e.estimated_peak_bytes <= budget {
                    return Ok(Decision::Load {
                        budget_bytes: budget,
                        estimated_peak_bytes: e.estimated_peak_bytes,
                        largest_tensor_bytes: r.largest_tensor_bytes,
                        resident_slots: n,
                        resident_bytes: e.resident_bytes,
                        chunk_bytes: chunk,
                        manual_chunk: r.chunk_bytes.is_some(),
                        kv_bits: bits,
                        kv_bytes: e.kv_bytes,
                        context: r.context,
                        reserve_bytes: e.reserve_bytes,
                        reason: if stressed {
                            "vm_activity"
                        } else if n < EXPERTS {
                            "expert_offload"
                        } else {
                            "resident"
                        },
                    });
                }
            }
        }
    }
    Ok(Decision::Defer {
        reason: "insufficient_headroom",
        budget_bytes: budget,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    const M4: Machine = Machine {
        physical_bytes: 24 * GIB,
        working_set_bytes: 19_069_665_280,
    };
    const HC3: Request = Request {
        bits: 3,
        expert_bytes: 14_092_861_440,
        other_bytes: 1_271_543_040,
        largest_tensor_bytes: 190_709_760,
        context: 4096,
        resident_slots: None,
        chunk_bytes: None,
        kv_bits: None,
        allow_kv8: false,
    };
    const Q4: Request = Request {
        bits: 4,
        expert_bytes: 18_119_393_280,
        other_bytes: 1_621_875_968,
        largest_tensor_bytes: 254_279_680,
        ..HC3
    };

    fn samples(free: u64) -> [Sample; 2] {
        let base = Sample {
            free_pages: free / 16384,
            inactive_pages: 0,
            page_size_bytes: 16384,
            elapsed_ms: 0,
            compressor_pages: 65536,
            swapouts: 5_000_000,
            pressure: 1,
            gpu_used_bytes: Some(384 * MIB),
        };
        [
            base,
            Sample {
                elapsed_ms: 250,
                ..base
            },
        ]
    }

    #[test]
    fn healthy_m4_keeps_fast_hc3_and_measured_four_bit_tier() {
        for (r, slots, bytes) in [(HC3, 256, 15_364_404_480), (Q4, 192, 15_211_420_928)] {
            let Decision::Load {
                resident_slots,
                resident_bytes,
                chunk_bytes,
                kv_bits,
                ..
            } = plan(M4, &samples(18 * GIB), r).unwrap()
            else {
                panic!()
            };
            assert_eq!(
                (resident_slots, resident_bytes, chunk_bytes, kv_bits),
                (slots, bytes, 256 * MIB, 16)
            );
        }
    }

    #[test]
    fn qsa_counts_raw_indices_positions_affine_metadata_and_last_layer() {
        assert_eq!(kv_bytes(4096, 16), 23_280 * 4096);
        assert_eq!(kv_bytes(4096, 8), 14_640 * 4096);
        assert_eq!(kv_bytes(4096, 4), 10_032 * 4096);
        assert_eq!(kv_bytes(4097, 16), 23_280 * 4352);
        let long = Request {
            context: 32768,
            resident_slots: Some(256),
            ..HC3
        };
        let s = samples(17 * GIB + 400 * MIB);
        assert!(matches!(
            plan(M4, &s, long).unwrap(),
            Decision::Defer { .. }
        ));
        assert!(matches!(
            plan(
                M4,
                &s,
                Request {
                    allow_kv8: true,
                    ..long
                }
            )
            .unwrap(),
            Decision::Load {
                kv_bits: 8,
                context: 32768,
                resident_slots: 256,
                ..
            }
        ));
        assert!(matches!(
            plan(
                M4,
                &samples(17 * GIB),
                Request {
                    allow_kv8: true,
                    ..HC3
                }
            )
            .unwrap(),
            Decision::Load { kv_bits: 16, .. }
        ));
    }

    #[test]
    fn manual_requests_are_exact_or_deferred() {
        let manual = Request {
            resident_slots: Some(204),
            chunk_bytes: Some(64 * MIB),
            kv_bits: Some(4),
            ..Q4
        };
        let Decision::Load {
            resident_slots: 204,
            chunk_bytes,
            manual_chunk: true,
            kv_bits: 4,
            estimated_peak_bytes,
            resident_bytes,
            reserve_bytes,
            kv_bytes,
            ..
        } = plan(M4, &samples(20 * GIB), manual).unwrap()
        else {
            panic!()
        };
        assert_eq!(chunk_bytes, 64 * MIB);
        assert_eq!(
            estimated_peak_bytes,
            resident_bytes + reserve_bytes + kv_bytes + Q4.largest_tensor_bytes
        );
        assert!(matches!(
            plan(M4, &samples(16 * GIB), manual).unwrap(),
            Decision::Defer { .. }
        ));
        assert!(matches!(
            plan(M4, &samples(16 * GIB), Q4).unwrap(),
            Decision::Load {
                resident_slots: 160,
                ..
            }
        ));
    }

    #[test]
    fn refuse_pressure_churn_or_insufficient_room_without_signalling() {
        for level in [0, 2, 4, 8] {
            let mut s = samples(18 * GIB);
            s[0].pressure = level;
            assert!(matches!(plan(M4, &s, HC3).unwrap(), Decision::Defer { .. }));
        }
        let mut s = samples(18 * GIB);
        s[1].swapouts += 4096;
        assert!(matches!(
            plan(M4, &s, HC3).unwrap(),
            Decision::Defer {
                reason: "vm_churn",
                ..
            }
        ));
        s[1].swapouts = s[0].swapouts;
        s[1].compressor_pages += 16384;
        assert!(matches!(
            plan(M4, &s, HC3).unwrap(),
            Decision::Defer {
                reason: "vm_churn",
                ..
            }
        ));
        let mut s = samples(18 * GIB);
        s[1].gpu_used_bytes = Some(10 * GIB);
        assert!(matches!(plan(M4, &s, HC3).unwrap(), Decision::Defer { .. }));
        assert!(matches!(
            plan(M4, &samples(GIB), HC3).unwrap(),
            Decision::Defer { .. }
        ));
    }

    #[test]
    fn vm_growth_scales_automatic_staging_but_respects_fixed_batches() {
        for (growth, size) in [(0, 256), (64, 128), (128, 64)] {
            let mut s = samples(19 * GIB);
            s[1].compressor_pages += growth * MIB / 16384;
            for chunk in [None, Some(256 * MIB)] {
                let request = Request {
                    chunk_bytes: chunk,
                    ..HC3
                };
                let Decision::Load { chunk_bytes, .. } = plan(M4, &s, request).unwrap() else {
                    panic!()
                };
                assert_eq!(chunk_bytes, chunk.unwrap_or(size * MIB));
            }
        }
    }

    #[test]
    fn degraded_headroom_never_increases_residency_or_overcommits() {
        for r in [HC3, Q4] {
            let mut last = 256;
            for mib in (0..=24576).rev().step_by(32) {
                let mut s = samples(mib * MIB);
                // The second observation is healthier. Keep the lower bound.
                s[1].free_pages = 24 * GIB / 16384;
                match plan(M4, &s, r).unwrap() {
                    Decision::Load {
                        resident_slots,
                        estimated_peak_bytes,
                        budget_bytes,
                        ..
                    } => {
                        assert!((160..=last).contains(&resident_slots));
                        assert!(
                            estimated_peak_bytes <= budget_bytes
                                && budget_bytes <= GUARD * 97 / 100
                        );
                        last = resident_slots;
                    }
                    Decision::Defer { .. } => last = 0,
                }
            }
        }
    }

    #[test]
    fn reject_invalid_or_ambiguous_inputs() {
        let s = samples(18 * GIB);
        for r in [
            Request { bits: 2, ..HC3 },
            Request {
                resident_slots: Some(7),
                ..HC3
            },
            Request {
                chunk_bytes: Some(0),
                ..HC3
            },
            Request {
                context: u64::MAX,
                ..HC3
            },
            Request {
                kv_bits: Some(4),
                allow_kv8: true,
                ..HC3
            },
            Request {
                other_bytes: u64::MAX,
                ..HC3
            },
        ] {
            assert!(plan(M4, &s, r).is_err());
        }
        assert!(plan(M4, &s[..1], HC3).is_err());
        for bad in [
            Sample {
                elapsed_ms: 0,
                ..s[1]
            },
            Sample {
                page_size_bytes: 0,
                ..s[1]
            },
            Sample {
                swapouts: 0,
                ..s[1]
            },
            Sample {
                inactive_pages: u64::MAX,
                ..s[1]
            },
        ] {
            assert!(plan(M4, &[s[0], bad], HC3).is_err());
        }
    }
}
