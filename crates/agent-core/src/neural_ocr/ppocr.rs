use super::Recognition;
use anyhow::{ensure, Context, Result};
use image::RgbImage;
use ort::{
    logging::LogLevel,
    session::{RunOptions, Session},
    value::Tensor,
};
use sha2::{Digest, Sha256};
use std::{io::ErrorKind, path::Path, sync::Arc, time::Duration};
use tokio::{
    io::AsyncReadExt,
    sync::{Mutex, OnceCell},
    task::spawn_blocking,
    time::timeout,
};

const SOURCE: &str = "https://huggingface.co/PaddlePaddle/PP-OCRv6_small_rec_onnx/resolve/b8f84f0b80c529de40b4fbb3544b84fa7233a513";
const HEIGHT: usize = 48;
const MAX_WIDTH: usize = 3200;
const CLASSES: usize = 18710;
const FOLDER: &str = "pp-ocrv6-small-b8f84f0b";
const MODEL_SIZE: usize = 21_159_378;
const DICTIONARY_SIZE: usize = 150_579;

struct Model {
    session: Session,
    chars: Vec<char>,
}

static MODEL: OnceCell<Arc<Mutex<Model>>> = OnceCell::const_new();

// Dropping a Tokio blocking task alone cannot stop an in-flight native inference.
struct CancelRun(Arc<RunOptions>);

impl Drop for CancelRun {
    fn drop(&mut self) {
        let _ = self.0.terminate();
    }
}

/// Fast availability check. Both SHA-256 digests are verified before constructing a session.
pub fn installed(cache: &Path) -> bool {
    let dir = cache.join(FOLDER);
    [
        ("inference.yml", DICTIONARY_SIZE),
        ("inference.onnx", MODEL_SIZE),
    ]
    .iter()
    .all(|(name, size)| {
        dir.join(name)
            .metadata()
            .is_ok_and(|m| m.is_file() && m.len() == *size as u64)
    })
}

pub(super) async fn recognize(line: RgbImage, cache: &Path, download: bool) -> Result<Recognition> {
    ensure!(download || installed(cache), "Neural OCR is not installed");
    let pixels = u64::from(line.width()) * u64::from(line.height());
    ensure!((1..=8_000_000).contains(&pixels), "Invalid OCR image size");
    let model = timeout(
        Duration::from_secs(45),
        MODEL.get_or_try_init(|| load(cache, download)),
    )
    .await??;
    timeout(Duration::from_secs(2), async {
        let mut model = model.clone().lock_owned().await;
        let guard = CancelRun(Arc::new(RunOptions::new()?));
        let options = guard.0.clone();
        spawn_blocking(move || model.predict(&line, &options)).await?
    })
    .await?
}

async fn load(cache: &Path, download: bool) -> Result<Arc<Mutex<Model>>> {
    let dir = cache.join(FOLDER);
    if download {
        tokio::fs::create_dir_all(&dir).await?;
    }
    let dictionary = asset(
        &dir,
        "inference.yml",
        DICTIONARY_SIZE,
        "ab078671bb49f06228eadccd34f1bb501e157f7a047095ffb943ba81512c77d1",
        download,
    )
    .await?;
    let weights = asset(
        &dir,
        "inference.onnx",
        MODEL_SIZE,
        "5435fd747c9e0efe15a96d0b378d5bd157e9492ed8fd80edf08f30d02fa24634",
        download,
    )
    .await?;
    spawn_blocking(move || {
        let chars = dictionary_chars(std::str::from_utf8(&dictionary)?)?;
        let env = ort::init().build()?;
        env.set_log_level(LogLevel::Error);
        let session = Session::builder(&env)?
            .with_intra_threads(2)
            .map_err(ort::Error::<()>::from)?
            .with_inter_threads(1)
            .map_err(ort::Error::<()>::from)?
            .with_log_level(LogLevel::Error)
            .map_err(ort::Error::<()>::from)?
            .commit_from_memory(&weights)?;
        Ok(Arc::new(Mutex::new(Model { session, chars })))
    })
    .await?
}

