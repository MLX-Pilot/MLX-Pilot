//! One of two routed 256-channel experts, plus 76 shared blocks.
#[allow(dead_code)]
mod pair {
    include!("fit.rs");

    struct Candidate {
        loss: f64,
        a: usize,
        b: usize,
        epoch: usize,
        prior: f32,
        w: Vec<f32>,
        bias: [f32; 2],
    }
    fn choose(x: &mut [f32], targets: &[Score], layer: usize) -> Candidate {
        let (train_x, dev_x) = x.split_at_mut(FIT * H);
        let (train_y, dev_y) = targets.split_at(FIT);
        let (mu, scale) = normalize(train_x);
        let mut learner = Gate {
            w: vec![0.; H * E],
            b: mean(train_y),
        };
        let mut seed = 0x3c79ac492ba7b653 ^ layer as u64;
        let mut order: Vec<_> = (0..FIT).collect();
        let mut best: Option<Candidate> = None;
        for epoch in 1..=5 {
            shuffle(&mut order, &mut seed);
            for &i in &order {
                learner.fit_step(
                    &train_x[i * H..(i + 1) * H],
                    &train_y[i],
                    0.43 / (epoch as f32).sqrt(),
                );
            }
            if epoch % 2 == 0 {
                continue;
            }
            let gate = learner.export(&mu, &scale, 1.);
            let scores: Vec<_> = dev_x
                .as_chunks::<H>()
                .0
                .iter()
                .map(|r| gate.apply(r))
                .collect();
            for prior in [0., 0.25, 0.5, 1., 2.] {
                let offset = learner.b.map(|v| (prior - 1.) * v);
                for a in 0..E {
                    for b in a + 1..E {
                        let mut selected = 0;
                        let mut sum = 0.;
                        for (s, y) in scores.iter().zip(dev_y) {
                            if s[a] + offset[a] >= s[b] + offset[b] {
                                selected += 1;
                                sum += y[b] as f64;
                            } else {
                                sum += y[a] as f64;
                            }
                        }
                        let loss = sum / DEV as f64;
                        if selected.min(DEV - selected) * 20 >= DEV
                            && best.as_ref().is_none_or(|c| loss < c.loss)
                        {
                            best = Some(Candidate {
                                loss,
                                epoch,
                                prior,
                                a,
                                b,
                                w: [a, b]
                                    .into_iter()
                                    .flat_map(|i| gate.w[i * H..(i + 1) * H].iter().copied())
                                    .collect(),
                                bias: [a, b].map(|i| gate.b[i] + offset[i]),
                            })
                        }
                    }
                }
            }
        }
        best.expect("no pair with both routes used on validation")
    }
    fn permutation(a: usize, b: usize) -> Vec<u32> {
        assert!(a != b && a < B && b < B);
        (0..B)
            .filter(|&i| i != a && i != b)
            .chain([a, b])
            .map(|i| i as u32)
            .collect()
    }
    struct Row {
        layer: usize,
        a: usize,
        b: usize,
        epoch: usize,
        prior: f32,
        dev: f64,
        hit: usize,
        use_a: usize,
        losses: [f64; 4],
    }
    fn layer_fit(layer: usize, input: &Path, out: &Path) -> Row {
        let y = fractions(&input.join(format!("train/y-{layer}.bin")), FIT + DEV);
        let sums: [f64; B] = array::from_fn(|i| y[..FIT].iter().map(|r| r[i] as f64).sum());
        let mut ids: Perm = array::from_fn(|i| i);
        ids.sort_by(|&i, &j| sums[i].total_cmp(&sums[j]));
        let targets: Vec<Score> = y.iter().map(|r| array::from_fn(|i| r[ids[i]])).collect();
        let c = choose(
            &mut load(&input.join(format!("train/x-{layer}.bin")), (FIT + DEV) * H),
            &targets,
            layer,
        );
        let (a, b) = (ids[c.a], ids[c.b]);
        let router = out.join(format!("router-{layer}.bin"));
        let bias = out.join(format!("bias-{layer}.bin"));
        fs::write(
            out.join(format!("perm-{layer}.bin")),
            permutation(a, b)
                .into_iter()
                .flat_map(u32::to_le_bytes)
                .collect::<Vec<_>>(),
        )
        .unwrap();
        save(&router, &c.w);
        save(&bias, &c.bias);
        let w = load(&router, 2 * H);
        let bias = load(&bias, 2);
        let x = load(&input.join(format!("test/x-{layer}.bin")), TEST * H);
        let y = fractions(&input.join(format!("test/y-{layer}.bin")), TEST);
        let mut row = Row {
            layer,
            a,
            b,
            epoch: c.epoch,
            prior: c.prior,
            dev: c.loss,
            hit: 0,
            use_a: 0,
            losses: [0.; 4],
        };
        for (r, t) in x.as_chunks::<H>().0.iter().zip(y) {
            let flag = dot(r, &w[..H]) + bias[0] >= dot(r, &w[H..]) + bias[1];
            row.use_a += usize::from(flag);
            let skipped = if flag { b } else { a };
            row.hit += usize::from(t[skipped] <= t[a].min(t[b]));
            // a always has lower or equal training mean than b.
            for (loss, v) in
                row.losses
                    .iter_mut()
                    .zip([t[ids[0]], t[a], t[skipped], t[a].min(t[b])])
            {
                *loss += v as f64 / TEST as f64;
            }
        }
        assert!(row.losses[2] >= row.losses[3]);
        row
    }
    pub fn run() -> io::Result<()> {
        let args: Vec<_> = env::args_os().collect();
        assert_eq!(args.len(), 3, "pair.exe ../capture pair-model");
        let input = Path::new(&args[1]);
        let dest = Path::new(&args[2]);
        assert!(!dest.exists());
        let tmp = dest.with_extension(format!("working-{}", std::process::id()));
        let out = tmp.as_path();
        fs::create_dir(out)?;
        let start = Instant::now();
        let mut rows = thread::scope(|s| {
            let jobs: Vec<_> = (0..3)
                .map(|tid| {
                    s.spawn(move || {
                        (tid..L)
                            .step_by(3)
                            .map(|i| layer_fit(i, input, out))
                            .collect::<Vec<_>>()
                    })
                })
                .collect();
            jobs.into_iter()
                .flat_map(|j| j.join().unwrap())
                .collect::<Vec<_>>()
        });
        rows.sort_by_key(|r| r.layer);
        assert_eq!(rows.len(), L);
        let mut metrics = fs::File::create(out.join("metrics.csv"))?;
        let mut sens = fs::File::create(out.join("sensitivity.txt"))?;
        writeln!(
            metrics,
            "layer,a,b,epoch,prior,dev_loss,use_a,use_b,hit,static_best_fit,static_pair,routed,oracle_pair"
        )?;
        let mut avg = [0.; 4];
        for (id, r) in rows.iter().enumerate() {
            assert_eq!(r.layer, id);
            writeln!(sens, "{:.10}", r.dev)?;
            write!(
                metrics,
                "{},{},{},{},{},{:.9},{},{},{}",
                id,
                r.a,
                r.b,
                r.epoch,
                r.prior,
                r.dev,
                r.use_a,
                TEST - r.use_a,
                r.hit
            )?;
            for (v, &x) in avg.iter_mut().zip(&r.losses) {
                write!(metrics, ",{x:.9}")?;
                *v += x / L as f64;
            }
            writeln!(metrics)?;
        }
        drop((metrics, sens));
        fs::rename(out, dest)?;
        println!("Test loss [static globally, static pair, routed, oracle pair] {avg:.9?}");
        println!(
            "Both active in {}/{} layers, {:.2}s",
            rows.iter()
                .filter(|r| r.use_a > 0 && r.use_a < TEST)
                .count(),
            L,
            start.elapsed().as_secs_f64()
        );
        Ok(())
    }
    #[test]
    fn shared_then_experts() {
        let p = permutation(67, 1);
        assert_eq!(p.len(), B);
        assert!(p[..B - 2].windows(2).all(|x| x[0] < x[1]));
        assert_eq!(&p[B - 2..], &[67, 1]);
        let mut all = p;
        all.sort_unstable();
        assert_eq!(all, (0..B as u32).collect::<Vec<_>>());
    }
}
fn main() -> std::io::Result<()> {
    pair::run()
}
