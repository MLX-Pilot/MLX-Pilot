//! Telemetry for one disposable, automatically budgeted Metal launch.
//! Engine logs describe its startup. VM counters describe the entire Mac.
use mlx_engine_builder::strata_metal::Plan;
use serde::Serialize;
use std::time::{Duration, Instant};
use tokio::sync::watch;

const SAMPLE: Duration = Duration::from_secs(1);
const SWAP_WARNING: u64 = 512 << 20;

#[derive(Clone, Copy, Default)]
struct Reading {
    pressure: Option<u32>,
    swap: Option<u64>,
}

#[cfg(all(target_os = "macos", target_arch = "aarch64"))]
fn sample() -> Reading {
    use std::ffi::{c_char, c_int, c_void, CStr};
    extern "C" {
        fn sysctlbyname(
            name: *const c_char,
            old: *mut c_void,
            size: *mut usize,
            new: *mut c_void,
            len: usize,
        ) -> c_int;
    }
    fn read<const N: usize>(key: &CStr) -> Option<[u8; N]> {
        let mut bytes = [0; N];
        let mut len = N;
        // SAFETY: read only, N writable bytes and a NUL-terminated name.
        // Reject short reads and ABI changes instead of reporting zero.
        let rc = unsafe {
            sysctlbyname(
                key.as_ptr(),
                bytes.as_mut_ptr().cast(),
                &mut len,
                std::ptr::null_mut(),
                0,
            )
        };
        (rc == 0 && len == N).then_some(bytes)
    }
    Reading {
        pressure: read(c"kern.memorystatus_vm_pressure_level").map(u32::from_ne_bytes),
        // Darwin sys/sysctl.h: xsw_usage starts with three uint64_t
        // byte counts (total, available, used), followed by two 32-bit fields.
        swap: read::<32>(c"vm.swapusage").and_then(|bytes| {
            let total = u64::from_ne_bytes(bytes[..8].try_into().ok()?);
            let used = u64::from_ne_bytes(bytes[16..24].try_into().ok()?);
            (used <= total).then_some(used)
        }),
    }
}

#[cfg(not(all(target_os = "macos", target_arch = "aarch64")))]
fn sample() -> Reading {
    Reading::default()
}

#[derive(Debug, Clone, Default, Serialize)]
pub(super) struct System {
    samples: u64,
    missing_samples: u64,
    pressure: Option<u32>,
    pressure_max: Option<u32>,
    #[serde(skip)]
    streak: u64,
    longest_warning: u64,
    swap_start_bytes: Option<u64>,
    swap_used_bytes: Option<u64>,
    swap_peak_bytes: Option<u64>,
    swap_growth_bytes: Option<u64>,
    #[serde(skip)]
    updated: Option<Instant>,
}

impl System {
    fn record(&mut self, r: Reading) {
        if self.samples == 0 {
            self.swap_start_bytes = r.swap;
        }
        self.samples += 1;
        self.updated = Some(Instant::now());
        self.pressure = r.pressure.filter(|p| matches!(p, 1 | 2 | 4));
        if self.pressure.is_none() || r.swap.is_none() {
            self.missing_samples += 1;
        }
        self.pressure_max = self.pressure_max.max(self.pressure);
        self.streak = if self.pressure == Some(2) {
            self.streak + 1
        } else {
            0
        };
        self.longest_warning = self.longest_warning.max(self.streak);
        self.swap_used_bytes = r.swap;
        self.swap_peak_bytes = self.swap_peak_bytes.max(r.swap);
        self.swap_growth_bytes = self
            .swap_peak_bytes
            .zip(self.swap_start_bytes)
            .map(|(peak, start)| peak.saturating_sub(start));
    }

    fn degraded(&self) -> bool {
        self.pressure_max == Some(4)
            || self.longest_warning >= 3
            || self.swap_growth_bytes.is_some_and(|n| n >= SWAP_WARNING)
    }

    pub(super) fn startup_safe(&self) -> bool {
        // A brief warning can clear before readiness. Never lose it to a newer sample.
        self.pressure_max == Some(1) && self.snapshot().pressure == Some(1) && !self.degraded()
    }

