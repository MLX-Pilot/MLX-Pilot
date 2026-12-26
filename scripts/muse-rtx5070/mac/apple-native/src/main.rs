//! Isolated Apple Silicon prototype. Every request gets a new K/V cache,
//! including warmup cases. An optional build adds one DFlash2 assistant.
#[cfg(feature = "dflash")]
mod flash;
mod ssd;
use anyhow::{bail, ensure, Context, Result};
use serde::Deserialize;
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::{
    env,
    ffi::{c_char, c_int, c_void, CStr, CString},
    fs::{self, File, OpenOptions},
    io::{self, BufRead, BufReader, Write},
    os::unix::{ffi::OsStrExt, fs::OpenOptionsExt},
    path::{Path, PathBuf},
    ptr::{self, NonNull},
    time::Instant,
};

#[cfg(not(feature = "fixture"))]
const DIMS: [u32; 6] = [202048, 6656, 19968, 32, 52, 2048];
#[cfg(feature = "fixture")]
const DIMS: [u32; 6] = [256, 256, 512, 4, 4, 8];
const VOCAB: u32 = DIMS[0];

#[repr(C)]
struct Plane {
    data: *const u32,
    words: usize,
}

#[repr(C)]
struct Memory {
    active: usize,
    peak: usize,
    cache: usize,
    kv: usize,
    offloaded: usize,
    projections: u32,
    matrices: [u32; 5],
}

extern "C" {
    fn muse_open(files: *const *const c_char, n: usize, fuse: c_int, disk: c_int) -> *mut c_void;
    fn muse_start(model: *mut c_void, capacity: c_int) -> c_int;
    #[cfg(not(feature = "dflash"))]
    fn muse_step(
        model: *mut c_void,
        ids: *const u32,
        n: c_int,
        raw: *const Plane,
        out: *mut u32,
    ) -> c_int;
    fn muse_memory(model: *const c_void) -> Memory;
    fn muse_error() -> *const c_char;
    fn muse_close(model: *mut c_void);
}

struct Model {
    handle: NonNull<c_void>,
    disk: Option<ssd::Disk>,
    read_bytes: usize,
}

impl Drop for Model {
    fn drop(&mut self) {
        // SAFETY: created uniquely by muse_open and never cloned.
        unsafe { muse_close(self.handle.as_ptr()) }
    }
}

fn native_error() -> anyhow::Error {
    // SAFETY: thread-local, NUL-terminated, copied before any other ABI call.
    let text = unsafe { CStr::from_ptr(muse_error()) }.to_string_lossy();
    anyhow::anyhow!("{text}")
}

fn check_config(cfg: &Value) -> Result<()> {
    let c = cfg.get("text_config").unwrap_or(cfg);
    ensure!(
        cfg["model_type"] == "muse_glimmer" && cfg["quantization"]["mode"] == "affine",
        "expected a Muse Glimmer affine model"
    );
    for (key, expected) in [
        "vocab_size",
        "hidden_size",
        "intermediate_size",
        "num_attention_heads",
        "num_hidden_layers",
        "sliding_window",
    ]
    .into_iter()
    .zip(DIMS)
    {
        ensure!(c[key] == expected, "unsupported {key}");
    }
    ensure!(
        c["num_key_value_heads"] == 2
            && c["head_dim"] == 128
            && c["hidden_activation"] == "silu"
            && c["tie_word_embeddings"] == false,
        "unsupported attention, activation or output"
    );
    for (key, expected) in [
        ("qk_scale_factor", 3.87),
        ("rms_norm_eps", 1e-5),
        ("post_norm_eps", 1e-8),
        ("final_logit_softcapping", 20.0),
        ("output_multiplier", 0.19611613513818404),
    ] {
        ensure!(
            c[key]
                .as_f64()
                .is_some_and(|v| (v - expected).abs() < 1e-12),
            "unsupported {key}"
        );
    }
    ensure!(
        c["rope_parameters"]["rope_theta"]
            .as_f64()
            .or_else(|| c["rope_theta"].as_f64())
            == Some(500000.0),
        "unsupported RoPE frequency"
    );
    for i in 0..DIMS[4] as usize {
        let (kind, theta) = if i % 4 == 3 {
            ("full_attention", 0.)
        } else {
            ("sliding_attention", 500000.)
        };
        ensure!(
            c["layer_types"][i] == kind && c["layer_rope_theta"][i].as_f64() == Some(theta),
            "unsupported layer pattern"
        );
    }
    Ok(())
}

