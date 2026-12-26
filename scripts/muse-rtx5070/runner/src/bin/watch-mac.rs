//! Sample one benchmark process. No arguments are passed through a shell.
use anyhow::{ensure, Context, Result};
use mlx_engine_builder::omlx_memory::{plan, Decision, Machine, Request, Sample};
use mlx_engine_builder::omlx_probe::{gpu, live, page_size, pages};
use serde::Deserialize;
use serde_json::json;
use std::{
    env,
    fs::OpenOptions,
    io::{self, Read, Write},
    process::{self, Command, ExitCode},
    thread,
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};

struct Process {
    started: String,
    rss_kib: u64,
    cpu_pct: f64,
}

fn inspect(pid: u32) -> Result<Option<Process>> {
    let ps = Command::new("/bin/ps")
        .env("LC_ALL", "C")
        .args(["-p", &pid.to_string(), "-o", "state=,rss=,%cpu=,lstart="])
        .output()?;
    if ps.status.code() == Some(1) && ps.stdout.is_empty() && ps.stderr.is_empty() {
        return Ok(None);
    }
    ensure!(ps.status.success(), "ps failed for {pid}");
    let mut parts = std::str::from_utf8(&ps.stdout)?.split_whitespace();
    if parts
        .next()
        .context("missing process state")?
        .starts_with('Z')
    {
        return Ok(None);
    }
    let rss_kib = parts.next().context("missing RSS")?.parse()?;
    let cpu_pct = parts.next().context("missing CPU")?.parse()?;
    let started = parts.collect::<Vec<_>>().join(" ");
    ensure!(!started.is_empty(), "missing process start time");
    Ok(Some(Process {
        started,
        rss_kib,
        cpu_pct,
    }))
}

fn read(path: &str, args: &[&str]) -> Result<String> {
    let out = Command::new(path).env("LC_ALL", "C").args(args).output()?;
    ensure!(out.status.success(), "{path} failed");
    Ok(String::from_utf8(out.stdout)?)
}

fn mib(swap: &str, key: &str) -> Option<f64> {
    let value = swap
        .split_once(key)?
        .1
        .trim()
        .strip_prefix('=')?
        .split_whitespace()
        .next()?;
    let scale = match value.chars().last()? {
        'K' => 1.0 / 1024.,
        'M' => 1.,
        'G' => 1024.,
        _ => return None,
    };
    Some(value[..value.len() - 1].parse::<f64>().ok()? * scale)
}