    fn snapshot(&self) -> Self {
        let mut snapshot = self.clone();
        if self.updated.is_none_or(|at| at.elapsed() > 3 * SAMPLE) {
            snapshot.pressure = None;
            snapshot.swap_used_bytes = None;
        }
        snapshot
    }
}

// Only called after the automatic Metal profile passed admission. The receiver
// belongs to OwnedServer; failed starts, cancellation and unload end the task.
pub(super) fn monitor() -> Result<watch::Receiver<System>, &'static str> {
    begin(sample())
}

pub(super) async fn startup_veto(monitor: Option<&watch::Receiver<System>>) {
    let Some(mut rx) = monitor.cloned() else {
        return std::future::pending().await;
    };
    while rx.borrow_and_update().startup_safe() {
        if !matches!(
            tokio::time::timeout(3 * SAMPLE, rx.changed()).await,
            Ok(Ok(()))
        ) {
            return;
        }
    }
}

fn begin(initial: Reading) -> Result<watch::Receiver<System>, &'static str> {
    if initial.pressure != Some(1) {
        return Err("Strata Metal load deferred: cannot confirm normal macOS memory pressure");
    }
    let mut system = System::default();
    system.record(initial);
    let (tx, rx) = watch::channel(system);
    tokio::spawn(async move {
        loop {
            tokio::select! {
                _ = tx.closed() => break,
                _ = tokio::time::sleep(SAMPLE) => {
                    let reading = sample();
                    tx.send_modify(|system| {
                        let before = system.degraded();
                        let critical = system.pressure_max == Some(4);
                        system.record(reading);
                        if (!before && system.degraded()) || (!critical && system.pressure_max == Some(4)) {
                            tracing::warn!(?system, "System memory degraded while Strata Metal was active");
                        }
                    });
                }
            }
        }
    });
    Ok(rx)
}

#[derive(Debug, Clone, Serialize)]
pub(super) struct MetalObserved {
    pub(super) state: &'static str,
    cache_status: &'static str,
    cache_slots: Option<u64>,
    cache_gib: Option<f64>,
    over_budget: Option<bool>,
    arena_status: &'static str,
    engine_planned_arena_gb: Option<f64>,
    arena_gb: Option<f64>,
    arena_slots: Option<u64>,
    arena_classes: Option<u64>,
    arena_over_plan: Option<bool>,
    footprint_gb: Option<f64>,
    footprint_cap_gb: Option<f64>,
    footprint_over_cap: Option<bool>,
    kv_status: &'static str,
    system: System,
}

// Require exactly one complete observation for the latest start. Do not
// capture raw log text (paths, credentials or prompt data) in the result.
fn unique<'a>(body: &'a str, prefix: &str) -> Option<&'a str> {
    let mut matches = body.lines().filter_map(|line| line.strip_prefix(prefix));
    let first = matches.next()?;
    matches.next().is_none().then_some(first)
}

fn decimal(value: &str) -> Option<f64> {
    let n = value.parse::<f64>().ok()?;
    (n.is_finite() && n > 0.0).then_some(n)
}

fn count(value: &str) -> Option<u64> {
    value.parse::<u64>().ok().filter(|n| *n > 0)
}

fn arena(body: &str) -> Option<(f64, u64, u64)> {
    let line = unique(body, "strata metal stream: expert arena ")?;
    let (gb, line) = line.split_once(" GB, ")?;
    let (slots, line) = line.split_once(" slots in ")?;
    let classes = line.split_once(" size classes,")?.0;
    Some((decimal(gb)?, count(slots)?, count(classes)?))
}

fn cache(body: &str) -> Option<(u64, f64)> {
    let line = unique(body, "strata generate: expert cache ")?;
    let (slots, line) = line.split_once(" slots, ")?;
    Some((count(slots)?, decimal(line.split_once(" GiB")?.0)?))
}

fn footprint(body: &str) -> Option<(f64, f64, bool)> {
    let line = unique(
        body,
        "strata metal stream: resident footprint after the fill: the process holds ",
    )?;
    let (held, line) = line.split_once(" GB (")?;
    let (cap, suffix) = line.split_once(" GB, cap ")?.1.split_once(" GB")?;
    let held = decimal(held)?;
    let cap = decimal(cap)?;
    Some((held, cap, held > cap || suffix.contains("OVER THE CAP")))
}

