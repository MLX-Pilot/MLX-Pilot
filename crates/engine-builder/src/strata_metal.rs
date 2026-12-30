//! Startup cache for Control 0.1.82's Qwen4 Metal GGUF profiles.
//! The shared host cache is discarded before the Metal window sizes its own arena.
//! Never pass zero: with a ranked profile engine 0.1.81 interprets it as auto.
use crate::metal_memory::{host, Host};
use anyhow::{ensure, Context, Result};
use serde::Serialize;
use serde_json::Value;
use std::{fs, io::Read, path::Path};

const MIB: u64 = 1 << 20;
const GIB: u64 = 1 << 30;
const GB: u64 = 1_000_000_000;
// q4_lite.hpp: the optional MTP layer is outside the 40-layer trunk.
const LAYERS: u64 = 40;
const EXPERTS: u64 = 256;
const TOP_K: u64 = 8;
// Strata Metal 0.1.81, stream.cpp and window.cpp. The prompt GEMM path
// allocates at least 576 slots in *each* size class, even after shrinking.
const ARENA_PAGE: u64 = 16384;
const CLASS_SLOTS: u64 = 576;
const PLE_ROWS: u64 = 160_003_584;

#[derive(Debug, Serialize)]
pub struct WindowDeferral {
    action: &'static str,
    reason: &'static str,
    available_bytes: u64,
    working_set_bytes: u64,
    minimum_bytes: u64,
    limit_bytes: u64,
    arena_floor_bytes: u64,
}

impl std::fmt::Display for WindowDeferral {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Strata Metal load deferred: estimated minimum window {} bytes exceeds {} bytes including the arena floor", self.minimum_bytes, self.limit_bytes)
    }
}

impl std::error::Error for WindowDeferral {}

#[derive(Debug, Clone, Serialize)]
pub struct Plan {
    pub requested_slots: u64,
    pub largest_blob_bytes: u64,
    pub budget_bytes: u64,
    expert_bytes: u64,
    dense_bytes: u64,
    ple_reserve_bytes: u64,
    physical_bytes: u64,
    pub estimated_arena_bytes: Option<u64>,
    pub arena_floor_bytes: Option<u64>,
    pub arena_floor_slots: Option<u64>,
    pub arena_size_classes: Option<u64>,
    pub estimated_kv_bytes: u64,
    pub context_tokens: u64,
    arena_keep_free_gb: Option<u64>,
    window_limit_bytes: Option<u64>,
    available_bytes: u64,
    working_set_bytes: u64,
    footprint_cap_bytes: u64,
    estimated_expert_room_bytes: u64,
}

#[derive(Clone, Copy)]
struct Pack {
    experts: u64,
    largest: u64,
    dense: u64,
    classes: u64,
    floor: u64,
}

fn read_pack(index: &str, trunk: u64) -> Option<Pack> {
    // iq_pack.py, single-trunk layout. Do not trust arithmetic or partial indexes.
    let mut lines = index.lines().map(str::trim).filter(|s| !s.is_empty());
    let header = lines.next()?.strip_prefix("# strata native experts v3:")?;
    let declared = header
        .split_once("(n_expert 256, total ")?
        .1
        .split_once(';')?
        .0
        .parse::<u64>()
        .ok()?;
    let mut pages = Vec::with_capacity(LAYERS as usize);
    let mut largest = 0;
    let mut experts = 0;
    for layer in 0..LAYERS {
        let mut fields = lines.next()?.split_whitespace();
        let mut number = || fields.next()?.parse::<u64>().ok();
        if number()? != layer {
            return None;
        }
        number()?; // gate and up type
        number()?; // down type
        if number()? != experts {
            return None;
        }
        let blob = number()?;
        if blob == 0
            || number()? >= trunk
            || number()? >= trunk
            || number()? >= trunk
            || fields.next().is_some()
        {
            return None;
        }
        experts = experts.checked_add(blob.checked_mul(EXPERTS)?)?;
        largest = largest.max(blob.checked_next_multiple_of(256)?);
        pages.push(blob.div_ceil(ARENA_PAGE));
    }
    // ExpertStream::open keeps descending class maxima. A layer fits the
    // current class if at most 15% of the slot would be wasted.
    pages.sort_unstable();
    let (mut classes, mut top, mut floor) = (0, 0, 0u64);
    for n in pages.into_iter().rev() {
        if top == 0 || n * 100 < top * 85 {
            top = n;
            classes += 1;
            floor = floor.checked_add(n.checked_mul(ARENA_PAGE * CLASS_SLOTS)?)?;
        }
    }
    (lines.next().is_none() && experts == declared && experts < trunk).then(|| Pack {
        experts,
        largest,
        dense: trunk - experts,
        classes,
        floor,
    })
}