fn check_pressure(pressure: u32, terminate: impl FnOnce() -> bool) -> (bool, ExitCode) {
    if pressure >= 4 {
        (terminate(), ExitCode::from(42))
    } else {
        (false, ExitCode::SUCCESS)
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Simulation {
    machine: Machine,
    samples: Vec<Sample>,
    request: Request,
}

fn admission(simulated: bool, input: impl Read) -> Result<Decision> {
    let mut bytes = Vec::new();
    input.take(16385).read_to_end(&mut bytes)?;
    ensure!(bytes.len() <= 16384, "oversized memory request");
    if simulated {
        let sim: Simulation = serde_json::from_slice(&bytes)?;
        return plan(sim.machine, &sim.samples, sim.request);
    }
    // Live requests cannot supply their own telemetry.
    let request = serde_json::from_slice(&bytes)?;
    tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()?
        .block_on(live(request))
}

fn main() -> Result<ExitCode> {
    let args: Vec<_> = env::args().collect();
    if args.len() == 2 && matches!(args[1].as_str(), "--plan" | "--simulate") {
        let decision = admission(args[1] == "--simulate", io::stdin().lock())?;
        println!("{}", serde_json::to_string(&decision)?);
        return Ok(ExitCode::SUCCESS);
    }
    ensure!(cfg!(target_os = "macos"), "watch-mac requires macOS");
    ensure!(args.len() == 3, "watch-mac PID PATH.jsonl");
    let pid: u32 = args[1].parse()?;
    ensure!(pid > 1 && pid != process::id(), "invalid benchmark PID");
    let mut options = OpenOptions::new();
    options.write(true).create_new(true);
    #[cfg(unix)]
    std::os::unix::fs::OpenOptionsExt::mode(&mut options, 0o600);
    let mut file = options.open(&args[2])?;
    let mut started = None;
    while let Some(p) = inspect(pid)? {
        // Stop monitoring if the PID has been recycled by macOS.
        if started.get_or_insert_with(|| p.started.clone()) != &p.started {
            break;
        }
        let tic = Instant::now();
        let unix_ms = SystemTime::now().duration_since(UNIX_EPOCH)?.as_millis();
        let sys = read(
            "/usr/sbin/sysctl",
            &["-n", "kern.memorystatus_vm_pressure_level", "vm.swapusage"],
        )?;
        let mut lines = sys.lines();
        let pressure = lines
            .next()
            .context("missing memory pressure")?
            .trim()
            .parse::<u32>()?;
        let swap = lines.next().unwrap_or_default();
        let (sigterm_sent, status) = check_pressure(pressure, || {
            // Check the start time again immediately before the signal.
            matches!(inspect(pid), Ok(Some(ref current)) if current.started == p.started)
                && Command::new("/bin/kill")
                    .args(["-TERM", &pid.to_string()])
                    .status()
                    .is_ok_and(|s| s.success())
        });
        // Do not launch optional probes under critical pressure.
        let (vm, agx) = if status == ExitCode::SUCCESS {
            (
                read("/usr/bin/vm_stat", &[]).unwrap_or_default(),
                read(
                    "/usr/sbin/ioreg",
                    &["-r", "-c", "AGXAccelerator", "-d", "1"],
                )
                .unwrap_or_default(),
            )
        } else {
            (String::new(), String::new())
        };
        let page_size_bytes = page_size(&vm);
        let row = json!({
            "unix_ms": unix_ms, "pid": pid, "rss_kib": p.rss_kib, "cpu_pct": p.cpu_pct,
            "pressure": pressure, "critical": status != ExitCode::SUCCESS, "sigterm_sent": sigterm_sent,
            "swap_used_mib": mib(swap,"used"), "swap_total_mib": mib(swap,"total"),
            "page_size_bytes": page_size_bytes, "free_pages": pages(&vm, "Pages free"),
            "inactive_pages": pages(&vm,"Pages inactive"),
            "wired_pages": pages(&vm,"Pages wired down"),
            "compressor_pages": pages(&vm,"Pages occupied by compressor"),
            "swapins": pages(&vm,"Swapins"), "swapouts": pages(&vm,"Swapouts"),
            "gpu_pct": gpu(&agx,"Device Utilization %"), "gpu_used_bytes": gpu(&agx,"In use system memory"),
        });
        let written = writeln!(file, "{row}").and_then(|_| file.flush());
        if status != ExitCode::SUCCESS {
            // Do not mask the critical exit code even if the disk is full.
            return Ok(status);
        }
        written?;
        thread::sleep(Duration::from_secs(1).saturating_sub(tic.elapsed()));
    }
    Ok(ExitCode::SUCCESS)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn admission_modes_do_not_accept_injected_live_telemetry_or_large_payloads() {
        let forged = br#"{"bits":3,"expert_bytes":256,"other_bytes":1,"largest_tensor_bytes":1,"context":4096,"samples":[]}"#;
        assert!(admission(false, &forged[..])
            .unwrap_err()
            .to_string()
            .contains("unknown field"));
        for simulation in [false, true] {
            assert!(admission(simulation, &[b' '; 16385][..])
                .unwrap_err()
                .to_string()
                .contains("oversized"));
        }
        assert_eq!(
            page_size("Mach Virtual Memory Statistics: (page size of 16384 bytes)"),
            Some(16384)
        );
        assert_eq!(page_size("missing"), None);
    }

    #[test]
    fn parse_darwin_counters_without_estimating_missing_metrics() {
        let swap = "total = 6144.00M  used = 5288.62M  free = 855.38M  (encrypted)";
        assert_eq!(mib(swap, "total"), Some(6144.));
        assert_eq!(mib(swap, "used"), Some(5288.62));
        assert_eq!(mib("used = 1.50G", "used"), Some(1536.));
        assert_eq!(mib("used = 128K", "used"), Some(0.125));
        assert_eq!(mib("", "used"), None);
        let vm = "Pages free:                9250.\nPages inactive: 554390.\nSwapouts: 0.";
        assert_eq!(pages(vm, "Pages free"), Some(9250));
        assert_eq!(pages(vm, "Pages inactive"), Some(554390));
        assert_eq!(pages(vm, "Swapouts"), Some(0));
        assert_eq!(pages(vm, "Swapins"), None);
        let agx = r#" "PerformanceStatistics" = {"In use system memory (driver)"=0,"Device Utilization %"=4,"In use system memory"=326369280}"#;
        assert_eq!(gpu(agx, "In use system memory"), Some(326369280));
        assert_eq!(gpu(agx, "Device Utilization %"), Some(4));
        assert_eq!(gpu("", "Device Utilization %"), None);
    }

    #[test]
    fn only_critical_pressure_signals_and_code_42_survives_failed_signal() {
        for level in [0, 1, 2] {
            let (sent, code) = check_pressure(level, || panic!("unexpected signal"));
            assert!(!sent);
            assert_eq!(code, ExitCode::SUCCESS);
        }
        for level in [4, 8] {
            for ok in [true, false] {
                let (sent, code) = check_pressure(level, || ok);
                assert_eq!(sent, ok);
                assert_eq!(code, ExitCode::from(42));
            }
        }
    }
}
