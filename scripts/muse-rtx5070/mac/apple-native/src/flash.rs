//! Rust owns the confidence cutoff, greedy verification and streaming.
//! The ABI passes only token IDs, borrowed embedding planes and scalars.
use super::*;
use std::{collections::VecDeque, ffi::OsString, io::Read};

const MASK: u32 = if cfg!(feature = "fixture") {
    238
} else {
    201818
};
const MAX_WINDOW: usize = if cfg!(feature = "fixture") { 7 } else { 15 };
const CONFIG_SHA: &str = "95cc5118840ab82671bce4f68b05d670b27794a1c7eedc4fdfe15e39a404f92c";
const SOURCE_SHA: &str = "8efd4ed1bdafd9f0b606a58a5c6d7fe36ae56cc0b64989140a0c5f1a8cbeecfa";

extern "C" {
    fn flash_open(weights: *const c_char) -> *mut c_void;
    fn flash_close(flash: *mut c_void);
    fn flash_reset(flash: *mut c_void) -> c_int;
    fn flash_target(
        flash: *mut c_void,
        model: *mut c_void,
        ids: *const u32,
        n: c_int,
        raw: *const Plane,
        verify: c_int,
        out: *mut u32,
    ) -> c_int;
    fn flash_propose(
        flash: *mut c_void,
        model: *mut c_void,
        ids: *const u32,
        n: c_int,
        raw: *const Plane,
        guesses: *mut u32,
        confidence: *mut f32,
        kv_bytes: *mut usize,
    ) -> c_int;
    fn flash_commit(flash: *mut c_void, model: *mut c_void, keep: c_int) -> c_int;
}

pub struct Params {
    path: Option<PathBuf>,
    window: usize,
    threshold: f64,
}

impl Default for Params {
    fn default() -> Self {
        Self {
            path: None,
            window: 7,
            threshold: 0.4,
        }
    }
}

impl Params {
    pub fn set(&mut self, name: &str, arg: OsString) -> Result<()> {
        match name {
            "--draft" => self.path = Some(arg.into()),
            "--window" => {
                self.window = arg.to_str().context("bad window")?.parse()?;
                ensure!(
                    (1..=MAX_WINDOW).contains(&self.window),
                    "unsupported window"
                );
            }
            "--p-min" => {
                self.threshold = arg.to_str().context("bad p-min")?.parse()?;
                ensure!((0.0..=1.0).contains(&self.threshold), "invalid p-min");
            }
            _ => bail!("unknown flag"),
        }
        Ok(())
    }
}

fn check(rc: c_int) -> Result<()> {
    if rc != 0 {
        return Err(native_error());
    }
    Ok(())
}

pub struct Draft(NonNull<c_void>);

impl Draft {
    pub fn open(config: &Params) -> Result<Self> {
        let root = config.path.as_ref().context("--draft is required")?;
        let path = root.join("model.safetensors");
        if !cfg!(feature = "fixture") {
            let bytes = fs::read(root.join("config.json"))?;
            ensure!(
                format!("{:x}", Sha256::digest(bytes)) == CONFIG_SHA,
                "wrong assistant configuration"
            );
            let meta: Value = serde_json::from_slice(&fs::read(root.join("pack.json"))?)?;
            ensure!(
                meta["input_sha256"] == SOURCE_SHA
                    && meta["group_size"] == 64
                    && meta["affine_bits"] == 4
                    && meta["projections"] == 47,
                "wrong assistant pack"
            );
            let mut f = File::open(&path)?;
            let mut buf = vec![0; 256 * 1024];
            let mut sha = Sha256::new();
            loop {
                let n = f.read(&mut buf)?;
                if n == 0 {
                    break;
                }
                sha.update(&buf[..n]);
            }
            ensure!(
                meta["output_sha256"] == format!("{:x}", sha.finalize()),
                "damaged assistant"
            );
        }
        let path = CString::new(path.as_os_str().as_bytes())?;
        // SAFETY: a borrowed C string outlives the call.
        let draft = unsafe { flash_open(path.as_ptr()) };
        Ok(Self(NonNull::new(draft).ok_or_else(native_error)?))
    }

    pub fn reset(&mut self) -> Result<()> {
        // SAFETY: exclusively borrowed, live assistant handle.
        check(unsafe { flash_reset(self.0.as_ptr()) })
    }
}

impl Drop for Draft {
    fn drop(&mut self) {
        // SAFETY: owned by this thread, dropped exactly once.
        unsafe { flash_close(self.0.as_ptr()) }
    }
}