#[derive(Clone, Copy)]
struct Window {
    ple: u64,
    pinned_ple: u64,
    prefill: u64,
    context: u64,
    mtp: bool,
    vision: bool,
}

fn plan(host: Host, pack: Pack, window: Window) -> Result<Plan> {
    let Host {
        physical,
        available,
        working_set,
    } = host;
    // arena_budget.h uses decimal GB. Treat available as a second ceiling on the
    // same RAM, with the memory guard's 2560 MiB floor for a busy desktop.
    let leave = (7 * GB).max(physical / 100 * if physical >= 64 * GB { 40 } else { 15 });
    let cap = working_set
        .min(physical.saturating_sub(leave))
        .min(available.saturating_sub(2560 * MIB));
    // Conservative estimates, not measurements. Charge the dense trunk, Control's
    // 512 MiB reserve, late allocations, and the optional draft and vision buffers.
    let start = pack
        .dense
        .saturating_add((512 + 256) * MIB)
        .saturating_add(u64::from(window.mtp) * 512 * MIB)
        .saturating_add(u64::from(window.vision) * GIB);
    // 10 attention layers, K + V, two heads of width 256, int8. Allow 2 GiB
    // for host/staging and ~1 MiB per prefill token (1.05 GB at 1024 on M4).
    let kv = window.context.saturating_mul(10 * 2 * 2 * 256);
    let base = start
        .saturating_add(2 * GIB)
        .saturating_add(kv)
        .saturating_add(window.prefill.saturating_mul(MIB));
    let room = cap
        .saturating_sub(base)
        .saturating_sub(window.ple)
        .min(working_set.saturating_sub(base).saturating_sub(GB));
    // stream.cpp compares the trunk plus 12 GiB against the resident cap.
    // With streaming, only count the projected arena, never the entire pack.
    let resident_leave = if physical >= 64 * GB {
        physical / 10 * 3
    } else {
        leave
    };
    let resident_cap = working_set.min(physical.saturating_sub(resident_leave));
    let streaming = pack
        .dense
        .saturating_add(pack.experts)
        .saturating_add(12 * GIB)
        > resident_cap;
    let arena = streaming.then(|| room.min(pack.experts).max(GB).max(pack.floor));
    // Below 64 GB the engine ignores current availability when sizing the
    // streaming arena. The 24 GiB M4 saw pressure during allocation at
    // both 4K and 8K. Keep arena_grow's 2 GB floor before the first fill
    // on small hosts. PLE is already charged to the window.
    let window_available = if physical <= 24 * GIB {
        available.saturating_sub(2 * GB)
    } else {
        available
    };
    let arena_keep_free_gb = (streaming
        && physical < 64 * GB
        && window_available < working_set.min(physical.saturating_sub(leave)))
    .then(|| physical.saturating_sub(window_available).div_ceil(GB));
    let window_limit_bytes = streaming.then(|| {
        let kept = arena_keep_free_gb.map_or(leave, |gb| gb.saturating_mul(GB));
        window_available
            .min(working_set)
            .min(physical.saturating_sub(kept))
    });
    if let Some(limit) = window_limit_bytes {
        // Separate phases. The startup cache is released. Even an empty arena
        // needs its class floors and the prompt buffers may be separate. Use
        // the 1024-token M4 chunk for this minimum estimate, not the full
        // requested prefill. Mapped PLE is not all wired at once.
        let minimum = start
            .saturating_add(pack.floor)
            .saturating_add(kv)
            .saturating_add(window.prefill.min(1024) * MIB)
            .saturating_add(window.pinned_ple.max(GB / 2));
        if minimum > limit {
            return Err(WindowDeferral {
                action: "defer",
                reason: "arena_floor",
                available_bytes: available,
                working_set_bytes: working_set,
                minimum_bytes: minimum,
                limit_bytes: limit,
                arena_floor_bytes: pack.floor,
            }
            .into());
        }
    }
    let pool = room.min(arena.unwrap_or(room));
    // Half the routed fraction of this pool, up to one token's logical traffic.
    // Under pressure, allow one top-k layer only if it fits at startup.
    let target = (pool / 2).min(pack.experts) / (EXPERTS / TOP_K);
    let minimum = TOP_K * pack.largest;
    ensure!(
        cap.saturating_sub(start).saturating_sub(window.pinned_ple) >= minimum,
        "Insufficient unified memory for Strata Metal startup"
    );
    let requested_slots = (target.max(minimum) / pack.largest).min(1500);
    Ok(Plan {
        requested_slots,
        largest_blob_bytes: pack.largest,
        budget_bytes: requested_slots * pack.largest,
        expert_bytes: pack.experts,
        dense_bytes: pack.dense,
        ple_reserve_bytes: window.ple,
        physical_bytes: physical,
        estimated_arena_bytes: arena,
        arena_floor_bytes: streaming.then_some(pack.floor),
        arena_floor_slots: streaming.then_some(pack.classes * CLASS_SLOTS),
        arena_size_classes: streaming.then_some(pack.classes),
        estimated_kv_bytes: kv,
        context_tokens: window.context,
        arena_keep_free_gb,
        window_limit_bytes,
        available_bytes: available,
        working_set_bytes: working_set,
        footprint_cap_bytes: cap,
        estimated_expert_room_bytes: room,
    })
}