async fn asset(
    dir: &Path,
    name: &str,
    size: usize,
    hash: &'static str,
    download: bool,
) -> Result<Vec<u8>> {
    let path = dir.join(name);
    let mut bytes = Vec::with_capacity(size);
    let downloaded = match tokio::fs::File::open(&path).await {
        Ok(file) => {
            file.take(size as u64 + 1).read_to_end(&mut bytes).await?;
            false
        }
        Err(e) if download && e.kind() == ErrorKind::NotFound => {
            let mut response = reqwest::Client::builder()
                .https_only(true)
                .connect_timeout(Duration::from_secs(5))
                .timeout(Duration::from_secs(35))
                .build()?
                .get(format!("{SOURCE}/{name}"))
                .send()
                .await?
                .error_for_status()?;
            while let Some(chunk) = response.chunk().await? {
                ensure!(bytes.len() + chunk.len() <= size, "Oversized OCR asset");
                bytes.extend_from_slice(&chunk);
            }
            true
        }
        Err(e) => return Err(e.into()),
    };
    spawn_blocking(move || {
        ensure!(
            bytes.len() == size && format!("{:x}", Sha256::digest(&bytes)) == hash,
            "OCR asset failed integrity verification"
        );
        if downloaded {
            let temp = path.with_extension(uuid::Uuid::new_v4().to_string());
            let result = std::fs::write(&temp, &bytes).and_then(|_| std::fs::rename(&temp, path));
            if let Err(err) = result {
                let _ = std::fs::remove_file(&temp);
                return Err(err.into());
            }
        }
        Ok(bytes)
    })
    .await?
}

// The SHA-pinned dictionary contains one literal or single-quoted scalar per line.
fn dictionary_chars(config: &str) -> Result<Vec<char>> {
    let (_, data) = config
        .split_once("  character_dict:\n")
        .context("Missing character dictionary")?;
    let mut chars = vec!['\0']; // CTC blank.
    for line in data.lines() {
        let field = line
            .strip_prefix("  - ")
            .context("Invalid OCR dictionary")?;
        let value = match field {
            "''''" => "'",
            _ => field
                .strip_prefix('\'')
                .and_then(|s| s.strip_suffix('\''))
                .unwrap_or(field),
        };
        chars.push(value.parse::<char>()?);
    }
    chars.push(' ');
    ensure!(chars.len() == CLASSES, "Wrong OCR dictionary size");
    Ok(chars)
}

impl Model {
    fn predict(&mut self, line: &RgbImage, options: &RunOptions) -> Result<Recognition> {
        let (width, data) = preprocess(line)?;
        let input = Tensor::from_array(([1, 3, HEIGHT, width], data))?;
        let out = self
            .session
            .run_with_options(ort::inputs![input], options)?;
        let (shape, probabilities) = out[0].try_extract_tensor::<f32>()?;
        ensure!(
            matches!(&shape[..], [1, _, n] if *n == CLASSES as i64),
            "Invalid OCR tensor"
        );
        decode(probabilities, &self.chars)
    }
}

fn decode(probabilities: &[f32], chars: &[char]) -> Result<Recognition> {
    let mut text = String::new();
    let mut min_score = 1f32;
    let mut prev = 0;
    for row in probabilities.chunks_exact(chars.len()) {
        let mut best = 0;
        for i in 1..row.len() {
            if row[i] > row[best] {
                best = i;
            }
        }
        if best != 0 && best != prev {
            text.push(chars[best]);
            min_score = min_score.min(row[best]);
        }
        prev = best;
    }
    ensure!(!text.trim().is_empty(), "No text recognized");
    Ok(Recognition { text, min_score })
}