fn prefix(confidence: &[f32], threshold: f64) -> Result<usize> {
    ensure!(
        confidence.iter().all(|x| (0.0..=1.0).contains(x)),
        "invalid draft probabilities"
    );
    Ok(confidence
        .iter()
        .take_while(|&&p| f64::from(p) >= threshold)
        .count())
}

// Never accept EOS as an ordinary match. The first mismatch or the extra
// position after a full match always comes from the teacher, including EOS.
fn accepted(guesses: &[u32], winners: &[u32], eos: &[u32]) -> usize {
    guesses
        .iter()
        .zip(winners)
        .take_while(|(guess, actual)| guess == actual && !eos.contains(actual))
        .count()
}

pub struct Session<'a> {
    model: &'a mut Model,
    draft: &'a mut Draft,
    config: &'a Params,
    job: &'a Job,
    queue: VecDeque<u32>,
    emitted: usize,
    proposed: usize,
    submitted: usize,
    matched: usize,
    verified: usize,
    kv_bytes: usize,
    draft_ms: f64,
    verify_ms: f64,
    fingerprint: Sha256,
}

impl<'a> Session<'a> {
    pub fn new(
        model: &'a mut Model,
        draft: &'a mut Draft,
        config: &'a Params,
        job: &'a Job,
    ) -> Self {
        Self {
            model,
            draft,
            config,
            job,
            queue: VecDeque::new(),
            emitted: 0,
            proposed: 0,
            submitted: 0,
            matched: 0,
            verified: 0,
            kv_bytes: 0,
            draft_ms: 0.,
            verify_ms: 0.,
            fingerprint: Sha256::new(),
        }
    }

    fn gather(&mut self, ids: &[u32]) -> Result<Option<ssd::Rows>> {
        let rows = self
            .model
            .disk
            .as_ref()
            .map(|d| d.gather(ids))
            .transpose()?;
        if let Some(rows) = &rows {
            self.model.read_bytes += rows.bytes();
        }
        Ok(rows)
    }

    fn target(&mut self, ids: &[u32], verify: bool, out: Option<&mut [u32]>) -> Result<()> {
        ensure!(
            out.as_ref().is_none_or(|o| o.len() == ids.len()),
            "wrong winner count"
        );
        let rows = self.gather(ids)?;
        let planes = rows.as_ref().map(ssd::Rows::descriptors);
        let raw = planes.as_ref().map_or(ptr::null(), |p| p.as_ptr());
        let dest = out.map_or(ptr::null_mut(), |o| o.as_mut_ptr());
        // SAFETY: IDs, optional embedding rows and output all remain valid until
        // the call returns. C++ copies input data into MLX-owned buffers.
        check(unsafe {
            flash_target(
                self.draft.0.as_ptr(),
                self.model.handle.as_ptr(),
                ids.as_ptr(),
                ids.len() as c_int,
                raw,
                verify.into(),
                dest,
            )
        })
    }

    fn propose(&mut self, anchor: u32, count: usize) -> Result<Vec<u32>> {
        if count == 0 {
            return Ok(Vec::new());
        }
        let start = Instant::now();
        let mut ids = vec![MASK; count + 1];
        ids[0] = anchor;
        let rows = self.gather(&ids)?;
        let planes = rows.as_ref().map(ssd::Rows::descriptors);
        let raw = planes.as_ref().map_or(ptr::null(), |p| p.as_ptr());
        let mut guesses = vec![0; count];
        let mut confidence = vec![0.; count];
        // SAFETY: the two exclusive output arrays have exactly n-1 elements.
        // All buffers and both unique model handles outlive this call.
        check(unsafe {
            flash_propose(
                self.draft.0.as_ptr(),
                self.model.handle.as_ptr(),
                ids.as_ptr(),
                ids.len() as c_int,
                raw,
                guesses.as_mut_ptr(),
                confidence.as_mut_ptr(),
                &mut self.kv_bytes,
            )
        })?;
        ensure!(guesses.iter().all(|&x| x < VOCAB), "invalid proposal");
        self.fingerprint.update((count as u32).to_le_bytes());
        for &id in &guesses {
            self.fingerprint.update(id.to_le_bytes());
        }
        self.proposed += count;
        guesses.truncate(prefix(&confidence, self.config.threshold)?);
        self.submitted += guesses.len();
        self.draft_ms += start.elapsed().as_secs_f64() * 1000.;
        Ok(guesses)
    }

