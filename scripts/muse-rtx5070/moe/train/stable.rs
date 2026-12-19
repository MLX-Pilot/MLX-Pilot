//! Preserve training energy while selecting shrinkage for post-FFN gains from distill.rs.
use std::{
    env,
    fs::{self, File},
    io::{self, Read, Write},
    path::{Path, PathBuf},
    thread,
    time::Instant,
};

const H: usize = 6656;
const L: usize = 52;
const FIT: usize = 3584;
const DEV: usize = 512;
const TEST: usize = 1024;

#[derive(Default, Clone, Copy)]
struct Moments {
    tt: f64,
    ss: f64,
    sd: f64,
    dd: f64,
}
impl Moments {
    #[inline]
    fn observe(&mut self, teacher: f32, student: f32) {
        let (t, s) = (teacher as f64, student as f64);
        let d = t - s;
        self.tt += t * t;
        self.ss += s * s;
        self.sd += s * d;
        self.dd += d * d;
    }
}

struct PairedFile {
    t: File,
    s: File,
}
impl PairedFile {
    fn open(t: &Path, s: &Path, split: &str, i: usize, n: usize) -> io::Result<Self> {
        let load = |path: &Path| -> io::Result<File> {
            let full = path.join(split).join(format!("z-{i}.bin"));
            let f = File::open(&full)?;
            if f.metadata()?.len() != (n * H * 4) as u64 {
                return Err(io::Error::new(
                    io::ErrorKind::InvalidData,
                    format!("Length mismatch {}", full.display()),
                ));
            }
            Ok(f)
        };
        Ok(Self {
            t: load(t)?,
            s: load(s)?,
        })
    }
    fn read(&mut self, n: usize) -> io::Result<Vec<Moments>> {
        const ROWS: usize = 32;
        assert!(n.is_multiple_of(ROWS));
        let mut totals = vec![Moments::default(); H];
        let mut a = vec![0u8; H * ROWS * 4];
        let mut b = a.clone();
        for _ in 0..n / ROWS {
            self.t.read_exact(&mut a)?;
            self.s.read_exact(&mut b)?;
            for (t, s) in a
                .as_chunks::<4>()
                .0
                .as_chunks::<H>()
                .0
                .iter()
                .zip(b.as_chunks::<4>().0.as_chunks::<H>().0)
            {
                for j in 0..H {
                    totals[j].observe(f32::from_le_bytes(t[j]), f32::from_le_bytes(s[j]));
                }
            }
        }
        if !totals.iter().all(|m| m.ss.is_finite() && m.tt.is_finite())
            || !totals.iter().any(|m| m.tt > 0.)
        {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                "Non-finite activations or empty target",
            ));
        }
        Ok(totals)
    }
}

#[derive(Default, Copy, Clone)]
struct Metrics {
    tt: f64,
    pre: f64,
    post: f64,
}
impl Metrics {
    fn merge(&mut self, m: &Self) {
        self.tt += m.tt;
        self.pre += m.pre;
        self.post += m.post;
    }
    fn measure(s: &[Moments], gain: &[f32]) -> Self {
        assert_eq!(s.len(), gain.len());
        let mut v = Self::default();
        for (m, g) in s.iter().zip(gain) {
            let delta = *g as f64 - 1.;
            v.tt += m.tt;
            v.pre += m.dd;
            v.post += (m.dd + delta * (delta * m.ss - 2. * m.sd)).max(0.);
        }
        assert!(v.tt > 0. && v.tt.is_finite() && v.post.is_finite());
        v
    }
    fn rel_before(self) -> f64 {
        (self.pre / self.tt).sqrt()
    }
    fn rel_after(self) -> f64 {
        (self.post / self.tt).sqrt()
    }
    fn reduction(self) -> f64 {
        if self.pre > 0. {
            1. - self.post / self.pre
        } else {
            0.
        }
    }
}

