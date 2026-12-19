// Distill a 13-way linear gate from dense Muse ffn_norm and SwiGLU block energy.
use std::{
    array, env, fs,
    io::{self, Write},
    path::{Path, PathBuf},
    thread,
    time::Instant,
};

const L: usize = 52;
const H: usize = 6656;
const E: usize = 13;
const B: usize = 78;
const G: usize = B / E;
const FIT: usize = 3584;
const DEV: usize = 512;
const TEST: usize = 1024;
type Score = [f32; E];
type Energy = [f32; B];
type Perm = [usize; B];

fn load(path: &Path, len: usize) -> Vec<f32> {
    assert_eq!(
        fs::metadata(path).unwrap().len(),
        (len * 4) as u64,
        "unexpected size for {}",
        path.display()
    );
    let bytes = fs::read(path).unwrap();
    let v: Vec<_> = bytes
        .as_chunks::<4>()
        .0
        .iter()
        .map(|a| f32::from_le_bytes(*a))
        .collect();
    assert_eq!(v.len(), len);
    assert!(v.iter().all(|x| x.is_finite()));
    v
}
fn fractions(path: &Path, n: usize) -> Vec<Energy> {
    load(path, n * B)
        .as_chunks::<B>()
        .0
        .iter()
        .map(|r| {
            assert!(r.iter().all(|&y| y >= 0.));
            let sum = r.iter().sum::<f32>();
            assert!(sum > 0. && sum.is_finite());
            array::from_fn(|b| r[b] / sum)
        })
        .collect()
}
fn save(path: &Path, values: &[f32]) {
    assert!(values.iter().all(|v| v.is_finite()));
    let bytes: Vec<_> = values.iter().flat_map(|v| v.to_le_bytes()).collect();
    fs::write(path, bytes).unwrap();
}
fn shuffle<T>(x: &mut [T], seed: &mut u64) {
    for j in (1..x.len()).rev() {
        *seed ^= *seed << 13;
        *seed ^= *seed >> 7;
        *seed ^= *seed << 17;
        x.swap(j, (*seed as usize) % (j + 1));
    }
}

// Group whole quantization blocks to keep the 256-channel down-projection blocks intact.
fn specialize(y: &[Energy]) -> Perm {
    // Hellinger coordinates soften rare spikes. Token centering removes common activation.
    let mut a = [[0f32; B]; B];
    for r in y {
        let mut v = r.map(f32::sqrt);
        let mu = v.iter().sum::<f32>() / B as f32;
        for s in &mut v {
            *s -= mu;
        }
        for (i, row) in a.iter_mut().enumerate() {
            for (e, &x) in row.iter_mut().zip(&v) {
                *e += v[i] * x;
            }
        }
    }
    let mut seed = 0xd1b54a32d192ed03;
    let mut best = (f32::NEG_INFINITY, [0; B]);
    let mut p: Perm = array::from_fn(|b| b);
    for start in 0..5 {
        if start > 0 {
            shuffle(&mut p, &mut seed);
        }
        // A swap retains exactly six blocks per group.
        for _ in 0..B {
            let reward: [[f32; E]; B] = array::from_fn(|b| {
                array::from_fn(|e| p[e * G..(e + 1) * G].iter().map(|&j| a[b][j]).sum())
            });
            let mut winner = (1e-5, 0, 0);
            for i in 0..B {
                let x = p[i];
                let s = i / G;
                for (j, &z) in p.iter().enumerate().skip((s + 1) * G) {
                    let t = j / G;
                    let gain = reward[x][t] + reward[z][s] - reward[x][s] - reward[z][t]
                        + a[x][x]
                        + a[z][z]
                        - 2. * a[x][z];
                    if gain > winner.0 {
                        winner = (gain, i, j)
                    }
                }
            }
            if winner.1 == winner.2 {
                break;
            }
            p.swap(winner.1, winner.2);
        }
        let mut value = 0.;
        for group in p.as_chunks::<G>().0.iter() {
            for &i in group {
                for &j in group {
                    value += a[i][j];
                }
            }
        }
        if value > best.0 {
            best = (value, p);
        }
    }
    let mut check = best.1;
    check.sort_unstable();
    assert_eq!(check, array::from_fn(|b| b));
    best.1
}
fn groups(y: &[Energy], p: &Perm) -> Vec<Score> {
    y.iter()
        .map(|r| array::from_fn(|e| p[e * G..(e + 1) * G].iter().map(|&b| r[b]).sum()))
        .collect()
}
fn mean(y: &[Score]) -> Score {
    let mut m = [0.; E];
    for r in y {
        for i in 0..E {
            m[i] += r[i];
        }
    }
    m.map(|v| v / y.len() as f32)
}