impl Model {
    fn open(path: &Path, fuse: bool, on_disk: bool) -> Result<Self> {
        check_config(&serde_json::from_slice(&fs::read(
            path.join("config.json"),
        )?)?)?;
        let mut files = Vec::new();
        for entry in fs::read_dir(path)? {
            let file = entry?.path();
            if file.extension().is_some_and(|e| e == "safetensors") {
                files.push(file);
            }
        }
        ensure!(!files.is_empty(), "missing safetensors shards");
        files.sort();
        let disk = if on_disk {
            Some(ssd::Disk::open(&files)?)
        } else {
            None
        };
        let paths: Vec<_> = files
            .iter()
            .map(|p| CString::new(p.as_os_str().as_bytes()))
            .collect::<std::result::Result<_, _>>()?;
        let ptrs: Vec<_> = paths.iter().map(|s| s.as_ptr()).collect();
        // SAFETY: the pointer vector and owned C strings outlive the synchronous call.
        let ptr = unsafe { muse_open(ptrs.as_ptr(), ptrs.len(), fuse.into(), on_disk.into()) };
        let handle = NonNull::new(ptr).ok_or_else(native_error)?;
        Ok(Self {
            handle,
            disk,
            read_bytes: 0,
        })
    }

    fn memory(&self) -> Memory {
        // SAFETY: immutable read of a live handle on its owner thread.
        unsafe { muse_memory(self.handle.as_ptr()) }
    }

    fn start(&mut self, capacity: usize) -> Result<()> {
        self.read_bytes = 0;
        // SAFETY: job validation restricts capacity to 4096 and we own the handle.
        if unsafe { muse_start(self.handle.as_ptr(), capacity as c_int) } != 0 {
            return Err(native_error());
        }
        Ok(())
    }

