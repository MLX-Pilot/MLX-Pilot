//! Live macOS admission shared by the native Engine Builder and watch-mac.
//! Only the caller that owns the process may monitor a PID or signal it.
use crate::omlx_memory::{plan, Decision, Machine, Request, Sample};
use anyhow::{ensure, Context, Result};
use std::time::{Duration, Instant};
use tokio::{process::Command, time::timeout};

async fn read(path: &str, args: &[&str]) -> Result<String> {
    let out = timeout(
        Duration::from_secs(2),
        Command::new(path)
            .env("LC_ALL", "C")
            .args(args)
            .kill_on_drop(true)
            .output(),
    )
    .await??;
    ensure!(out.status.success(), "{path} failed");
    Ok(String::from_utf8(out.stdout)?)
}

pub fn pages(vm: &str, key: &str) -> Option<u64> {
    let line = vm.lines().find_map(|s| s.strip_prefix(key))?;
    line.strip_prefix(':')?
        .trim()
        .trim_end_matches('.')
        .parse()
        .ok()
}

pub fn gpu(stats: &str, key: &str) -> Option<u64> {
    let stats = stats
        .lines()
        .find(|s| s.contains("\"PerformanceStatistics\""))?;
    let value = stats.split_once(&format!("\"{key}\"="))?.1;
    value.split([',', '}']).next()?.trim().parse().ok()
}

pub fn page_size(vm: &str) -> Option<u64> {
    vm.split_once("page size of ")?
        .1
        .split_whitespace()
        .next()?
        .parse()
        .ok()
}

async fn sample(start: Instant) -> Result<Sample> {
    let vm = read("/usr/bin/vm_stat", &[]).await?;
    let agx = read(
        "/usr/sbin/ioreg",
        &["-r", "-c", "AGXAccelerator", "-d", "1"],
    )
    .await
    .unwrap_or_default();
    let pressure = read(
        "/usr/sbin/sysctl",
        &["-n", "kern.memorystatus_vm_pressure_level"],
    )
    .await?;
    Ok(Sample {
        elapsed_ms: start.elapsed().as_millis().try_into()?,
        pressure: pressure.trim().parse()?,
        page_size_bytes: page_size(&vm).context("missing page size")?,
        free_pages: pages(&vm, "Pages free").context("missing free pages")?,
        inactive_pages: pages(&vm, "Pages inactive").context("missing inactive pages")?,
        compressor_pages: pages(&vm, "Pages occupied by compressor")
            .context("missing compressor")?,
        swapouts: pages(&vm, "Swapouts").context("missing swapouts")?,
        gpu_used_bytes: gpu(&agx, "In use system memory"),
    })
}

pub async fn live(request: Request) -> Result<Decision> {
    timeout(Duration::from_secs(8), probe(request))
        .await
        .context("Memory probe timed out")?
}

async fn probe(request: Request) -> Result<Decision> {
    let mut machine = Machine::detect()?;
    // A lower manual wired ceiling must win. Zero means the Metal default.
    if let Ok(wired) = read("/usr/sbin/sysctl", &["-n", "iogpu.wired_limit_mb"]).await {
        let mib = wired.trim().parse::<u64>()?;
        if mib > 0 {
            machine.working_set_bytes = machine.working_set_bytes.min(mib.saturating_mul(1 << 20));
        }
    }
    let start = Instant::now();
    let first = sample(start).await?;
    tokio::time::sleep(Duration::from_millis(250)).await;
    plan(machine, &[first, sample(start).await?], request)
}
