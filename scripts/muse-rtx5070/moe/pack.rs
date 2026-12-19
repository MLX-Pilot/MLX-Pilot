//! Offline converter for the verified Muse Glimmer 1.5 UD-IQ2_XXS GGUF, little endian.
use std::{
    collections::HashSet,
    env,
    fs::{self, File, OpenOptions},
    io::{self, BufWriter, Cursor, Read, Seek, SeekFrom, Write},
    path::Path,
};
const N: usize = 52;
const H: usize = 6656;
const FF: usize = 19968;
const E: usize = 13;
const B: usize = 256;
const G: usize = FF / B;
const D: usize = FF / E;
type Input<'a> = Cursor<&'a [u8]>;
fn n32(s: &mut Input) -> u32 {
    let mut x = [0; 4];
    s.read_exact(&mut x).unwrap();
    u32::from_le_bytes(x)
}
fn n64(s: &mut Input) -> usize {
    let mut x = [0; 8];
    s.read_exact(&mut x).unwrap();
    u64::from_le_bytes(x) as usize
}
fn name(s: &mut Input) -> String {
    let n = n64(s);
    assert!(n < 1_048_576);
    let mut buf = vec![0; n];
    s.read_exact(&mut buf).unwrap();
    String::from_utf8(buf).unwrap()
}
fn skip(s: &mut Input, t: u32) {
    let len = match t {
        0 | 1 | 7 => 1,
        2 | 3 => 2,
        4..=6 => 4,
        8 => n64(s),
        9 => {
            let ty = n32(s);
            assert_ne!(ty, 9);
            let len = n64(s);
            assert!(len < 10_000_000);
            for _ in 0..len {
                skip(s, ty)
            }
            return;
        }
        10..=12 => 8,
        _ => panic!("unknown GGUF type"),
    };
    let p = s.position() as usize;
    assert!(len <= s.get_ref().len() - p);
    s.set_position((p + len) as u64);
}
fn u32v(out: &mut Vec<u8>, v: usize) {
    out.extend(u32::try_from(v).unwrap().to_le_bytes())
}
fn u64v(out: &mut Vec<u8>, v: usize) {
    out.extend((v as u64).to_le_bytes())
}
fn text(out: &mut Vec<u8>, s: &str) {
    u64v(out, s.len());
    out.extend(s.as_bytes())
}
fn key(out: &mut Vec<u8>, s: &str, n: usize) {
    text(out, s);
    u32v(out, 4);
    u32v(out, n)
}
fn aligned(x: usize) -> usize {
    (x + 31) & !31
}
fn unit(ty: u32) -> usize {
    match ty {
        11 => 110,
        12 => 144,
        13 => 176,
        16 => 66,
        18 => 98,
        21 => 110,
        22 => 82,
        _ => panic!("Unexpected type {ty}"),
    }
}
#[derive(Clone)]
struct Tensor {
    label: String,
    dims: Vec<usize>,
    ty: u32,
    offset: usize,
}
impl Tensor {
    fn size(&self) -> usize {
        let n: usize = self.dims.iter().product();
        if self.ty == 0 {
            n * 4
        } else {
            assert_eq!(self.dims[0] % B, 0);
            (n / B) * unit(self.ty)
        }
    }
    fn push(&self, out: &mut Vec<u8>) {
        text(out, &self.label);
        u32v(out, self.dims.len());
        for d in &self.dims {
            u64v(out, *d)
        }
        u32v(out, self.ty as usize);
        u64v(out, self.offset)
    }
}
fn block_name(s: &str) -> Option<(usize, &str)> {
    let (i, k) = s.strip_prefix("blk.")?.split_once('.')?;
    let layer: usize = i.parse().unwrap();
    assert!(layer < N);
    Some((layer, k))
}
fn floats(p: &Path, key: &str, i: usize, n: usize) -> Vec<u8> {
    let b = fs::read(p.join(format!("{key}-{i}.bin"))).unwrap();
    assert_eq!(b.len(), n * 4);
    assert!(
        b.as_chunks::<4>()
            .0
            .iter()
            .all(|x| f32::from_le_bytes(*x).is_finite())
    );
    b
}
fn perm(p: &Path, i: usize) -> Vec<usize> {
    let b = fs::read(p.join(format!("perm-{i}.bin"))).unwrap();
    let v: Vec<_> = b
        .as_chunks::<4>()
        .0
        .iter()
        .map(|a| u32::from_le_bytes(*a) as usize)
        .collect();
    assert_eq!(b.len(), 4 * G);
    let mut sorted = v.clone();
    sorted.sort_unstable();
    assert_eq!(sorted, (0..G).collect::<Vec<_>>());
    v
}
fn split_down(buf: &[u8], rows: usize, block: usize, order: &[usize], pair: bool) -> Vec<u8> {
    let groups = order.len();
    let mut out = Vec::with_capacity(buf.len());
    assert_eq!(buf.len(), groups * rows * block);
    let (shared, routed) = order.split_at(if pair { G - 2 } else { 0 });
    for chunk in std::iter::once(shared).chain(routed.chunks_exact(if pair { 1 } else { G / E })) {
        for r in 0..rows {
            for &j in chunk {
                let a = (r * groups + j) * block;
                out.extend_from_slice(&buf[a..a + block])
            }
        }
    }
    assert_eq!(buf.len(), out.len());
    out
}
fn write_model(
    src: &Path,
    router: &Path,
    dst: &Path,
    active: usize,
    sparse: usize,
    gains: Option<&Path>,
) -> io::Result<()> {
    let pair = active == 0;
    let ne = if pair { 2 } else { E };
    let width = if pair { B } else { D };
    assert!(active <= E && sparse <= N);
    let mut f = File::open(src)?;
    let len = f.metadata()?.len() as usize;
    assert_eq!(len, 10_740_580_128, "verify source hash and quant");
    let mut hdr = vec![0; 24 * 1024 * 1024];
    f.read_exact(&mut hdr)?;
    let mut s = Cursor::new(hdr.as_slice());
    assert_eq!(&hdr[..4], b"GGUF");
    s.set_position(4);
    assert_eq!(n32(&mut s), 3);
    let count = n64(&mut s);
    let nmeta = n64(&mut s);
    assert_eq!(count, 731);
    assert!(nmeta < 1000);
    let mut arch = false;
    for _ in 0..nmeta {
        let k = name(&mut s);
        let t = n32(&mut s);
        assert!(!k.starts_with("pilot.") && !k.starts_with("muse-glimmer.expert"));
        if k == "general.architecture" {
            assert_eq!(t, 8);
            assert_eq!(name(&mut s), "muse-glimmer");
            arch = true
        } else if k == "general.alignment" {
            assert_eq!(t, 4);
            assert_eq!(n32(&mut s), 32)
        } else {
            skip(&mut s, t)
        }
    }
    assert!(arch);
    let mut out = hdr[..8].to_vec();
    u64v(&mut out, count + (if pair { 5 } else { 2 }) * N);
    u64v(&mut out, nmeta + 4);
    out.extend(&hdr[24..s.position() as usize]);
    key(
        &mut out,
        "pilot.muse.additive_partition",
        if pair { 2 } else { 1 },
    );
    key(&mut out, "muse-glimmer.expert_count", ne);
    key(&mut out, "muse-glimmer.expert_feed_forward_length", width);
    text(&mut out, "muse-glimmer.expert_used_count");
    u32v(&mut out, 9);
    u32v(&mut out, 4);
    u64v(&mut out, N);
    let mut policy = [ne; N];
    if pair {
        assert!(sparse == 0 || sparse == N);
        if sparse == N {
            policy.fill(1)
        }
    } else {
        let mut sensitivity = fs::read_to_string(router.join("sensitivity.txt"))?
            .lines()
            .enumerate()
            .map(|(i, x)| (i, x.parse::<f64>().unwrap()))
            .collect::<Vec<_>>();
        assert_eq!(sensitivity.len(), N);
        assert!(sensitivity.iter().all(|e| (0.0..=1.0).contains(&e.1)));
        sensitivity.sort_by(|a, b| a.1.total_cmp(&b.1));
        for &(i, _) in &sensitivity[..sparse] {
            policy[i] = active
        }
    }
    for k in policy {
        u32v(&mut out, k)
    }
    let mut tensors = Vec::new();
    let mut seen = HashSet::new();
    for _ in 0..count {
        let label = name(&mut s);
        assert!(seen.insert(label.clone()));
        let nd = n32(&mut s);
        assert!((1..=4).contains(&nd), "{label} {nd}");
        let dims = (0..nd)
            .map(|_| {
                let n = n64(&mut s);
                assert!((1..=300000).contains(&n));
                n
            })
            .collect();
        let ty = n32(&mut s);
        let offset = n64(&mut s);
        tensors.push(Tensor {
            label,
            dims,
            ty,
            offset,
        });
    }
    tensors.sort_by_key(|t| t.offset);
    let origin = aligned(s.position() as usize);
    let mut pos = 0;
    let mut converted = 0;
    for t in &tensors {
        assert_eq!(pos, t.offset);
        pos = aligned(pos + t.size());
        let mut new = t.clone();
        if let Some((layer, k)) = block_name(&t.label)
            && matches!(k, "ffn_up.weight" | "ffn_down.weight" | "ffn_gate.weight")
        {
            assert_ne!(t.ty, 0);
            let down = k == "ffn_down.weight";
            assert!(t.dims.len() >= 2 && t.dims[2..].iter().all(|&n| n == 1));
            assert_eq!(t.dims[..2], if down { vec![FF, H] } else { vec![H, FF] });
            new.label = format!("blk.{layer}.{}_exps.weight", k.trim_end_matches(".weight"));
            new.dims = if down {
                vec![width, H, ne]
            } else {
                vec![H, width, ne]
            };
            if pair {
                let mut shared = t.clone();
                shared.dims = if down {
                    vec![FF - 2 * B, H]
                } else {
                    vec![H, FF - 2 * B]
                };
                assert_eq!(aligned(shared.size()), shared.size());
                shared.push(&mut out);
                new.offset += shared.size();
            }
            assert_eq!(new.offset + new.size(), t.offset + t.size());
            converted += 1;
        }
        new.push(&mut out);
    }
    assert_eq!(origin + pos, len);
    assert_eq!(converted, 3 * N);
    let mut extra = Vec::new();
    let mut perms = vec![];
    for i in 0..N {
        perms.push(perm(router, i));
        for (part, key, dims) in [
            ("weight", "router", vec![H, ne]),
            ("bias", "bias", vec![ne]),
        ] {
            let buf = floats(router, key, i, dims.iter().product());
            Tensor {
                label: format!("blk.{i}.ffn_gate_inp.{part}"),
                dims,
                ty: 0,
                offset: pos + extra.len(),
            }
            .push(&mut out);
            extra.extend(buf);
            extra.resize(aligned(extra.len()), 0)
        }
    }
    out.resize(aligned(out.len()), 0);
    let expected = out.len() + pos + extra.len();
    println!(
        "input {len}, tensors {count}, converted {converted}, payload {pos}, output {expected}, policy {policy:?}"
    );
    let mut w = BufWriter::with_capacity(
        2 * 1024 * 1024,
        OpenOptions::new().write(true).create_new(true).open(dst)?,
    );
    w.write_all(&out)?;
    let mut scaled = 0;
    for t in tensors {
        f.seek(SeekFrom::Start((t.offset + origin) as u64))?;
        match block_name(&t.label) {
            Some((i, "ffn_gate.weight" | "ffn_up.weight")) => {
                let mut buf = vec![0; t.size()];
                f.read_exact(&mut buf)?;
                let n = t.size() / G;
                for &j in &perms[i] {
                    w.write_all(&buf[j * n..(j + 1) * n])?
                }
            }
            Some((i, "ffn_down.weight")) => {
                let mut buf = vec![0; t.size()];
                f.read_exact(&mut buf)?;
                w.write_all(&split_down(&buf, H, unit(t.ty), &perms[i], pair))?
            }
            Some((i, "post_ffw_norm.weight")) if gains.is_some() => {
                assert_eq!(t.ty, 0);
                assert_eq!(t.size(), H * 4);
                for &a in floats(gains.unwrap(), "gain", i, H).as_chunks::<4>().0 {
                    let g = f32::from_le_bytes(a);
                    assert!((0.4..=1.6).contains(&g));
                    let mut b = [0; 4];
                    f.read_exact(&mut b)?;
                    w.write_all(&(f32::from_le_bytes(b) * g).to_le_bytes())?
                }
                scaled += 1;
            }
            _ => {
                let n = t.size() as u64;
                assert_eq!(io::copy(&mut (&mut f).take(n), &mut w)?, n)
            }
        }
        w.write_all(&[0; 32][..aligned(t.size()) - t.size()])?;
    }
    assert_eq!(scaled, if gains.is_some() { N } else { 0 });
    w.write_all(&extra)?;
    w.flush()?;
    w.get_ref().sync_all()?;
    assert_eq!(w.get_ref().metadata()?.len(), expected as u64);
    println!("OK: {scaled} distilled norms");
    Ok(())
}
fn main() -> io::Result<()> {
    let args: Vec<String> = env::args().collect();
    assert!(
        (6..=7).contains(&args.len()),
        "pack input.gguf routers dest.gguf (k|pair) sparse_layers [gains]"
    );
    write_model(
        Path::new(&args[1]),
        Path::new(&args[2]),
        Path::new(&args[3]),
        if args[4] == "pair" {
            0
        } else {
            let k = args[4].parse().unwrap();
            assert!(k > 0);
            k
        },
        args[5].parse().unwrap(),
        args.get(6).map(Path::new),
    )
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn down_expert_row_layout() {
        let bytes = (0..(G * 2) as u8).collect::<Vec<_>>();
        let order = (0..G).rev().collect::<Vec<_>>();
        let p = split_down(&bytes, 2, 1, &order, false);
        let pair = split_down(&bytes, 2, 1, &order, true);
        assert_eq!(
            pair[0..G - 2],
            bytes[2..G].iter().rev().copied().collect::<Vec<_>>()
        );
        assert_eq!(&pair[2 * G - 4..], &[1, G as u8 + 1, 0, G as u8]);
        for e in 0..E {
            for r in 0..2 {
                for c in 0..6 {
                    assert_eq!(p[(e * 2 + r) * 6 + c], (r * G + order[6 * e + c]) as u8)
                }
            }
        }
    }
}