    #[cfg(not(feature = "dflash"))]
    fn step(&mut self, ids: &[u32], prediction: Option<&mut u32>) -> Result<()> {
        let gathered = self.disk.as_ref().map(|d| d.gather(ids)).transpose()?;
        if let Some(rows) = &gathered {
            self.read_bytes += rows.bytes();
        }
        let planes = gathered.as_ref().map(ssd::Rows::descriptors);
        let raw = planes.as_ref().map_or(ptr::null(), |p| p.as_ptr());
        let out = prediction.map_or(ptr::null_mut(), ptr::from_mut);
        // SAFETY: C++ copies all host rows and IDs into MLX-owned arrays before
        // returning. Optional output is a valid exclusive pointer or null.
        let rc = unsafe {
            muse_step(
                self.handle.as_ptr(),
                ids.as_ptr(),
                ids.len() as c_int,
                raw,
                out,
            )
        };
        if rc != 0 {
            return Err(native_error());
        }
        Ok(())
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Job {
    #[serde(default)]
    id: String,
    input_ids: Vec<u32>,
    max_tokens: usize,
    #[serde(default = "default_eos")]
    eos: Vec<u32>,
    expected_ids: Option<Vec<u32>>,
}

fn default_eos() -> Vec<u32> {
    if cfg!(feature = "fixture") {
        vec![]
    } else {
        vec![200001, 200008]
    }
}

impl Job {
    fn check(&self) -> Result<()> {
        ensure!(
            !self.input_ids.is_empty()
                && self.max_tokens > 0
                && self.input_ids.len().saturating_add(self.max_tokens) <= 4096,
            "context overflow or empty job"
        );
        ensure!(
            self.input_ids.iter().chain(&self.eos).all(|x| *x < VOCAB),
            "invalid token ID"
        );
        ensure!(
            self.id.len() <= 128
                && self
                    .id
                    .bytes()
                    .all(|x| x.is_ascii_alphanumeric() || b"._-".contains(&x)),
            "invalid job identifier"
        );
        if let Some(reference) = &self.expected_ids {
            ensure!(
                !reference.is_empty()
                    && reference.len() <= self.max_tokens
                    && reference.iter().all(|x| *x < VOCAB),
                "invalid reference"
            );
        }
        Ok(())
    }
}

struct Options {
    #[cfg(feature = "dflash")]
    flash: flash::Params,
    model: PathBuf,
    io: Option<(PathBuf, PathBuf)>,
    fuse: bool,
    disk: bool,
    batch: usize,
    emit_ids: bool,
}

impl Options {
    fn parse() -> Result<Self> {
        let mut args = env::args_os().skip(1);
        let model = args.next().context("expected model directory")?.into();
        let src = args
            .next()
            .context("expected --stdio or private input and output paths")?;
        let io = if src == "--stdio" {
            None
        } else {
            Some((
                PathBuf::from(src),
                PathBuf::from(args.next().context("missing output path")?),
            ))
        };
        let mut options = Self {
            #[cfg(feature = "dflash")]
            flash: flash::Params::default(),
            model,
            io,
            fuse: false,
            disk: false,
            batch: 256,
            emit_ids: false,
        };
        while let Some(flag) = args.next() {
            match flag.to_str() {
                #[cfg(feature = "dflash")]
                Some(s @ ("--draft" | "--window" | "--p-min")) => {
                    options
                        .flash
                        .set(s, args.next().context("missing DFlash2 option")?)?;
                }
                Some("--fuse") => options.fuse = true,
                Some("--ssd-embed") => options.disk = true,
                Some("--emit-ids") if options.io.is_some() => options.emit_ids = true,
                Some("--batch") => {
                    options.batch = args
                        .next()
                        .and_then(|x| x.to_str()?.parse().ok())
                        .context("bad batch")?;
                    ensure!(
                        (1..=1024).contains(&options.batch),
                        "batch outside 1..=1024"
                    );
                }
                _ => bail!("unknown argument"),
            }
        }
        Ok(options)
    }
}

fn digest(ids: &[u32]) -> String {
    let mut hash = Sha256::new();
    for id in ids {
        hash.update(id.to_le_bytes());
    }
    format!("{:x}", hash.finalize())
}

fn run(
    opts: &Options,
    model: &mut Model,
    #[cfg(feature = "dflash")] draft: &mut flash::Draft,
    job: Job,
    out: &mut dyn Write,
    load_ms: f64,
) -> Result<()> {
    job.check()?;
    let n = job.input_ids.len();
    let start = Instant::now();
    #[cfg(feature = "dflash")]
    draft.reset()?;
    model.start(n + job.max_tokens - 1)?;
    #[cfg(feature = "dflash")]
    let mut decoder = flash::Session::new(model, draft, &opts.flash, &job);
    #[cfg(not(feature = "dflash"))]
    let decoder = &mut *model;
    for chunk in job.input_ids[..n - 1].chunks(opts.batch) {
        decoder.step(chunk, None)?;
    }
    let prefill_ms = start.elapsed().as_secs_f64() * 1000.;
    let mut input = job.input_ids[n - 1];
    let mut ids = Vec::with_capacity(job.max_tokens);
    let mut times = Vec::with_capacity(job.max_tokens);
    let mut reason = "length";
    for _ in 0..job.max_tokens {
        let mut token = 0;
        decoder.step(&[input], Some(&mut token))?;
        times.push(start.elapsed().as_secs_f64() * 1000.);
        ids.push(token);
        if opts.io.is_none() {
            writeln!(out, "{}", json!({"token":token}))?;
            out.flush()?;
        }
        if job.eos.contains(&token) {
            reason = "stop";
            break;
        }
        input = token;
    }
    let total = *times.last().unwrap();
    let ttft = times[0];
    #[cfg(feature = "dflash")]
    let metrics = decoder.finish()?;
    let m = model.memory();
    let mut row = json!({
        "done": true, "id": job.id, "input_sha256":digest(&job.input_ids), "output_sha256":digest(&ids),
        "batch":opts.batch,"fuse":opts.fuse, "ssd_embed":opts.disk, "load_ms":load_ms,
        "finish":reason, "tokens":ids.len(), "prompt_tokens":n,
        "ttft_ms":ttft, "total_ms":total, "prefill_ms":prefill_ms,
        "prefill":n as f64 * 1000. / ttft, "e2e":ids.len() as f64 * 1000. / total,
        "decode":(ids.len()>1).then(|| (ids.len()-1) as f64 * 1000. / (total-ttft)),
        "active_bytes":m.active, "peak_bytes":m.peak, "cache_bytes":m.cache,
        "kv_bytes":m.kv, "offloaded_bytes":m.offloaded, "requested_bytes":model.read_bytes,
        "projections_per_decode":m.projections,
        "affine_matrices":{"2":m.matrices[2],"3":m.matrices[3],"4":m.matrices[4]}
    });
    #[cfg(feature = "dflash")]
    row.as_object_mut().unwrap().extend(metrics);
    if let Some(reference) = &job.expected_ids {
        let common = reference
            .iter()
            .zip(&ids)
            .take_while(|(a, b)| a == b)
            .count();
        row["common_prefix"] = json!(common);
        row["exact"] = json!(reference == &ids);
    }
    if opts.emit_ids {
        row["output_ids"] = json!(ids);
        row["token_ms"] = json!(times);
    }
    writeln!(out, "{row}")?;
    out.flush()?;
    Ok(())
}

const MAX_JOB_BYTES: usize = 256 * 1024;

fn read_job_line(input: &mut impl BufRead, line: &mut String) -> Result<bool> {
    line.clear();
    // Read one extra byte to distinguish a complete line at the limit from
    // a longer line. Keep the original limit inclusive of the newline.
    let mut limited = io::Read::take(input, (MAX_JOB_BYTES + 1) as u64);
    let n = limited.read_line(line)?;
    ensure!(n <= MAX_JOB_BYTES, "oversized input");
    Ok(n > 0)
}

fn main() -> Result<()> {
    let opts = Options::parse()?;
    let (mut input, mut out): (Box<dyn BufRead>, Box<dyn Write>) = match &opts.io {
        Some((src, dst)) => (
            Box::new(BufReader::new(File::open(src)?)),
            Box::new(
                OpenOptions::new()
                    .write(true)
                    .create_new(true)
                    .mode(0o600)
                    .open(dst)?,
            ),
        ),
        None => (Box::new(io::stdin().lock()), Box::new(io::stdout().lock())),
    };
    let start = Instant::now();
    // Open first, drop last, so both process-local memory budgets unwind in order.
    #[cfg(feature = "dflash")]
    let mut draft = flash::Draft::open(&opts.flash)?;
    let mut model = Model::open(&opts.model, opts.fuse, opts.disk)?;
    let load_ms = start.elapsed().as_secs_f64() * 1000.;
    if opts.io.is_none() {
        let m = model.memory();
        writeln!(
            out,
            "{}",
            json!({"ready":true,"load_ms":load_ms,"active_bytes":m.active})
        )?;
        out.flush()?;
    }
    let mut line = String::new();
    while read_job_line(&mut input, &mut line)? {
        let job: Job =
            serde_json::from_str(&line).map_err(|_| anyhow::anyhow!("malformed private job"))?;
        run(
            &opts,
            &mut model,
            #[cfg(feature = "dflash")]
            &mut draft,
            job,
            &mut out,
            load_ms,
        )?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bounded_input_preserves_framing() -> Result<()> {
        let mut line = String::new();
        let mut data = vec![b' '; MAX_JOB_BYTES - 1];
        data.extend_from_slice(b"\n{}\n[]");
        let mut input = data.as_slice();
        assert!(read_job_line(&mut input, &mut line)?);
        assert_eq!(line.len(), MAX_JOB_BYTES);
        assert!(read_job_line(&mut input, &mut line)?);
        assert_eq!(line, "{}\n");
        assert!(read_job_line(&mut input, &mut line)?);
        assert_eq!(line, "[]");
        assert!(!read_job_line(&mut input, &mut line)?);

        let oversized = vec![b'x'; 2 * MAX_JOB_BYTES];
        let mut input = oversized.as_slice();
        assert!(read_job_line(&mut input, &mut line).is_err());
        assert_eq!(input.len(), MAX_JOB_BYTES - 1);
        Ok(())
    }

    #[test]
    fn token_limits() -> Result<()> {
        let mut job: Job =
            serde_json::from_value(json!({"id":"sample","input_ids":[0], "max_tokens":4095}))?;
        job.check()?;
        job.max_tokens = usize::MAX;
        assert!(job.check().is_err());
        job.max_tokens = 1;
        job.input_ids = vec![];
        assert!(job.check().is_err());
        job.input_ids = vec![VOCAB];
        assert!(job.check().is_err());
        job.input_ids = vec![VOCAB - 1];
        job.eos = vec![VOCAB];
        assert!(job.check().is_err());
        Ok(())
    }

    #[test]
    fn fixed_width_little_endian() {
        assert_eq!(
            digest(&[1, 256]),
            format!("{:x}", Sha256::digest([1, 0, 0, 0, 0, 1, 0, 0]))
        );
    }
}