struct Adjustment {
    scale: f64,
    alpha: f64,
    ratio: f64,
    gain: Vec<f32>,
    dev: Metrics,
}
fn solve(fit: &[Moments], dev: &[Moments], raw: &[f32]) -> Adjustment {
    assert_eq!(fit.len(), dev.len());
    assert_eq!(fit.len(), raw.len());
    assert!(raw.iter().all(|g| (0.8..=1.2).contains(g)));
    let prior = vec![1.; fit.len()];
    let mut best = Adjustment {
        scale: 1.,
        alpha: 0.,
        ratio: 1.,
        dev: Metrics::measure(dev, &prior),
        gain: prior,
    };
    let energy = fit.iter().map(|m| m.ss).sum::<f64>();
    if energy == 0. {
        return best;
    }
    for alpha in [0.25, 0.5, 1.] {
        let blended = |g: f32| 1. + alpha * (g as f64 - 1.);
        let projected = fit
            .iter()
            .zip(raw)
            .map(|(m, &g)| m.ss * blended(g).powi(2))
            .sum::<f64>();
        let scale = (energy / projected).sqrt();
        let gain: Vec<_> = raw.iter().map(|&g| (scale * blended(g)) as f32).collect();
        let ratio = fit
            .iter()
            .zip(&gain)
            .map(|(m, &g)| m.ss * (g as f64).powi(2))
            .sum::<f64>()
            / energy;
        assert!((ratio - 1.).abs() < 1e-6);
        let metrics = Metrics::measure(dev, &gain);
        if metrics.post < best.dev.post {
            best = Adjustment {
                scale,
                alpha,
                ratio,
                gain,
                dev: metrics,
            };
        }
    }
    best
}

struct Record {
    layer: usize,
    adjustment: Adjustment,
    fit: Metrics,
    test: Metrics,
}
fn run(i: usize, teacher: &Path, student: &Path, initial: &Path, out: &Path) -> io::Result<Record> {
    let mut train = PairedFile::open(teacher, student, "train", i, FIT + DEV)?;
    let fit = train.read(FIT)?;
    let dev = train.read(DEV)?;
    let raw = fs::read(initial.join(format!("gain-{i}.bin")))?;
    assert_eq!(raw.len(), H * 4);
    let gains: Vec<_> = raw
        .as_chunks::<4>()
        .0
        .iter()
        .map(|v| f32::from_le_bytes(*v))
        .collect();
    let adjustment = solve(&fit, &dev, &gains);
    let path = out.join(format!("gain-{i}.bin"));
    let bytes: Vec<_> = adjustment
        .gain
        .iter()
        .flat_map(|v| v.to_le_bytes())
        .collect();
    fs::write(&path, &bytes)?;
    let saved = fs::read(&path)?;
    assert_eq!(saved.len(), H * 4);
    let gain: Vec<_> = saved
        .as_chunks::<4>()
        .0
        .iter()
        .map(|v| f32::from_le_bytes(*v))
        .collect();
    assert_eq!(gain, adjustment.gain);
    assert!(gain.iter().all(|v| (0.6666..=1.5001).contains(v)));

    // The test split cannot affect either the coefficients or the choice of shrinkage.
    let test = PairedFile::open(teacher, student, "test", i, TEST)?.read(TEST)?;
    Ok(Record {
        layer: i,
        fit: Metrics::measure(&fit, &gain),
        test: Metrics::measure(&test, &gain),
        adjustment,
    })
}