// Reject ambiguous, edited and user-budgeted profiles before any probing or file I/O.
fn automatic(cfg: &Value) -> Option<usize> {
    if cfg["backend"] != "metal"
        || cfg["arch"] != "qwen4exp_q4_lite"
        || cfg["memory_guard"] == false
        || cfg["drafting"] == "dflash2"
        || (!cfg["env"].is_null() && !cfg["env"].is_object())
        || (!cfg["user_args"].is_null() && !cfg["user_args"].as_array().is_some_and(Vec::is_empty))
        || (!cfg["args_written"].is_null() && cfg["args_written"] != cfg["args"])
        || cfg["env"].as_object().is_some_and(|env| {
            env.keys().any(|k| {
                k.starts_with("STRATA_METAL_")
                    || k.starts_with("STRATA_PLE_")
                    || k.starts_with("STRATA_EXPERT_")
                    || k.starts_with("STRATA_RAM_")
                    || k.starts_with("STRATA_RESIDENT_")
                    || k.starts_with("STRATA_ARENA_")
                    || k == "STRATA_NO_QWEN4_MEMORY_GUARD"
            })
        })
    {
        return None;
    }
    let args = cfg["args"].as_array()?;
    if !args.iter().any(|v| v == "--expert-profile") {
        return None;
    }
    let mut pos = None;
    let mut reserve = false;
    for (i, arg) in args.iter().enumerate() {
        let flag = arg.as_str()?;
        match flag {
            "--expert-cache" if pos.is_none() && args.get(i + 1)? == "auto" => pos = Some(i + 1),
            "--vram-reserve-mib" if !reserve && args.get(i + 1)? == "512" => reserve = true,
            "--kv" if args.get(i + 1)? == "int8" => {}
            _ if flag.starts_with("--kv")
                || flag.starts_with("--dflash")
                || flag == "dflash2"
                || flag.starts_with("--expert-cache")
                || flag.starts_with("--vram-")
                || flag.starts_with("--ram-")
                || flag.starts_with("--resident-")
                || flag.starts_with("--ple-row-cache")
                || flag.starts_with("--ple-io=")
                || flag.starts_with("--memory-")
                || matches!(
                    flag,
                    "--no-ple" | "--mmap-experts" | "--ssd-experts" | "--shared-expert-arena"
                ) =>
            {
                return None
            }
            _ => {}
        }
    }
    pos
}