// Preserve bilinear subpixel intensities through BGR normalization. Rounding the enlarged
// image to 8 bits before inference changes the scores of near-identical characters.
fn preprocess(line: &RgbImage) -> Result<(usize, Vec<f32>)> {
    let (w, h) = line.dimensions();
    let bg = line[(0, 0)][1];
    let (mut x0, mut y0, mut x1, mut y1) = (w, h, 0, 0);
    for (x, y, pixel) in line.enumerate_pixels() {
        if pixel[1].abs_diff(bg) > 50 {
            x0 = x0.min(x);
            x1 = x1.max(x + 1);
            y0 = y0.min(y);
            y1 = y1.max(y + 1);
        }
    }
    ensure!(y1 > y0, "Insufficient text contrast");
    let margin = (0.15 * f64::from(y1 - y0)).round_ties_even().max(2.) as u32;
    x0 = x0.saturating_sub(margin);
    y0 = y0.saturating_sub(margin);
    let cw = (x1 + margin).min(w) - x0;
    let ch = (y1 + margin).min(h) - y0;
    let n = (HEIGHT * cw as usize).div_ceil(ch as usize);
    ensure!(n <= MAX_WIDTH, "OCR line too wide");
    let width = n.max(320);
    let mut data = vec![0.; 3 * HEIGHT * width];
    let axis = |i: usize, src: u32, dst: usize, offset: u32| {
        let p = ((i as f64 + 0.5) * src as f64 / dst as f64 - 0.5).clamp(0., (src - 1) as f64);
        (
            offset + p as u32,
            offset + (p as u32 + 1).min(src - 1),
            p.fract(),
        )
    };
    for y in 0..HEIGHT {
        let (top, bottom, dy) = axis(y, ch, HEIGHT, y0);
        for x in 0..n {
            let (left, right, dx) = axis(x, cw, n, x0);
            for c in 0..3 {
                let vertical = |x| {
                    f64::from(line[(x, top)][2 - c]) * (1. - dy)
                        + f64::from(line[(x, bottom)][2 - c]) * dy
                };
                let value = vertical(left) * (1. - dx) + vertical(right) * dx;
                data[(c * HEIGHT + y) * width + x] = value as f32 / 127.5 - 1.;
            }
        }
    }
    Ok((width, data))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::neural_ocr::{recognize, recognize_cached};
    use image::Rgb;

    #[test]
    fn ctc_repeats_require_a_blank_and_keep_minimum_emitted_score() {
        let scores = [0.01, 0.99, 0.4, 0.6, 1., 0., 0.1, 0.9];
        let result = decode(&scores, &['\0', '1']).unwrap();
        assert_eq!(result.text, "11");
        assert_eq!(result.min_score, 0.9);
        assert!(decode(&[1., 0.], &['\0', 'x']).is_err());
    }

    #[test]
    fn line_input_is_bgr_interpolated_and_zero_padded() {
        let mut image = RgbImage::new(2, 2);
        image[(1, 1)] = Rgb([255, 128, 0]);
        let (width, pixels) = preprocess(&image).unwrap();
        assert_eq!(width, 320);
        let bottom_ray = 47 * width;
        let plane = HEIGHT * width;
        assert_eq!(pixels[bottom_ray + 47], -1.);
        assert_eq!(pixels[plane + bottom_ray + 47], 128. / 127.5 - 1.);
        assert_eq!(pixels[2 * plane + bottom_ray + 47], 1.);
        assert_eq!(pixels[2 * plane + bottom_ray + 48], 0.);
        assert!((pixels[2 * plane + bottom_ray + 24] - 1. / 24.).abs() < 1e-6);
        assert!(preprocess(&RgbImage::new(8, 8)).is_err());
        let mut wide = RgbImage::new(1000, 3);
        wide[(1, 1)] = Rgb([255; 3]);
        wide[(999, 1)] = Rgb([255; 3]);
        assert!(preprocess(&wide).is_err());
    }

    #[tokio::test]
    async fn cached_only_never_downloads_or_trusts_a_corrupt_asset() {
        let temp = tempfile::tempdir().unwrap();
        let path = temp.path();
        let err = recognize_cached(RgbImage::new(10, 10), path)
            .await
            .unwrap_err();
        assert!(err.to_string().contains("not installed"));
        assert!(!path.join(FOLDER).exists());
        assert!(asset(path, "missing", 1, "", false).await.is_err());
        std::fs::write(path.join("model"), [0; 10]).unwrap();
        let err = asset(path, "model", 10, "", true).await.unwrap_err();
        assert!(err.to_string().contains("integrity"));
        assert_eq!(std::fs::read(path.join("model")).unwrap(), [0; 10]);
    }

    #[tokio::test]
    #[ignore = "downloads pinned PP-OCRv6 Small assets and requires MLX_OCR_TEST_IMAGE and MLX_OCR_TEST_LABEL"]
    async fn real_line_download_then_offline() -> Result<()> {
        let sample = image::open(std::env::var("MLX_OCR_TEST_IMAGE")?)?.into_rgb8();
        let label = std::env::var("MLX_OCR_TEST_LABEL")?;
        let cache = tempfile::tempdir()?;
        let first = recognize(sample.clone(), cache.path()).await?;
        assert_eq!(first.text, label);
        assert!(installed(cache.path()));
        let second = recognize_cached(sample, cache.path()).await?;
        assert_eq!(second.text, first.text);
        assert_eq!(first.min_score, second.min_score);
        Ok(())
    }
}
