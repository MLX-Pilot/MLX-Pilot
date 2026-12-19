//! CPU-only numerical check for Muse Glimmer 1.5 Q4_K_XL, llama.cpp b13514.
//! One independently positioned token per sample; no KV history, output head or sampling.
use std::collections::BTreeMap;
use std::ffi::{CStr, CString, c_char, c_void};
use std::fs::File;
use std::io::{Read, Seek, SeekFrom};
type Ptr = *mut c_void;
type Dequant = unsafe extern "C" fn(*const c_void, *mut f32, i64);
#[repr(C)]
struct Params {
    no_alloc: bool,
    ctx: *mut Ptr,
}
#[repr(C)]
struct Traits {
    name: *const c_char,
    block: i64,
    interleave: i64,
    size: usize,
    quant: bool,
    to_float: Option<Dequant>,
    _from_float: *const c_void,
}
// b13514/ggml/include/{ggml,gguf}.h. Only the metadata and Q4_K decoder are used.
#[link(name = "ggml-base", kind = "raw-dylib")]
unsafe extern "C" {
    fn gguf_init_from_file(name: *const c_char, p: Params) -> Ptr;
    fn gguf_free(p: Ptr);
    fn gguf_get_data_offset(p: Ptr) -> usize;
    fn gguf_get_n_tensors(p: Ptr) -> i64;
    fn gguf_get_tensor_name(p: Ptr, id: i64) -> *const c_char;
    fn gguf_get_tensor_type(p: Ptr, id: i64) -> i32;
    fn gguf_get_tensor_size(p: Ptr, id: i64) -> usize;
    fn gguf_get_tensor_offset(p: Ptr, id: i64) -> usize;
    fn gguf_get_tensor_ne(p: Ptr, id: i64) -> *const i64;
    fn gguf_find_key(p: Ptr, k: *const c_char) -> i64;
    fn gguf_get_val_u32(p: Ptr, k: i64) -> u32;
    fn gguf_get_val_f32(p: Ptr, k: i64) -> f32;
    fn ggml_get_type_traits(ty: i32) -> *const Traits;
}
const H: usize = 6656;
const F: usize = 19968;
const N: usize = 52;
const GROUP: usize = F / 4;
const HEAD: usize = 128;
const HEADS: usize = 32;
const KV: usize = 2;
const EPS: f32 = 1e-5;
#[derive(Debug, Copy, Clone)]
struct Tensor {
    offset: usize,
    size: usize,
    n: usize,
    m: usize,
    ty: i32,
}
struct Model {
    f: File,
    map: BTreeMap<String, Tensor>,
    deq: Dequant,
}
impl Model {
    fn open(path: &str) -> Model {
        let f = File::open(path).unwrap();
        let total = f.metadata().unwrap().len() as usize;
        assert_eq!(total, 15686273120);
        let mut map = BTreeMap::new();
        let mut ffn = 0;
        let mut count = 0;
        let mut all = 0;
        let deq;
        unsafe {
            let p = gguf_init_from_file(
                CString::new(path).unwrap().as_ptr(),
                Params {
                    no_alloc: true,
                    ctx: std::ptr::null_mut(),
                },
            );
            assert!(!p.is_null());
            let key = |s: &str| {
                let id = gguf_find_key(
                    p,
                    CString::new(format!("muse-glimmer.{s}")).unwrap().as_ptr(),
                );
                assert!(id >= 0);
                id
            };
            for (k, v) in [
                ("block_count", N),
                ("embedding_length", H),
                ("feed_forward_length", F),
                ("attention.head_count", HEADS),
                ("attention.head_count_kv", KV),
                ("attention.value_length", HEAD),
            ] {
                assert_eq!(gguf_get_val_u32(p, key(k)) as usize, v);
            }
            assert_eq!(
                gguf_get_val_f32(p, key("attention.layer_norm_rms_epsilon")),
                EPS
            );
            let q4 = &*ggml_get_type_traits(12);
            assert_eq!(CStr::from_ptr(q4.name).to_bytes(), b"q4_K");
            assert_eq!((q4.block, q4.size), (256, 144));
            deq = q4.to_float.unwrap();
            let base = gguf_get_data_offset(p);
            for i in 0..gguf_get_n_tensors(p) {
                let name = CStr::from_ptr(gguf_get_tensor_name(p, i))
                    .to_str()
                    .unwrap()
                    .to_owned();
                let ne = gguf_get_tensor_ne(p, i);
                let n = *ne as usize;
                let m = *ne.add(1) as usize;
                let ty = gguf_get_tensor_type(p, i);
                let size = gguf_get_tensor_size(p, i);
                let offset = base + gguf_get_tensor_offset(p, i);
                assert!(offset + size <= total);
                match ty {
                    0 => assert_eq!(size, n * m * 4),
                    12 => {
                        assert_eq!(n % 256, 0);
                        assert_eq!(size, n * m / 256 * 144);
                    }
                    _ => panic!("unexpected GGML type {ty}"),
                }
                let tensor = Tensor {
                    offset,
                    size,
                    n,
                    m,
                    ty,
                };
                if name.starts_with("blk.0.") || name == "token_embd.weight" {
                    println!("{name} {tensor:?}");
                }
                if [".ffn_gate.weight", ".ffn_up.weight", ".ffn_down.weight"]
                    .iter()
                    .any(|s| name.ends_with(s))
                {
                    assert_eq!(n * m, H * F);
                    ffn += size;
                    count += 1;
                }
                all += size;
                assert!(map.insert(name, tensor).is_none());
            }
            gguf_free(p);
        }
        assert_eq!(count, N * 3);
        println!(
            "file_bytes={total} tensor_bytes={all} FFN_tensors={count} FFN_bytes={ffn} FFN_parameters={} overhead_bytes={}",
            H * F * N * 3,
            total - all
        );
        for copies in [2, 4, 8] {
            let router = N * H * copies * 2;
            println!(
                "clones={copies} total_tensor_bytes_without_router={} including_fp16_routers={} fp16_router_bytes={router}",
                all + (copies - 1) * ffn,
                all + (copies - 1) * ffn + router
            );
        }
        Self { f, map, deq }
    }
}