    fn verify(&mut self, anchor: u32) -> Result<()> {
        // Reserve the final slot for a teacher token, even for a full match.
        let count = self
            .config
            .window
            .min(self.job.max_tokens - self.emitted - 1);
        let guesses = self.propose(anchor, count)?;
        let start = Instant::now();
        let mut ids = vec![anchor];
        ids.extend(&guesses);
        let mut winners = vec![0; ids.len()];
        self.target(&ids, true, Some(&mut winners))?;
        ensure!(winners.iter().all(|&x| x < VOCAB), "invalid teacher ID");
        let matches = accepted(&guesses, &winners, &self.job.eos);
        let keep = matches + 1;
        // SAFETY: both handles are live, keep is within the pending trial.
        check(unsafe {
            flash_commit(
                self.draft.0.as_ptr(),
                self.model.handle.as_ptr(),
                keep as c_int,
            )
        })?;
        self.verified += 1;
        self.matched += matches;
        self.queue.extend(&winners[..keep]);
        self.verify_ms += start.elapsed().as_secs_f64() * 1000.;
        Ok(())
    }

    pub fn step(&mut self, ids: &[u32], output: Option<&mut u32>) -> Result<()> {
        let Some(out) = output else {
            return self.target(ids, false, None);
        };
        ensure!(
            ids.len() == 1 && self.emitted < self.job.max_tokens,
            "bad decoder step"
        );
        if self.emitted == 0 {
            self.target(ids, false, Some(std::slice::from_mut(out)))?;
            ensure!(*out < VOCAB, "bad anchor");
        } else {
            if self.queue.is_empty() {
                self.verify(ids[0])?;
            }
            *out = self.queue.pop_front().context("missing teacher token")?;
        }
        self.emitted += 1;
        Ok(())
    }

    pub fn finish(self) -> Result<serde_json::Map<String, Value>> {
        ensure!(
            self.queue.is_empty() && self.emitted == 1 + self.matched + self.verified,
            "inconsistent verified token count"
        );
        let fields = json!({
            "window":self.config.window, "p_min":self.config.threshold,
            "draft_n_raw":self.proposed, "draft_n": self.submitted,
            "draft_n_accepted":self.matched, "draft_kv_bytes":self.kv_bytes,
            "n_verifications":self.verified, "draft_ms":self.draft_ms, "verify_ms":self.verify_ms,
            "draft_sha256":format!("{:x}", self.fingerprint.finalize())
        });
        Ok(fields.as_object().unwrap().clone())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn conditional_cutoff() {
        assert_eq!(prefix(&[0.4, 0.2, 0.9], 0.4).unwrap(), 1);
        assert_eq!(prefix(&[0., 1.], 0.).unwrap(), 2);
        assert!(prefix(&[f32::NAN], 0.).is_err());
        let mut opts = Params::default();
        for (flag, value) in [
            ("--p-min", "NaN"),
            ("--p-min", "1.1"),
            ("--window", "0"),
            ("--window", "16"),
        ] {
            assert!(opts.set(flag, value.into()).is_err());
        }
    }

    #[test]
    fn no_unverified_token() {
        assert_eq!(accepted(&[], &[77], &[]), 0);
        assert_eq!(accepted(&[1, 2], &[3, 2, 4], &[]), 0);
        assert_eq!(accepted(&[1, 2], &[1, 3, 4], &[]), 1);
        assert_eq!(accepted(&[1, 2], &[1, 2, 4], &[]), 2);
        assert_eq!(accepted(&[1, 2], &[1, 2, 4], &[2]), 1);
        assert_eq!(accepted(&[1, 2], &[1, 2, 4], &[1]), 0);
    }

    #[cfg(all(feature = "fixture", feature = "normalized"))]
    #[test]
    fn metal_normalized_anchor_and_verification_rows() -> Result<()> {
        extern "C" {
            fn flash_choice_test() -> c_int;
        }
        // SAFETY: no borrowed buffers or handles. C++ catches all errors.
        check(unsafe { flash_choice_test() })
    }

    #[cfg(feature = "fixture")]
    #[test]
    fn metal_rollback_crossing_2048() -> Result<()> {
        extern "C" {
            fn flash_kv_test() -> c_int;
        }
        // SAFETY: no external handles. Test owns all arrays and catches errors.
        check(unsafe { flash_kv_test() })
    }
}