fn prepare(cfg: &Value, host: Host) -> Result<Plan> {
    let args = cfg["args"].as_array().context("Missing Metal arguments")?;
    let arg = |name: &str| -> Result<Option<&str>> {
        let mut matches = args.iter().enumerate().filter(|(_, v)| *v == name);
        let Some((i, _)) = matches.next() else {
            return Ok(None);
        };
        ensure!(matches.next().is_none(), "Repeated Metal argument {name}");
        let value = args
            .get(i + 1)
            .and_then(Value::as_str)
            .filter(|s| !s.is_empty() && !s.starts_with("--"));
        Ok(Some(
            value.with_context(|| format!("Missing value for {name}"))?,
        ))
    };
    let file_len = |path: &str| -> Result<u64> {
        let meta = fs::metadata(path)?;
        ensure!(
            meta.is_file() && meta.len() > 0,
            "Invalid Metal weight file"
        );
        Ok(meta.len())
    };
    let index = Path::new(arg("--pack")?.context("Missing Metal pack")?).join("native_experts.txt");
    let meta = index.symlink_metadata()?;
    ensure!(
        meta.is_file() && meta.len() <= 65536,
        "Invalid Metal expert index"
    );
    let mut data = String::new();
    fs::File::open(index)?
        .take(65537)
        .read_to_string(&mut data)?;
    ensure!(data.len() <= 65536, "Oversized Metal expert index");
    let trunk = file_len(arg("--native")?.context("Missing Metal trunk")?)?;
    let pack = read_pack(&data, trunk).context("Invalid Qwen4 Metal expert layout")?;
    let table = file_len(arg("--ple-gguf")?.context("Missing Metal PLE")?)?;
    // Both mapped modes have the Metal 192-byte/row projection. Only
    // --ple-io ram locks the entire file before opening the startup cache.
    let (ple, pinned_ple) = match arg("--ple-io")?.unwrap_or("direct") {
        "direct" => (GB / 2, 0),
        "mmap" => (table.max(PLE_ROWS * 192), 0),
        "ram" => (table.max(PLE_ROWS * 192), table),
        _ => anyhow::bail!("Unknown Metal PLE mode"),
    };
    let prefill = match arg("--prefill")?.unwrap_or("auto") {
        "auto" => 4096,
        v => v.parse::<u32>()?,
    };
    plan(
        host,
        pack,
        Window {
            ple,
            pinned_ple,
            prefill: prefill.into(),
            context: arg("--max-context")?
                .unwrap_or("4096")
                .parse::<u32>()?
                .into(),
            mtp: cfg["mtp"] != false
                && cfg["qwen4_mtp_mode"] != "off"
                && (cfg["qwen4_mtp"].is_string() || cfg["mtp"] == true || arg("--mtp")?.is_some()),
            vision: cfg["vision"].is_object() || args.iter().any(|v| v == "--vision"),
        },
    )
}

fn apply(cfg: &mut Value, probe: impl FnOnce() -> Result<Option<Host>>) -> Result<Option<Plan>> {
    let Some(i) = automatic(cfg) else {
        return Ok(None);
    };
    let Some(memory) = probe()? else {
        return Ok(None);
    };
    let plan = prepare(cfg, memory).context("Cannot size the Strata Metal expert cache")?;
    if let Some(gb) = plan.arena_keep_free_gb {
        cfg["env"]["STRATA_METAL_KEEP_FREE_GB"] = Value::String(gb.to_string());
    }
    let value = Value::String(plan.requested_slots.to_string());
    cfg["args"][i] = value.clone();
    if cfg["args_written"].is_array() {
        // Control's user_args.capture treats unstamped changes as user overrides.
        cfg["args_written"][i] = value;
    }
    Ok(Some(plan))
}