type Batch = Vec<Vec<f32>>;
const TRAIN: usize = 32;
const TEST: usize = 16;
fn dot(a: &[f32], b: &[f32]) -> f32 {
    assert!(a.len() == b.len() && a.len().is_multiple_of(16));
    let mut sum = [0.0f32; 16];
    for (x, y) in a.as_chunks::<16>().0.iter().zip(b.as_chunks::<16>().0) {
        for i in 0..16 {
            sum[i] += x[i] * y[i];
        }
    }
    sum.iter().sum()
}
fn norm(a: &[f32], w: &[f32], eps: f32) -> Vec<f32> {
    assert_eq!(a.len(), w.len());
    let scale = 1. / (dot(a, a) / a.len() as f32 + eps).sqrt();
    a.iter().zip(w).map(|(u, v)| u * scale * v).collect()
}
fn plus(a: &[f32], b: &[f32]) -> Vec<f32> {
    assert_eq!(a.len(), b.len());
    a.iter().zip(b).map(|(x, y)| x + y).collect()
}
fn ratio(a: &[f32], b: &[f32]) -> (f64, f64) {
    assert_eq!(a.len(), b.len());
    let (mut err, mut proj, mut xx, mut yy) = (0., 0., 0., 0.);
    for (&x, &y) in a.iter().zip(b) {
        let (x, y) = (x as f64, y as f64);
        err += (x - y) * (x - y);
        proj += x * y;
        xx += x * x;
        yy += y * y;
    }
    assert!(xx > 0. && yy > 0. && err.is_finite());
    ((err / xx).sqrt(), proj / (xx * yy).sqrt())
}
enum Mode<'a> {
    Dense,
    Clones(&'a [u8]),
    Chunks(&'a [u8]),
}
impl Model {
    fn bytes(&mut self, t: Tensor, first: usize, rows: usize) -> Vec<u8> {
        assert!(rows > 0 && first + rows <= t.m);
        let stride = t.size / t.m;
        let mut bytes = vec![0u8; rows * stride];
        self.f
            .seek(SeekFrom::Start((t.offset + first * stride) as u64))
            .unwrap();
        self.f.read_exact(&mut bytes).unwrap();
        bytes
    }
    fn floats(&mut self, name: &str) -> Vec<f32> {
        let t = self.map[&format!("blk.0.{name}.weight")];
        assert_eq!((t.ty, t.n, t.m), (0, H, 1));
        self.bytes(t, 0, 1)
            .as_chunks::<4>()
            .0
            .iter()
            .map(|&s| f32::from_le_bytes(s))
            .collect()
    }
    fn decode(&self, src: &[u8], dst: &mut [f32]) {
        assert_eq!(src.len(), dst.len() / 256 * 144);
        assert_eq!(dst.len() % 256, 0);
        assert_eq!(src.as_ptr().align_offset(2), 0);
        unsafe { (self.deq)(src.as_ptr().cast(), dst.as_mut_ptr(), dst.len() as i64) };
    }
    fn project(&mut self, name: &str, x: &Batch, mode: &Mode) -> Batch {
        let t = self.map[&format!("blk.0.{name}.weight")];
        assert_eq!(t.ty, 12);
        assert!(x.iter().all(|v| v.len() == t.n));
        let data = self.bytes(t, 0, t.m);
        // Materialize copies of this one matrix only. The same route applies to gate, up and down.
        let copies: Vec<_> = if matches!(mode, Mode::Clones(_)) {
            (0..3).map(|_| data.clone()).collect()
        } else {
            vec![]
        };
        let mut row = vec![0.0; t.n];
        let mut out = vec![vec![0.0; t.m]; x.len()];
        let stride = t.size / t.m;
        for j in 0..t.m {
            let start = j * stride;
            if let Mode::Clones(routes) = mode {
                for (which, copy) in std::iter::once(&data).chain(copies.iter()).enumerate() {
                    if !routes.contains(&(1 << which)) {
                        continue;
                    }
                    self.decode(&copy[start..start + stride], &mut row);
                    for (idx, &selected) in routes.iter().enumerate() {
                        if (1 << which) == selected {
                            out[idx][j] = dot(&x[idx], &row);
                        }
                    }
                }
                continue;
            }
            self.decode(&data[start..start + stride], &mut row);
            for (idx, input) in x.iter().enumerate() {
                out[idx][j] = match mode {
                    Mode::Dense => dot(input, &row),
                    Mode::Chunks(mask) if t.n == F => {
                        let mut v = 0.;
                        for g in 0..4 {
                            if mask[idx] & (1 << g) != 0 {
                                let part = g * GROUP..(g + 1) * GROUP;
                                v += dot(&input[part.clone()], &row[part]);
                            }
                        }
                        v
                    }
                    Mode::Chunks(mask) if mask[idx] & (1 << (j / GROUP)) != 0 => dot(input, &row),
                    Mode::Chunks(_) => 0.,
                    Mode::Clones(_) => unreachable!(),
                }
            }
        }
        out
    }
    fn ffn_input(&mut self, ids: &[usize]) -> (Batch, Batch) {
        let t = self.map["token_embd.weight"];
        assert_eq!((t.n, t.ty), (H, 12));
        let mut resid = vec![];
        for &id in ids {
            let bytes = self.bytes(t, id, 1);
            let mut row = vec![0.0; H];
            self.decode(&bytes, &mut row);
            resid.push(norm(&row, &vec![1.0; H], EPS));
        }
        // b13514 src/models/muse-glimmer.cpp, lines 59-126.
        // At position 0 with no history, each head softmax is exactly [1]. Q, K and RoPE cancel.
        let pre = self.floats("attn_norm");
        let att: Batch = resid.iter().map(|r| norm(r, &pre, EPS)).collect();
        let v = self.project("attn_v", &att, &Mode::Dense);
        let mut gated = self.project("attn_gate", &att, &Mode::Dense);
        for (gate, values) in gated.iter_mut().zip(v) {
            assert_eq!(gate.len(), HEADS * HEAD);
            assert_eq!(values.len(), KV * HEAD);
            for (i, u) in gate.iter_mut().enumerate() {
                let kv_head = (i / HEAD) / (HEADS / KV);
                *u = values[kv_head * HEAD + i % HEAD] / (1. + (-*u).exp());
            }
        }
        let o = self.project("attn_output", &gated, &Mode::Dense);
        let post = self.floats("post_attention_norm");
        let fpre = self.floats("ffn_norm");
        let r: Batch = o
            .iter()
            .zip(resid)
            .map(|(v, x)| plus(&norm(v, &post, 1e-8), &x))
            .collect();
        (r.iter().map(|v| norm(v, &fpre, EPS)).collect(), r)
    }
    fn swiglu(&mut self, x: &Batch, mode: &Mode) -> Batch {
        let mut gate = self.project("ffn_gate", x, mode);
        let up = self.project("ffn_up", x, mode);
        for (g, u) in gate.iter_mut().zip(up) {
            assert_eq!(g.len(), F);
            for (q, s) in g.iter_mut().zip(u) {
                *q = (*q / (1. + (-*q).exp())) * s;
            }
        }
        gate
    }
    fn evaluate(&mut self, x: &Batch, mode: &Mode) -> Batch {
        let h = self.swiglu(x, mode);
        self.project("ffn_down", &h, mode)
    }
    fn dense_and_parts(&mut self, x: &Batch) -> (Batch, Vec<Batch>) {
        let h = self.swiglu(x, &Mode::Dense);
        let y = self.project("ffn_down", &h, &Mode::Dense);
        let parts = (0..4)
            .map(|g| self.project("ffn_down", &h, &Mode::Chunks(&vec![1 << g; x.len()])))
            .collect();
        (y, parts)
    }
}
// A tiny linear router fit on 32 calibration IDs only. Regress each group's
// fraction of the full vector projected along the dense output direction.
fn router(x: &Batch, y: &Batch, parts: &[Batch]) -> Batch {
    let mut w = vec![vec![0.0f32; H]; 4];
    let unit: Batch = x[..TRAIN]
        .iter()
        .map(|v| norm(v, &vec![1.0; H], 0.))
        .collect();
    for _ in 0..12 {
        for i in 0..TRAIN {
            for g in 0..4 {
                let target = dot(&y[i], &parts[g][i]) / dot(&y[i], &y[i]);
                let error = target - dot(&unit[i], &w[g]);
                for (a, b) in w[g].iter_mut().zip(&unit[i]) {
                    *a += 0.5 * error * b / (H as f32);
                }
            }
        }
    }
    w
}
fn masks(w: &Batch, x: &Batch, k: usize) -> Vec<u8> {
    x.iter()
        .map(|v| {
            let s = w.iter().map(|u| dot(u, v)).collect::<Vec<_>>();
            let mut order = [0usize, 1, 2, 3];
            order.sort_by(|&a, &b| s[b].total_cmp(&s[a]));
            order[..k].iter().fold(0, |m, g| m | (1 << g))
        })
        .collect()
}
fn sum_parts(parts: &[Batch], i: usize, mask: u8) -> Vec<f32> {
    let mut out = vec![0.; H];
    for (g, part) in parts.iter().enumerate() {
        if (mask & (1 << g)) != 0 {
            for (o, v) in out.iter_mut().zip(&part[i]) {
                *o += v;
            }
        }
    }
    out
}

fn median(mut v: Vec<f64>) -> f64 {
    assert_eq!(v.len(), TEST);
    v.sort_by(f64::total_cmp);
    (v[TEST / 2 - 1] + v[TEST / 2]) / 2.0
}
struct Reference<'a> {
    ids: &'a [usize],
    y: &'a [Vec<f32>],
    parts: &'a [Batch],
    post: &'a [f32],
    resid: &'a [Vec<f32>],
}
impl Reference<'_> {
    fn report(&self, mode: &str, pred: &Batch, routes: &[u8]) {
        assert_eq!(pred.len(), TEST);
        assert_eq!(routes.len(), TEST);
        let mut errors = Vec::new();
        let mut cosines = Vec::new();
        let mut out_errors = Vec::new();
        for (i, estimate) in pred.iter().enumerate() {
            let expected = &self.y[i + TRAIN];
            let (err, cos) = ratio(expected, estimate);
            let final_vec = |v: &[f32]| plus(&norm(v, self.post, 1e-8), &self.resid[i + TRAIN]);
            let (after, _) = ratio(&final_vec(expected), &final_vec(estimate));
            if mode == "clone_top1" {
                assert_eq!(expected, estimate);
            }
            if mode == "parts_top4" {
                assert!(err < 1e-4);
            }
            if mode.starts_with("parts_") {
                assert_eq!(*estimate, sum_parts(self.parts, i + TRAIN, routes[i]));
            }
            println!(
                "sample,{mode},{},{},{err:.10},{cos:.10},{after:.10}",
                self.ids[i + TRAIN],
                routes[i]
            );
            errors.push(err);
            cosines.push(cos);
            out_errors.push(after);
        }
        println!(
            "summary,{mode},{TEST},-,{:.10},{:.10},{:.10}",
            median(errors),
            median(cosines),
            median(out_errors)
        );
    }
}
fn main() {
    let mut model = Model::open(&std::env::args().nth(1).unwrap());
    let ids = (0..TRAIN + TEST)
        .map(|i| (157 + 3797 * i) % 199999)
        .collect::<Vec<_>>();
    println!(
        "calibration_ids={:?} test_ids={:?}",
        &ids[..TRAIN],
        &ids[TRAIN..]
    );
    let (x, resid) = model.ffn_input(&ids);
    let (y, parts) = model.dense_and_parts(&x);
    let post = model.floats("post_ffw_norm");
    let reference = Reference {
        ids: &ids,
        y: &y,
        parts: &parts,
        post: &post,
        resid: &resid,
    };
    let w = router(&x, &y, &parts);
    let test = x[TRAIN..].to_vec();
    println!("kind,mode,token_id_or_n,bit_mask,ffn_relative_l2,ffn_cosine,block_relative_l2");
    let routes = masks(&w, &test, 1);
    let pred = model.evaluate(&test, &Mode::Clones(&routes));
    reference.report("clone_top1", &pred, &routes);
    for k in 1..=4 {
        let routes = masks(&w, &test, k);
        let pred = model.evaluate(&test, &Mode::Chunks(&routes));
        reference.report(&format!("parts_top{k}"), &pred, &routes);
        if k == 4 {
            continue;
        }
        // Oracle: computes all groups, then chooses the subset closest to dense. Not an executable speedup.
        let best: Vec<u8> = (TRAIN..TRAIN + TEST)
            .map(|i| {
                (1u8..16)
                    .filter(|m| m.count_ones() == k as u32)
                    .map(|m| {
                        let y0 = sum_parts(&parts, i, m);
                        (m, ratio(&y[i], &y0).0)
                    })
                    .min_by(|a, b| a.1.total_cmp(&b.1))
                    .unwrap()
                    .0
            })
            .collect();
        let ideal = best
            .iter()
            .enumerate()
            .map(|(i, &m)| sum_parts(&parts, TRAIN + i, m))
            .collect();
        reference.report(&format!("oracle_top{k}"), &ideal, &best);
    }
}