// Sixteen independent accumulators let LLVM use SIMD with a fixed summation order.
#[inline(always)]
fn dot(a: &[f32], b: &[f32]) -> f32 {
    debug_assert_eq!(a.len(), H);
    debug_assert_eq!(b.len(), H);
    let mut acc = [0f32; 16];
    for (x, w) in a
        .as_chunks::<16>()
        .0
        .iter()
        .zip(b.as_chunks::<16>().0.iter())
    {
        for i in 0..16 {
            acc[i] = x[i].mul_add(w[i], acc[i]);
        }
    }
    acc.iter().sum()
}
fn normalize(x: &mut [f32]) -> (Vec<f32>, Vec<f32>) {
    let n = x.len() / H;
    let mut m = vec![0.; H];
    let mut v = vec![0.; H];
    for row in x.as_chunks::<H>().0.iter() {
        for j in 0..H {
            m[j] += row[j];
        }
    }
    for mu in &mut m {
        *mu /= n as f32;
    }
    for row in x.as_chunks_mut::<H>().0.iter_mut() {
        for j in 0..H {
            row[j] -= m[j];
            v[j] += row[j] * row[j];
        }
    }
    let floor = v.iter().sum::<f32>() / H as f32 * 0.1;
    assert!(floor.is_finite() && floor > 0.);
    for s in &mut v {
        *s = ((n as f32 / H as f32) / (*s + floor)).sqrt();
    }
    for row in x.as_chunks_mut::<H>().0.iter_mut() {
        for j in 0..H {
            row[j] *= v[j];
        }
    }
    (m, v)
}

struct Gate {
    w: Vec<f32>,
    b: Score,
}
impl Gate {
    fn apply(&self, x: &[f32]) -> Score {
        let mut r = self.b;
        for (v, w) in r.iter_mut().zip(self.w.as_chunks::<H>().0.iter()) {
            *v += dot(w, x);
        }
        assert!(r.iter().all(|s| s.is_finite()));
        r
    }
    fn fit_step(&mut self, x: &[f32], target: &Score, rate: f32) {
        let step = rate / (0.25 + dot(x, x));
        for (e, w) in self.w.as_chunks_mut::<H>().0.iter_mut().enumerate() {
            let delta = step * (target[e] - self.b[e] - dot(w, x));
            for (v, &f) in w.iter_mut().zip(x) {
                *v = f.mul_add(delta, *v);
            }
        }
    }
    fn export(&self, m: &[f32], v: &[f32], shrink: f32) -> Self {
        let mut w = self.w.clone();
        let mut b = self.b;
        for (e, row) in w.as_chunks_mut::<H>().0.iter_mut().enumerate() {
            for (a, &s) in row.iter_mut().zip(v) {
                *a *= s * shrink;
            }
            b[e] -= dot(row, m);
        }
        Self { w, b }
    }
}
fn least(scores: &Score) -> (usize, usize) {
    let (mut i, mut j) = if scores[0] <= scores[1] {
        (0, 1)
    } else {
        (1, 0)
    };
    for k in 2..E {
        if scores[k] < scores[i] {
            j = i;
            i = k;
        } else if scores[k] < scores[j] {
            j = k;
        }
    }
    (i, j)
}
#[derive(Default, Clone)]
struct Stats {
    loss12: f64,
    loss11: f64,
    hit: f64,
    routes: [usize; E],
}
impl Stats {
    fn add(&mut self, target: &Score, pred: &Score) {
        let (i, j) = least(pred);
        self.loss12 += target[i] as f64;
        self.loss11 += (target[i] + target[j]) as f64;
        self.hit += (i == least(target).0) as u8 as f64;
        self.routes[i] += 1;
    }
    fn finish(&mut self, n: usize) {
        self.loss12 /= n as f64;
        self.loss11 /= n as f64;
        self.hit /= n as f64;
    }
    fn objective(&self) -> f64 {
        self.loss12 * 2. + self.loss11
    }
}
fn evaluate(g: &Gate, x: &[f32], y: &[Score]) -> Stats {
    assert_eq!(x.len(), y.len() * H);
    let mut st = Stats::default();
    for (r, t) in x.as_chunks::<H>().0.iter().zip(y) {
        st.add(t, &g.apply(r));
    }
    st.finish(y.len());
    st
}