fn matching_start(log: &str, requested: u64) -> Option<&str> {
    let (head, last) = log.rsplit_once(" engine started: ")?;
    if !head.lines().next_back()?.starts_with("[strata] ") {
        return None;
    }
    let (command, body) = last.split_once('\n')?;
    let mut tokens = command.split_whitespace();
    let mut serve = false;
    let mut cache = None;
    while let Some(token) = tokens.next() {
        if token == "--serve" {
            serve = true;
        } else if token.starts_with("--expert-cache") {
            if token != "--expert-cache" || cache.is_some() {
                return None;
            }
            cache = Some(count(tokens.next()?)?);
        }
    }
    (serve && cache == Some(requested)).then_some(body)
}

impl MetalObserved {
    pub(super) fn startup_failure(&self, context: u32, elapsed_ms: u128) -> String {
        let stage = if self.footprint_gb.is_some() {
            "filled"
        } else if self.arena_gb.is_some() {
            "arena_allocated"
        } else if self.engine_planned_arena_gb.is_some() {
            "arena_planned"
        } else if self.cache_slots.is_some() {
            "initial_cache"
        } else {
            "unverified"
        };
        let peak = self
            .system
            .pressure_max
            .map_or_else(|| "unknown".into(), |p| p.to_string());
        format!("Strata Metal load deferred: unsafe or unconfirmed memory during starting (context={context}, last_observed={stage}, pressure_max={peak}, elapsed_ms={elapsed_ms})")
    }

    pub(super) fn read(log: &str, plan: &Plan, system: &System) -> Self {
        Self::parse(
            log,
            plan.requested_slots,
            plan.budget_bytes,
            plan.arena_size_classes.zip(plan.arena_floor_bytes),
            system,
        )
    }

    fn parse(
        log: &str,
        requested: u64,
        budget: u64,
        floor: Option<(u64, u64)>,
        system: &System,
    ) -> Self {
        let body = matching_start(log, requested).unwrap_or_default();
        let initial = cache(body);
        // Cache logs use GiB rounded to hundredths. More small slots can fit
        // the same grant; their count is not an overrun.
        let over_budget = initial.map(|(_, gib)| gib > budget as f64 / (1u64 << 30) as f64 + 0.005);
        let planned = unique(body, "strata metal stream: planned resident footprint ")
            .and_then(|line| decimal(line.split_once(" GB = arena ")?.1.split_once(" + ")?.0));
        let observed = arena(body);
        // The engine prints the planned arena to tenths of a decimal GB,
        // the actual arena to hundredths. Only flag an unambiguous overrun.
        let arena_over_plan = observed.zip(planned).map(|((gb, _, _), n)| gb > n + 0.055);
        let consistent =
            observed
                .zip(floor)
                .is_some_and(|((gb, slots, classes), (expected, bytes))| {
                    classes == expected
                        && slots >= 576 * expected
                        && gb + 0.005 >= bytes as f64 / 1e9
                });
        let held = footprint(body);
        let mut out = Self {
            state: "unverified",
            cache_status: match over_budget {
                Some(true) => "over_budget",
                Some(false) => "within_log_precision",
                None => "unverified",
            },
            cache_slots: initial.map(|v| v.0),
            cache_gib: initial.map(|v| v.1),
            over_budget,
            arena_status: match arena_over_plan {
                Some(true) => "over_plan",
                Some(false) if consistent => "within_log_precision",
                _ if floor.is_none() && observed.is_none() && initial.is_some() => "not_applicable",
                _ => "unverified",
            },
            engine_planned_arena_gb: planned,
            arena_gb: observed.map(|v| v.0),
            arena_slots: observed.map(|v| v.1),
            arena_classes: observed.map(|v| v.2),
            arena_over_plan,
            footprint_gb: held.map(|v| v.0),
            footprint_cap_gb: held.map(|v| v.1),
            footprint_over_cap: held.map(|v| v.2),
            // The stock engine does not log allocated KV bytes.
            kv_status: "unverified",
            system: System::default(),
        };
        out.update(system);
        out
    }