fn main() -> io::Result<()> {
    let args: Vec<_> = env::args_os().collect();
    assert_eq!(
        args.len(),
        5,
        "stable.exe <teacher-dir> <student-dir> <initial-dir> <output-dir>"
    );
    let teacher = Path::new(&args[1]);
    let student = Path::new(&args[2]);
    let initial = Path::new(&args[3]);
    let out = PathBuf::from(&args[4]);
    assert!(!out.exists(), "output already exists");
    let staging = out.with_extension(format!("working-{}", std::process::id()));
    fs::create_dir(&staging)?;
    let now = Instant::now();
    let mut rows = thread::scope(|scope| -> io::Result<Vec<Record>> {
        let jobs: Vec<_> = (0..3)
            .map(|tid| {
                let staging = &staging;
                scope.spawn(move || {
                    (tid..L)
                        .step_by(3)
                        .map(|i| {
                            let row = run(i, teacher, student, initial, staging)?;
                            println!(
                                "{:.2}s layer {i} dev {:.6} -> {:.6}",
                                now.elapsed().as_secs_f64(),
                                row.adjustment.dev.rel_before(),
                                row.adjustment.dev.rel_after()
                            );
                            Ok(row)
                        })
                        .collect::<io::Result<Vec<_>>>()
                })
            })
            .collect();
        let mut rows = vec![];
        for h in jobs {
            rows.extend(h.join().unwrap()?);
        }
        Ok(rows)
    })?;
    rows.sort_unstable_by_key(|r| r.layer);
    assert_eq!(rows.len(), L);
    let mut local = File::create(staging.join("metrics.csv"))?;
    let mut global = File::create(staging.join("summary.csv"))?;
    let mut totals = [Metrics::default(); 3];
    writeln!(
        local,
        "layer,scale,alpha,energy_ratio,gain_min,gain_max,gain_mean,fit_l2_before,fit_l2_after,dev_l2_before,dev_l2_after,test_l2_before,test_l2_after,test_sse_reduction"
    )?;
    for (i, r) in rows.iter().enumerate() {
        assert_eq!(i, r.layer);
        let a = &r.adjustment;
        for (t, m) in totals.iter_mut().zip([r.fit, a.dev, r.test]) {
            t.merge(&m);
        }
        let lo = a.gain.iter().copied().fold(f32::INFINITY, f32::min);
        let hi = a.gain.iter().copied().fold(f32::NEG_INFINITY, f32::max);
        let mean = a.gain.iter().map(|&v| v as f64).sum::<f64>() / H as f64;
        writeln!(
            local,
            "{i},{},{},{:.10},{lo:.8},{hi:.8},{mean:.8},{:.9},{:.9},{:.9},{:.9},{:.9},{:.9},{:.9}",
            a.scale,
            a.alpha,
            a.ratio,
            r.fit.rel_before(),
            r.fit.rel_after(),
            a.dev.rel_before(),
            a.dev.rel_after(),
            r.test.rel_before(),
            r.test.rel_after(),
            r.test.reduction()
        )?;
    }
    writeln!(
        global,
        "split,relative_l2_before,relative_l2_after,sse_reduction"
    )?;
    for (split, m) in ["fit", "dev", "test"].into_iter().zip(totals) {
        writeln!(
            global,
            "{split},{:.10},{:.10},{:.10}",
            m.rel_before(),
            m.rel_after(),
            m.reduction()
        )?;
        println!(
            "{split}: frozen-input L2 {:.6} -> {:.6} SSE change {:.4}%",
            m.rel_before(),
            m.rel_after(),
            -100. * m.reduction()
        );
    }
    drop((local, global));
    fs::rename(&staging, &out)?;
    println!(
        "{} layers adjusted, {:.1}s",
        rows.iter().filter(|r| r.adjustment.alpha > 0.).count(),
        now.elapsed().as_secs_f64()
    );
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    fn example(t: [f32; 2], s: [f32; 2]) -> Vec<Moments> {
        t.into_iter()
            .zip(s)
            .map(|(a, b)| {
                let mut m = Moments::default();
                m.observe(a, b);
                m
            })
            .collect()
    }
    #[test]
    fn uniform_attenuation_removed() {
        let s = example([0.85, 1.7], [1., 2.]);
        let a = solve(&s, &s, &[0.85, 0.85]);
        assert_eq!(a.gain, [1., 1.]);
        assert_eq!(a.alpha, 0.);
    }
    #[test]
    fn preserves_weighted_energy() {
        let m = example([0.8, 2.4], [1., 2.]);
        let a = solve(&m, &m, &[0.8, 1.2]);
        assert_eq!(a.alpha, 1.);
        let ss = (a.gain[0] as f64).powi(2) + 4. * (a.gain[1] as f64).powi(2);
        assert!((ss - 5.).abs() < 1e-6);
    }
    #[test]
    fn validation_can_blend_or_reject() {
        let m = example([0.8, 1.2], [1., 1.]);
        for (t, alpha) in [([0.9, 1.1], 0.5), ([0.95, 1.05], 0.25), ([1.2, 0.8], 0.)] {
            let d = example(t, [1., 1.]);
            let a = solve(&m, &d, &[0.8, 1.2]);
            assert_eq!(a.alpha, alpha);
        }
    }
    #[test]
    fn zero_energy_is_identity() {
        let m = example([1., 1.], [0., 0.]);
        assert_eq!(solve(&m, &m, &[0.8, 1.2]).gain, [1., 1.]);
    }
}