struct Fit {
    gate: Gate,
    epoch: usize,
    shrink: f32,
    dev: Stats,
}
fn train(x: &mut [f32], y: &[Score], layer: usize) -> Fit {
    let (train_x, dev_x) = x.split_at_mut(FIT * H);
    let (train_y, dev_y) = y.split_at(FIT);
    let (mu, scale) = normalize(train_x);
    let mut learner = Gate {
        w: vec![0.; H * E],
        b: mean(train_y),
    };
    let mut seed = 0x3c79ac492ba7b653 ^ (layer as u64);
    let mut order: Vec<_> = (0..FIT).collect();
    let mut best: Option<Fit> = None;
    for epoch in 1..=5 {
        shuffle(&mut order, &mut seed);
        let rate = 0.43 / (epoch as f32).sqrt();
        for &i in &order {
            learner.fit_step(&train_x[i * H..(i + 1) * H], &train_y[i], rate);
        }
        if epoch == 2 || epoch == 4 {
            continue;
        }
        for shrink in [0.25, 0.5, 1., 1.5, 2.] {
            let candidate = learner.export(&mu, &scale, shrink);
            let dev = evaluate(&candidate, dev_x, dev_y);
            if best
                .as_ref()
                .is_none_or(|f| dev.objective() < f.dev.objective())
            {
                best = Some(Fit {
                    gate: candidate,
                    epoch,
                    shrink,
                    dev,
                });
            }
        }
    }
    best.unwrap()
}
struct Report {
    id: usize,
    dev: Stats,
    trained: Stats,
    fixed: Stats,
    oracle: Stats,
    contiguous: Stats,
    contiguous_oracle: Stats,
    epoch: usize,
    shrink: f32,
}
fn process(layer: usize, input: &Path, out: &Path) -> Report {
    let training = input.join("train");
    let testing = input.join("test");
    let y = fractions(&training.join(format!("y-{layer}.bin")), FIT + DEV);
    let p = specialize(&y[..FIT]);
    let train_y = groups(&y, &p);
    let mut x = load(&training.join(format!("x-{layer}.bin")), (FIT + DEV) * H);
    let fit = train(&mut x, &train_y, layer);
    drop(x);
    let w_path = out.join(format!("router-{layer}.bin"));
    let b_path = out.join(format!("bias-{layer}.bin"));
    let p_path = out.join(format!("perm-{layer}.bin"));
    fs::write(
        &p_path,
        p.iter()
            .flat_map(|&i| (i as u32).to_le_bytes())
            .collect::<Vec<_>>(),
    )
    .unwrap();
    save(&w_path, &fit.gate.w);
    save(&b_path, &fit.gate.b);

    // Evaluate the bytes that will actually be embedded in the GGUF.
    let deployed = Gate {
        w: load(&w_path, E * H),
        b: load(&b_path, E).try_into().unwrap(),
    };
    let test_y_raw = fractions(&testing.join(format!("y-{layer}.bin")), TEST);
    let test_y = groups(&test_y_raw, &p);
    let orig_test = groups(&test_y_raw, &array::from_fn(|i| i));
    let orig_train = groups(&y[..FIT], &array::from_fn(|i| i));
    let prior = mean(&train_y[..FIT]);
    let orig_prior = mean(&orig_train);
    let mut r = Report {
        id: layer,
        dev: fit.dev,
        epoch: fit.epoch,
        shrink: fit.shrink,
        trained: evaluate(
            &deployed,
            &load(&testing.join(format!("x-{layer}.bin")), TEST * H),
            &test_y,
        ),
        fixed: Stats::default(),
        oracle: Stats::default(),
        contiguous: Stats::default(),
        contiguous_oracle: Stats::default(),
    };
    for (t, o) in test_y.iter().zip(&orig_test) {
        r.fixed.add(t, &prior);
        r.contiguous.add(o, &orig_prior);
        r.oracle.add(t, t);
        r.contiguous_oracle.add(o, o);
    }
    for st in [
        &mut r.fixed,
        &mut r.oracle,
        &mut r.contiguous,
        &mut r.contiguous_oracle,
    ] {
        st.finish(TEST);
    }
    assert!(
        r.trained.loss12 >= r.oracle.loss12 - 1e-7 && r.trained.loss11 >= r.oracle.loss11 - 1e-7
    );
    r
}
fn main() -> io::Result<()> {
    let args: Vec<_> = env::args_os().collect();
    assert!(
        (3..=5).contains(&args.len()),
        "fit.exe ../capture model [threads=4] [layers=52]"
    );
    let input = PathBuf::from(&args[1]);
    let dest = PathBuf::from(&args[2]);
    assert!(!dest.exists(), "output already exists");
    let threads: usize = args
        .get(3)
        .map_or(4, |a| a.to_str().unwrap().parse().unwrap());
    let layers: usize = args
        .get(4)
        .map_or(L, |a| a.to_str().unwrap().parse().unwrap());
    assert!((1..=5).contains(&threads) && (1..=L).contains(&layers));
    let out = dest.with_extension(format!("working-{}", std::process::id()));
    fs::create_dir(&out)?;
    let start = Instant::now();
    let mut reports = thread::scope(|s| {
        let jobs: Vec<_> = (0..threads)
            .map(|tid| {
                let (input, out, start) = (&input, &out, &start);
                s.spawn(move || {
                    (tid..layers)
                        .step_by(threads)
                        .map(|i| {
                            let r = process(i, input, out);
                            println!(
                                "{:.1}s layer {} dev {:.5} test {:.5} static {:.5}",
                                start.elapsed().as_secs_f64(),
                                i,
                                r.dev.loss12,
                                r.trained.loss12,
                                r.fixed.loss12
                            );
                            r
                        })
                        .collect::<Vec<_>>()
                })
            })
            .collect();
        jobs.into_iter()
            .flat_map(|h| h.join().unwrap())
            .collect::<Vec<_>>()
    });
    reports.sort_unstable_by_key(|r| r.id);
    assert_eq!(reports.len(), layers);
    let mut sens = fs::File::create(out.join("sensitivity.txt"))?;
    let mut metrics = fs::File::create(out.join("metrics.csv"))?;
    let mut counts = fs::File::create(out.join("skipped-top12.csv"))?;
    writeln!(
        metrics,
        "layer,epoch,shrink,dev12,dev11,learned12,learned11,static12,static11,contiguous_static12,contiguous_static11,oracle12,oracle11,contiguous_oracle12,contiguous_oracle11,exact_weakest,unique_skips"
    )?;
    writeln!(
        counts,
        "layer,{}",
        (0..E)
            .map(|i| format!("e{i}"))
            .collect::<Vec<_>>()
            .join(",")
    )?;
    for (id, r) in reports.iter().enumerate() {
        assert_eq!(id, r.id);
        writeln!(sens, "{:.10}", r.dev.loss12)?;
        writeln!(
            metrics,
            "{},{},{},{:.9},{:.9},{:.9},{:.9},{:.9},{:.9},{:.9},{:.9},{:.9},{:.9},{:.9},{:.9},{:.9},{}",
            id,
            r.epoch,
            r.shrink,
            r.dev.loss12,
            r.dev.loss11,
            r.trained.loss12,
            r.trained.loss11,
            r.fixed.loss12,
            r.fixed.loss11,
            r.contiguous.loss12,
            r.contiguous.loss11,
            r.oracle.loss12,
            r.oracle.loss11,
            r.contiguous_oracle.loss12,
            r.contiguous_oracle.loss11,
            r.trained.hit,
            r.trained.routes.iter().filter(|&&c| c > 0).count()
        )?;
        writeln!(
            counts,
            "{},{}",
            id,
            r.trained
                .routes
                .iter()
                .map(|v| v.to_string())
                .collect::<Vec<_>>()
                .join(",")
        )?;
    }
    let mut summary = fs::File::create(out.join("summary.csv"))?;
    writeln!(summary, "test_method,mean_loss12,mean_loss11")?;
    writeln!(
        summary,
        "uniform_expected,{:.9},{:.9}",
        1. / E as f64,
        2. / E as f64
    )?;
    type Method = (&'static str, fn(&Report) -> &Stats);
    let methods: [Method; 5] = [
        ("contiguous_static", |r| &r.contiguous),
        ("contiguous_oracle", |r| &r.contiguous_oracle),
        ("clustered_static", |r| &r.fixed),
        ("clustered_trained", |r| &r.trained),
        ("clustered_oracle", |r| &r.oracle),
    ];
    for (id, method) in methods {
        let a = reports.iter().map(|r| method(r).loss12).sum::<f64>() / layers as f64;
        let b = reports.iter().map(|r| method(r).loss11).sum::<f64>() / layers as f64;
        println!("{id}: test12={a:.6} test11={b:.6}");
        writeln!(summary, "{id},{a:.9},{b:.9}")?;
    }
    drop((summary, metrics, sens, counts));
    fs::rename(out, dest)?;
    println!(
        "Finished {layers} layers in {:.1}s",
        start.elapsed().as_secs_f64()
    );
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn clusters_recover_components() {
        let y: Vec<_> = (0..E)
            .map(|i| array::from_fn(|b| if b % E == i { 1. / G as f32 } else { 0. }))
            .collect();
        let p = specialize(&y);
        for row in groups(&y, &p) {
            assert!(row.iter().any(|x| (*x - 1.).abs() < 1e-6));
        }
        assert_eq!(p, specialize(&y));
    }
    #[test]
    fn least_two_and_stats() {
        let mut s = [0.09; E];
        s[2] = 0.005;
        s[11] = 0.004;
        assert_eq!(least(&s), (11, 2));
        let mut st = Stats::default();
        st.add(&s, &s);
        st.finish(1);
        assert!((st.loss11 - 0.009).abs() < 1e-6);
        assert_eq!(st.hit, 1.);
        assert_eq!(least(&[1.; E]), (0, 1));
    }
    #[test]
    fn learning_and_export() {
        let mut x = vec![0f32; H * 2];
        x[0] = 4.;
        x[H] = 2.;
        let mut y = [[0.1; E]; 2];
        y[0][0] = 0.;
        y[1][1] = 0.;
        let mut learner = Gate {
            w: vec![0.; E * H],
            b: mean(&y),
        };
        let original = x.clone();
        let (mu, s) = normalize(&mut x);
        for i in 0..50 {
            let j = i % 2;
            learner.fit_step(&x[j * H..(j + 1) * H], &y[j], 0.4);
        }
        let real = learner.export(&mu, &s, 1.);
        for j in 0..2 {
            let computed = learner.apply(&x[j * H..(j + 1) * H]);
            let exported = real.apply(&original[j * H..(j + 1) * H]);
            for (a, b) in computed.iter().zip(exported) {
                assert!((a - b).abs() < 1e-5);
            }
            assert_eq!(least(&exported).0, j);
        }
    }
}