    pub(super) fn invalidate(&mut self, plan: &Plan) {
        *self = Self::read("", plan, &self.system);
    }

    pub(super) fn update(&mut self, system: &System) {
        self.system = system.snapshot();
        self.state = if self.system.pressure_max == Some(4) {
            "critical"
        } else if self.over_budget == Some(true)
            || self.arena_over_plan == Some(true)
            || self.footprint_over_cap == Some(true)
            || self.system.degraded()
        {
            "degraded"
        } else if self.cache_status == "unverified"
            || self.arena_status == "unverified"
            || (self.arena_status != "not_applicable" && self.footprint_over_cap.is_none())
            || self.system.pressure.is_none()
            || self.system.missing_samples != 0
        {
            "unverified"
        } else {
            "sampled"
        };
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // Redacted Control and engine lines from the 24 Dec isolated daemon start.
    const START: &str =
        "[strata] 16:03:22 engine started: /private/path --serve --expert-cache 8 --prefill 4096\n";
    const LOG: &str = "strata generate: expert cache 13 slots, 0.01 GiB of VRAM; policy is
strata metal stream: planned resident footprint 8.8 GB = arena 1.8 + 6.5 held before it + 0.5 reserved for the n-gram table; cap 8.8 GB
strata metal stream: expert arena 3.01 GB, 2304 slots in 4 size classes, 0 experts read
strata metal stream: resident footprint after the fill: the process holds 6.6 GB (6.6 GB resident), planned 10.0 GB, cap 8.8 GB
";
    fn read(log: &str) -> MetalObserved {
        let mut system = System::default();
        system.record(reading(1, 5264));
        MetalObserved::parse(log, 8, 14_286_848, Some((4, 3_010_461_696)), &system)
    }
    fn reading(pressure: u32, mib: u64) -> Reading {
        Reading {
            pressure: Some(pressure),
            swap: Some(mib << 20),
        }
    }

    #[test]
    fn small_cache_and_large_arena_are_independent() {
        let obs = read(&format!("{START}{LOG}"));
        assert_eq!(obs.cache_slots, Some(13));
        assert_eq!(obs.over_budget, Some(false));
        assert_eq!(obs.engine_planned_arena_gb, Some(1.8));
        assert_eq!(obs.arena_gb, Some(3.01));
        assert_eq!(obs.arena_over_plan, Some(true));
        assert_eq!(obs.footprint_over_cap, Some(false));
        assert_eq!(obs.state, "degraded");
        assert_eq!(obs.kv_status, "unverified");
        assert!(!serde_json::to_string(&obs).unwrap().contains("private"));
    }

    #[tokio::test]
    async fn startup_aborts_on_the_first_warning_even_if_it_recovers_before_ready() {
        let mut s = System::default();
        s.record(reading(1, 2));
        let (tx, rx) = watch::channel(s);
        let veto = startup_veto(Some(&rx));
        tokio::pin!(veto);
        tokio::select! {
            biased;
            _ = &mut veto => panic!("normal startup was vetoed"),
            _ = std::future::ready(()) => {}
        }
        tx.send_modify(|s| s.record(reading(2, 2)));
        tx.send_modify(|s| s.record(reading(1, 2)));
        tokio::time::timeout(SAMPLE, veto).await.unwrap();
        assert!(!rx.borrow().degraded());
        let log = format!(
            "{START}{}",
            LOG.lines().take(2).collect::<Vec<_>>().join("\n")
        );
        let obs = MetalObserved::parse(&log, 8, 8 * 1_785_856, None, &rx.borrow());
        let message = obs.startup_failure(8192, 5660);
        assert!(message.contains(
            "context=8192, last_observed=arena_planned, pressure_max=2, elapsed_ms=5660"
        ));
        assert!(!message.contains("private"));
    }

    #[tokio::test]
    async fn startup_requires_live_normal_pressure_and_bounded_swap() {
        for next in [Reading::default(), reading(4, 1), reading(1, 513)] {
            let mut s = System::default();
            s.record(reading(1, 1));
            s.record(next);
            assert!(!s.startup_safe());
        }
        let mut normal = System::default();
        normal.record(reading(1, 1));
        let (tx, rx) = watch::channel(normal);
        drop(tx);
        tokio::time::timeout(SAMPLE, startup_veto(Some(&rx)))
            .await
            .unwrap();
        tokio::select! {
            biased;
            _ = startup_veto(None) => panic!("unmonitored backend was vetoed"),
            _ = std::future::ready(()) => {}
        }
    }

    #[test]
    fn rounded_gib_and_decimal_gb_do_not_overstate_precision() {
        let log = format!("{START}{LOG}")
            .replace("arena 1.8", "arena 3.0")
            .replace("13 slots, 0.01", "94 slots, 0.11")
            .replace("--expert-cache 8", "--expert-cache 64");
        let mut system = System::default();
        system.record(reading(1, 2000));
        let check = |text: &str| {
            MetalObserved::parse(text, 64, 64 * 1_785_856, Some((4, 3_010_461_696)), &system)
        };
        let obs = check(&log);
        assert_eq!(obs.cache_slots, Some(94));
        assert_eq!(obs.over_budget, Some(false));
        assert_eq!(obs.arena_over_plan, Some(false));
        assert_eq!(obs.state, "sampled");
        let above = check(&log.replace("0.11 GiB", "0.12 GiB"));
        assert_eq!(above.over_budget, Some(true));
        assert_eq!(above.state, "degraded");
        assert_eq!(
            check(&log.replace("cap 8.8 GB", "cap 8.8 GB - OVER THE CAP")).state,
            "degraded"
        );
    }

    #[test]
    fn missing_corrupt_or_stale_evidence_is_never_reused() {
        for log in [
            "".into(),
            LOG.into(),
            format!("{START}{LOG}{START}"),
            format!("{START}{LOG}{LOG}"),
            format!("{START}{LOG}").replace("cache 8", "cache 9"),
            format!("{START}{LOG}").replace("cache 8", "cache 8 --expert-cache 8"),
            format!("{START}{LOG}")
                .replace("0.01", "NaN")
                .replace("3.01", "inf"),
        ] {
            let obs = read(&log);
            assert_eq!(obs.cache_status, "unverified");
            assert_eq!(obs.over_budget, None);
            assert_eq!(obs.state, "unverified");
        }
        let latest =
            format!("{START}{LOG}{START}strata generate: expert cache 13 slots, 0.01 GiB\n");
        let obs = read(&latest);
        assert_eq!(obs.cache_slots, Some(13));
        assert_eq!(obs.arena_gb, None);
        assert_eq!(obs.state, "unverified");
    }

    #[test]
    fn high_baseline_is_not_growth_and_the_peak_survives_recovery() {
        let mut obs = read("");
        let mut system = System::default();
        system.record(reading(1, 5264));
        system.record(reading(2, 5100));
        assert_eq!(system.swap_growth_bytes, Some(0));
        assert!(!system.degraded());
        system.record(reading(1, 5264 + 1475));
        system.record(reading(1, 5300));
        obs.update(&system);
        assert_eq!(obs.state, "degraded");
        assert_eq!(obs.system.swap_growth_bytes, Some(1475 << 20));
        system.record(reading(4, 5100));
        obs.update(&system);
        assert_eq!(obs.state, "critical");
    }

    #[test]
    fn pressure_gaps_and_missing_swap_do_not_imply_normal_readings() {
        for initial in [
            Reading::default(),
            reading(0, 1),
            reading(2, 1),
            reading(4, 1),
        ] {
            assert!(begin(initial).is_err());
        }
        let mut s = System::default();
        s.record(Reading::default());
        for p in [2, 2, 1, 2, 2] {
            s.record(reading(p, 100));
        }
        assert!(!s.degraded());
        assert_eq!(s.swap_growth_bytes, None);
        s.record(reading(2, 100));
        assert!(s.degraded());
        s.updated = Some(Instant::now() - 4 * SAMPLE);
        assert_eq!(s.snapshot().pressure, None);
        assert_eq!(s.snapshot().swap_used_bytes, None);
    }
}