/// Apply only to a disposable launch profile. No persistent settings or engine files are changed.
pub fn guard(cfg: &mut Value) -> Result<Option<Plan>> {
    apply(cfg, host)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    const TRUNK: u64 = 16_127_950_144;
    const M4: Host = Host {
        physical: 24 * GIB,
        available: 173 * GIB / 10,
        working_set: 19_100_000_000,
    };
    const GSQ: Pack = Pack {
        experts: 12_635_340_800,
        largest: 1_785_856,
        dense: TRUNK - 12_635_340_800,
        classes: 4,
        floor: 3_010_461_696,
    };
    const DIRECT: Window = Window {
        ple: GB / 2,
        pinned_ple: 0,
        prefill: 1024,
        context: 4096,
        mtp: false,
        vision: false,
    };

    // Recreate the published Q3_K mix, not the exact order of the ranked pairs.
    fn index() -> String {
        let mut text = format!(
            "# strata native experts v3: layout (n_expert 256, total {}; absolute offsets)\n",
            GSQ.experts
        );
        let mut layer = 0;
        let mut offset = 0;
        for (n, gate, down) in [
            (17, 110, 110),
            (13, 84, 110),
            (4, 84, 84),
            (2, 110, 84),
            (1, 72, 110),
            (1, 72, 84),
            (1, 110, 72),
            (1, 176, 84),
        ] {
            let blob = (2 * gate + down) * 4096u64;
            for _ in 0..n {
                text.push_str(&format!("{layer} 11 11 {offset} {blob} 32 64 96\n"));
                offset += blob * EXPERTS;
                layer += 1;
            }
        }
        text
    }

    #[test]
    fn m4_replay_uses_peak_blob_not_mean_and_distinguishes_quantizations() {
        let pack = read_pack(&index(), TRUNK).unwrap();
        let p = plan(M4, pack, DIRECT).unwrap();
        assert_eq!(p.expert_bytes, GSQ.experts);
        assert_eq!(p.largest_blob_bytes, GSQ.largest);
        assert_eq!(p.requested_slots, 68);
        assert_eq!(p.budget_bytes, 121_438_208);
        assert!(p.estimated_arena_bytes.unwrap() > 7 * GB);
        assert!(p.budget_bytes < p.expert_bytes / 100);
        let xxs = Pack {
            experts: 10_548_674_560,
            largest: 1_351_680,
            dense: 13_973_740_864 - 10_548_674_560,
            classes: 1,
            floor: 83 * ARENA_PAGE * CLASS_SLOTS,
        };
        assert_eq!(plan(M4, xxs, DIRECT).unwrap().requested_slots, 91);
        let smaller = Host {
            physical: 16 * GIB,
            available: 11 * GB,
            working_set: 12 * GIB,
        };
        assert_eq!(
            plan(smaller, xxs, DIRECT).unwrap().arena_keep_free_gb,
            Some(9)
        );
        assert!(plan(smaller, pack, DIRECT)
            .unwrap_err()
            .is::<WindowDeferral>());
    }

    #[test]
    fn m4_arena_floor_is_a_separate_phase_and_can_defer_an_affordable_cache() {
        let pack = read_pack(&index(), TRUNK).unwrap();
        let small = Host {
            available: M4.physical - 14 * GB,
            ..M4
        };
        let p = plan(small, pack, DIRECT).unwrap();
        assert_eq!(p.requested_slots, 8);
        assert_eq!(p.arena_size_classes, Some(4));
        assert_eq!(p.arena_floor_bytes, Some(3_010_461_696));
        assert_eq!(p.arena_floor_slots, Some(2304));
        assert_eq!(p.estimated_arena_bytes, p.arena_floor_bytes);
        assert_eq!(p.estimated_kv_bytes, 41_943_040);
        // The KEEP16 boundary above admits the minimum. One byte less
        // forces KEEP17, even though the eight startup slots still fit.
        let busy = Host {
            available: small.available - 1,
            ..M4
        };
        let err = plan(
            busy,
            pack,
            Window {
                prefill: 4096,
                ..DIRECT
            },
        )
        .unwrap_err();
        assert!(err.to_string().contains("arena floor"));
        let refusal = err.downcast_ref::<WindowDeferral>().unwrap();
        assert_eq!(
            serde_json::to_value(refusal).unwrap(),
            json!({
                "action":"defer", "reason":"arena_floor",
                "available_bytes":busy.available, "working_set_bytes":busy.working_set,
                "minimum_bytes":8_924_062_272_u64, "limit_bytes":8_769_803_776_u64,
                "arena_floor_bytes":3_010_461_696_u64
            })
        );
    }

    #[test]
    fn m4_reserve_changes_only_with_the_admitted_memory_sample() {
        for (available, keep) in [(1_459 * GIB / 100, 13), (1_705 * GIB / 100, 10)] {
            let p = plan(Host { available, ..M4 }, GSQ, DIRECT).unwrap();
            assert_eq!(p.arena_keep_free_gb, Some(keep));
            assert_eq!(p.arena_floor_bytes, Some(GSQ.floor));
        }
        for (available, limit) in [
            (585 * GIB / 100, 3_769_803_776),
            (9_132_982_272, 6_769_803_776),
            (11_601_870_848, 8_769_803_776),
        ] {
            let err = plan(Host { available, ..M4 }, GSQ, DIRECT).unwrap_err();
            let deferred = err.downcast_ref::<WindowDeferral>().unwrap();
            assert_eq!(deferred.available_bytes, available);
            assert_eq!(deferred.limit_bytes, limit);
        }
    }

    #[test]
    fn m4_4k_keeps_the_initial_cache_and_reserves_room_for_the_arena() {
        // 30 Dec, A: pressure rose to 2 with KEEP12 after planning a 6.8 GB arena.
        let host = Host {
            available: 14_538_866_688,
            working_set: 19_069_665_280,
            ..M4
        };
        let p = plan(
            host,
            GSQ,
            Window {
                prefill: 4096,
                ..DIRECT
            },
        )
        .unwrap();
        assert_eq!(p.requested_slots, 8);
        assert_eq!(p.arena_keep_free_gb, Some(14));
        assert_eq!(p.window_limit_bytes, Some(11_769_803_776));
        assert_eq!(p.available_bytes, host.available);
        assert_eq!(p.footprint_cap_bytes, host.available - 2560 * MIB);
    }

    #[test]
    fn m4_8k_reserves_transient_room_before_wiring_the_arena() {
        let host = Host {
            available: 18_060_000_000,
            working_set: 19_069_665_280,
            ..M4
        };
        let long = Window {
            context: 8192,
            prefill: 4096,
            ..DIRECT
        };
        let p = plan(host, GSQ, long).unwrap();
        assert_eq!(p.requested_slots, 35);
        assert_eq!(p.arena_keep_free_gb, Some(10));
        assert_eq!(p.window_limit_bytes, Some(15_769_803_776));
        assert_eq!(p.available_bytes, host.available);
        let probe = plan(
            Host {
                available: 16_030_924_800,
                ..host
            },
            GSQ,
            long,
        )
        .unwrap();
        assert_eq!(probe.arena_keep_free_gb, Some(12));
        assert_eq!(probe.window_limit_bytes, Some(13_769_803_776));
        assert_eq!(
            plan(host, GSQ, DIRECT).unwrap().arena_keep_free_gb,
            Some(10)
        );
        let larger = Host {
            physical: 32 * GIB,
            ..host
        };
        assert_eq!(
            plan(larger, GSQ, DIRECT).unwrap().arena_keep_free_gb,
            Some(17)
        );
        assert_eq!(
            plan(larger, GSQ, long).unwrap().arena_keep_free_gb,
            Some(17)
        );
        for (available, keep) in [
            (host.physical - 8 * GB, 10),
            (host.physical - 8 * GB - 1, 11),
        ] {
            for window in [DIRECT, long] {
                let p = plan(Host { available, ..host }, GSQ, window).unwrap();
                assert_eq!(p.arena_keep_free_gb, Some(keep));
            }
        }
        let busy = Host {
            available: 11 * GB,
            ..host
        };
        let error = plan(busy, GSQ, long).unwrap_err();
        let deferred = error.downcast_ref::<WindowDeferral>().unwrap();
        assert_eq!(deferred.available_bytes, busy.available);
        assert_eq!(deferred.minimum_bytes, 8_966_005_312);
        assert_eq!(deferred.limit_bytes, 8_769_803_776);
    }

    #[test]
    fn guard_tracks_available_ram_working_set_and_window_costs() {
        let slots = |h, w| plan(h, GSQ, w).unwrap().requested_slots;
        let n = slots(M4, DIRECT);
        for h in [
            Host {
                available: 15 * GIB,
                ..M4
            },
            Host {
                working_set: 13 * GIB,
                ..M4
            },
            Host {
                physical: 18 * GIB,
                ..M4
            },
        ] {
            assert!(slots(h, DIRECT) < n);
        }
        for w in [
            Window {
                context: 131072,
                ..DIRECT
            },
            Window {
                prefill: 4096,
                ..DIRECT
            },
            Window {
                mtp: true,
                ..DIRECT
            },
            Window {
                vision: true,
                ..DIRECT
            },
        ] {
            assert!(slots(M4, w) < n);
        }
        let big = Host {
            physical: 128 * GIB,
            working_set: 96 * GIB,
            available: 108 * GIB,
        };
        let p = plan(big, GSQ, DIRECT).unwrap();
        assert!(p.estimated_arena_bytes.is_none());
        assert!(p.arena_keep_free_gb.is_none());
        assert!(p.window_limit_bytes.is_none());
        assert!(p.requested_slots > n && p.requested_slots <= 1500);
        assert!(p.budget_bytes <= 394_854_400);
        assert!(plan(Host { available: 0, ..M4 }, GSQ, DIRECT).is_err());
        assert!(plan(
            Host {
                working_set: 0,
                ..M4
            },
            GSQ,
            DIRECT
        )
        .is_err());
    }

    #[test]
    fn streaming_reserve_only_tightens_a_small_mac_when_ram_is_the_limit() {
        let busy = Host {
            available: 15_294_971_904,
            ..M4
        };
        let p = plan(busy, GSQ, DIRECT).unwrap();
        assert_eq!(p.arena_keep_free_gb, Some(13));
        assert_eq!(p.requested_slots, 39);
        assert_eq!(plan(M4, GSQ, DIRECT).unwrap().arena_keep_free_gb, Some(10));
        for host in [
            Host {
                available: 20 * GIB,
                ..M4
            },
            Host {
                working_set: 13 * GIB,
                ..M4
            },
            Host {
                physical: 64 * GIB,
                ..busy
            },
        ] {
            assert_eq!(plan(host, GSQ, DIRECT).unwrap().arena_keep_free_gb, None);
        }
    }

    #[test]
    fn m4_physical_runs_reproduce_the_startup_grants() {
        // 24 December, Q3_K without MTP. The grants still fit, but a
        // paired KEEP10 run would now weaken the automatic reserve.
        for (available, slots) in [
            (15_294_971_904, 39),
            (15_379_808_256, 40),
            (15_473_311_744, 41),
            (15_435_825_152, 41),
        ] {
            let host = Host {
                available,
                working_set: 19_069_665_280,
                ..M4
            };
            let p = plan(host, GSQ, DIRECT).unwrap();
            assert_eq!(p.requested_slots, slots);
            assert_eq!(p.budget_bytes, slots * GSQ.largest);
            assert_eq!(p.arena_keep_free_gb, Some(13));
        }
    }

    fn profile() -> Value {
        json!({"arch":"qwen4exp_q4_lite","backend":"metal","args":["--expert-profile","rank.bin",
            "--expert-cache","auto","--vram-reserve-mib","512","--prefill","1024","--max-context","4096"]})
    }

    #[test]
    fn manual_or_ineligible_profiles_are_byte_identical_without_probing() {
        let check = |mut cfg: Value| {
            let before = cfg.clone();
            assert!(apply(&mut cfg, || panic!("unexpected probe"))
                .unwrap()
                .is_none());
            assert_eq!(cfg, before);
        };
        for v in ["0", "64", "1500", "237", "", "--other"] {
            let mut cfg = profile();
            cfg["args"][3] = json!(v);
            check(cfg);
        }
        for (key, val) in [
            ("arch", json!("flash_next")),
            ("backend", json!("cuda")),
            ("backend", json!("sycl")),
            ("backend", Value::Null),
            ("memory_guard", json!(false)),
            ("drafting", json!("dflash2")),
            ("env", json!({"STRATA_METAL_ARENA_GB":"6"})),
            ("env", json!({"STRATA_METAL_KEEP_FREE_GB":"9"})),
            ("env", json!(["malformed"])),
            ("env", json!({"STRATA_NO_QWEN4_MEMORY_GUARD":"1"})),
            ("args_written", json!(["--expert-cache", "512"])),
            ("user_args", json!(["--expert-cache", "80"])),
            ("user_args", json!(["--ram-reserve-mib", "4096"])),
        ] {
            let mut cfg = profile();
            cfg[key] = val;
            check(cfg);
        }
        for flag in [
            "--expert-cache",
            "--expert-cache=99",
            "--kv=fp16",
            "--kv",
            "--dflash2",
            "--expert-cache-per-layer",
            "--vram-budget",
            "--vram-reserve-mib",
            "--ram-reserve-mib",
            "--mmap-experts",
        ] {
            let mut cfg = profile();
            cfg["args"]
                .as_array_mut()
                .unwrap()
                .extend([json!(flag), json!("auto")]);
            check(cfg);
        }
        let mut cfg = profile();
        cfg["args"][5] = json!("1536");
        check(cfg);
        assert!(apply(&mut profile(), || Ok(None)).unwrap().is_none());
    }

    #[test]
    fn bad_layouts_and_probe_failures_cannot_relaunch_unbounded_auto() {
        let data = index();
        for bad in [
            data.replace("256, total", "128, total"),
            data.replace("12635340800", "1"),
            data.replacen("0 11 11 0 ", "1 11 11 0 ", 1),
            data.replacen("0 11 11 0 ", "0 11 11 9 ", 1),
            data.replace("1351680", "18446744073709551615"),
            data.replace("1351680", "0"),
            data.lines().take(40).collect::<Vec<_>>().join("\n"),
            format!("{data}40 11 11 0 42 1 2 3\n"),
        ] {
            assert!(read_pack(&bad, TRUNK).is_none());
        }
        assert!(read_pack(&data, GSQ.experts).is_none());
        let mut cfg = profile();
        assert!(apply(&mut cfg, || anyhow::bail!("failed")).is_err());
        assert!(apply(&mut cfg, || Ok(Some(M4))).is_err());
        assert_eq!(cfg, profile());
    }

    #[test]
    fn pinned_ple_must_fit_at_start_even_if_the_mapped_projection_is_identical() {
        let mapped = Window {
            ple: PLE_ROWS * 192,
            ..DIRECT
        };
        assert_eq!(plan(M4, GSQ, mapped).unwrap().requested_slots, TOP_K);
        let locked = Window {
            pinned_ple: 21_760_487_616,
            ..mapped
        };
        assert!(plan(M4, GSQ, locked).is_err());
    }

    #[test]
    fn temporary_control_profile_keeps_drafting_and_prices_ple_separately() {
        let temp = tempfile::tempdir().unwrap();
        let root = temp.path();
        let trunk = root.join("trunk.gguf");
        let table = root.join("ple.gguf");
        // A small, synthetic trunk keeps this test portable to filesystems without sparse files.
        let index_file = root.join("native_experts.txt");
        let mut data = format!(
            "# strata native experts v3: layout (n_expert 256, total {}; test)\n",
            LAYERS * EXPERTS * 257
        );
        for l in 0..LAYERS {
            data.push_str(&format!("{l} 11 11 {} 257 32 64 96\n", l * EXPERTS * 257));
        }
        fs::write(&index_file, data).unwrap();
        fs::File::create(&trunk).unwrap().set_len(3 * MIB).unwrap();
        fs::write(&table, b"test").unwrap();
        let mut original = profile();
        original["args"].as_array_mut().unwrap().extend([
            json!("--pack"),
            json!(root),
            json!("--native"),
            json!(trunk),
            json!("--ple-gguf"),
            json!(table),
        ]);
        original["args_written"] = original["args"].clone();
        original["mtp"] = json!(false);
        let mut cfg = original.clone();
        let p = apply(&mut cfg, || Ok(Some(M4))).unwrap().unwrap();
        let mut expected = original.clone();
        for key in ["args", "args_written"] {
            expected[key][3] = json!(p.requested_slots.to_string());
        }
        assert_eq!(cfg, expected);
        let mut streaming = original.clone();
        streaming["env"] = json!({"STRATA_PREFILL_CPU_SHARE": "1"});
        let small = Host {
            working_set: 12 * GIB,
            available: 11 * GIB,
            ..M4
        };
        let p = apply(&mut streaming, || Ok(Some(small))).unwrap().unwrap();
        assert_eq!(p.arena_keep_free_gb, Some(16));
        assert_eq!(streaming["env"]["STRATA_METAL_KEEP_FREE_GB"], "16");
        assert_eq!(streaming["env"]["STRATA_PREFILL_CPU_SHARE"], "1");
        assert!(streaming["env"].get("STRATA_METAL_ARENA_GB").is_none());
        assert_eq!(p.ple_reserve_bytes, 500_000_000);
        assert_eq!(p.largest_blob_bytes, 512);
        assert!(!serde_json::to_string(&p).unwrap().contains("gguf"));
        assert!(apply(&mut cfg, || panic!("must not reapply"))
            .unwrap()
            .is_none());

        let mut long = original.clone();
        for key in ["args", "args_written"] {
            long[key][9] = json!("8192");
        }
        let p = apply(&mut long, || Ok(Some(small))).unwrap().unwrap();
        assert_eq!(p.context_tokens, 8192);
        assert_eq!(long["env"]["STRATA_METAL_KEEP_FREE_GB"], "16");
        assert_eq!(p.window_limit_bytes, Some(small.physical - 16 * GB));

        let mut mapped = original.clone();
        mapped["args"]
            .as_array_mut()
            .unwrap()
            .extend([json!("--ple-io"), json!("mmap")]);
        mapped["args_written"] = mapped["args"].clone();
        let p = apply(&mut mapped, || Ok(Some(M4))).unwrap().unwrap();
        assert_eq!(p.ple_reserve_bytes, 30_720_688_128);
        assert_eq!(p.requested_slots, TOP_K);
        assert_eq!(mapped["args"].as_array().unwrap().last().unwrap(), "mmap");
        assert_eq!(original["args"][3], "auto");
        fs::write(index_file, vec![0; 65537]).unwrap();
        assert!(apply(&mut original, || Ok(Some(M4))).is_err());
    }
}
