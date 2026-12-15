#[cfg(windows)]
use super::vision::NativeLine;
#[cfg(windows)]
use windows::{
    Graphics::Imaging::{BitmapAlphaMode, BitmapPixelFormat, SoftwareBitmap},
    Media::Ocr::OcrEngine,
    Storage::Streams::{Buffer, DataReader, DataWriter},
};

#[cfg(windows)]
pub(super) async fn scan(image: &image::DynamicImage) -> Option<anyhow::Result<Vec<NativeLine>>> {
    let limit = OcrEngine::MaxImageDimension().ok()?;
    if image.width() > limit || image.height() > limit {
        return None;
    }
    let bitmap = {
        let mut rgba = image.to_rgba8();
        for p in rgba.pixels_mut() {
            p.0.swap(0, 2);
        }
        let writer = DataWriter::new().ok()?;
        writer.WriteBytes(rgba.as_raw()).ok()?;
        SoftwareBitmap::CreateCopyWithAlphaFromBuffer(
            &writer.DetachBuffer().ok()?,
            BitmapPixelFormat::Bgra8,
            image.width() as i32,
            image.height() as i32,
            BitmapAlphaMode::Ignore,
        )
        .ok()?
    };
    let engine = OcrEngine::TryCreateFromUserProfileLanguages().ok()?;
    let result = engine.RecognizeAsync(&bitmap).ok()?.await.ok()?;
    let lines = result.Lines().ok()?;
    let count = lines.Size().ok()?;
    if let Err(error) = check_line_count(count) {
        return Some(Err(error));
    }
    let mut found = Vec::new();
    for i in 0..count {
        let line = lines.GetAt(i).ok()?;
        let words = line.Words().ok()?;
        let first = words.GetAt(0).ok()?.BoundingRect().ok()?;
        let (mut x, mut y, mut right, mut bottom) = (
            first.X,
            first.Y,
            first.X + first.Width,
            first.Y + first.Height,
        );
        for j in 1..words.Size().ok()? {
            let r = words.GetAt(j).ok()?.BoundingRect().ok()?;
            x = x.min(r.X);
            y = y.min(r.Y);
            right = right.max(r.X + r.Width);
            bottom = bottom.max(r.Y + r.Height);
        }
        let margin = ((bottom - y) * 0.35).ceil().max(3.0);
        let bounds = [
            (x - margin) as u32,
            (y - margin) as u32,
            ((right + margin).ceil() as u32).min(image.width()),
            ((bottom + margin).ceil() as u32).min(image.height()),
        ];
        let raw = String::try_from(line.Text().ok()?).ok()?;
        let verified = (first.Height >= 20.0).then(|| raw.clone());
        found.push(NativeLine {
            raw,
            verified,
            bounds,
            small: first.Height < 20.0,
        });
    }
    let raw: Vec<_> = found.iter().map(|l| l.raw.clone()).collect();
    if raw.iter().any(|line| line.contains(['1', 'l'])) {
        let names = grayscale(&bitmap).and_then(|(pixels, width)| refine(&raw, &pixels, width));
        for (i, line) in found.iter_mut().enumerate() {
            if line.raw.contains(['1', 'l']) && !line.small {
                line.verified = names.as_ref().map(|n| n[i].clone());
            }
        }
    }
    Some(Ok(found))
}

fn check_line_count(count: u32) -> anyhow::Result<()> {
    anyhow::ensure!(
        count <= super::vision::MAX_LINES as u32,
        "Select a smaller area"
    );
    Ok(())
}

#[cfg(windows)]
pub(super) async fn lines(data: &str) -> Option<Vec<(String, String)>> {
    let (image, transparent) =
        super::vision::opaque_input(super::vision::decode_attachment(data).ok()?);
    if transparent {
        return None;
    }
    scan(&image)
        .await?
        .ok()?
        .into_iter()
        .map(|line| Some((line.raw, line.verified?)))
        .collect()
}

#[cfg(windows)]
fn grayscale(bitmap: &SoftwareBitmap) -> Option<(Vec<u8>, usize)> {
    let width = bitmap.PixelWidth().ok()? as u32;
    let len = width.checked_mul(bitmap.PixelHeight().ok()? as u32)?;
    if len == 0 || len > 4_194_304 {
        return None;
    }
    let gray = SoftwareBitmap::Convert(bitmap, BitmapPixelFormat::Gray8).ok()?;
    let buffer = Buffer::Create(len).ok()?;
    gray.CopyToBuffer(&buffer).ok()?;
    let mut pixels = vec![0; len as usize];
    DataReader::FromBuffer(&buffer)
        .ok()?
        .ReadBytes(&mut pixels)
        .ok()?;
    Some((pixels, width as usize))
}

fn runs(len: usize, ink: impl Fn(usize) -> bool) -> Vec<std::ops::Range<usize>> {
    let mut spans = Vec::new();
    let mut start = None;
    for i in 0..=len {
        if i < len && ink(i) {
            start.get_or_insert(i);
        } else if let Some(begin) = start.take() {
            spans.push(begin..i);
        }
    }
    spans
}

// The OCR text and the image must agree on line and glyph boundaries.
fn refine(names: &[String], pixels: &[u8], width: usize) -> Option<Vec<String>> {
    let dark = *pixels.first()? < 128;
    let ink = |x: usize, y: usize| (pixels[y * width + x] < 128) != dark;
    let rows = runs(pixels.len() / width, |y| (0..width).any(|x| ink(x, y)));
    if rows.len() != names.len() {
        return None;
    }
    let mut result = Vec::new();
    for (name, ys) in names.iter().zip(rows) {
        let columns = runs(width, |x| ys.clone().any(|y| ink(x, y)));
        let mut glyphs = columns.into_iter();
        let mut text = String::new();
        for ch in name.chars() {
            if ch.is_whitespace() {
                text.push(ch);
                continue;
            }
            let xs = glyphs.next()?;
            if matches!(ch, 'l' | '1') {
                let filled = |&y: &usize| xs.clone().any(|x| ink(x, y));
                let top = ys.clone().find(filled)?;
                let bottom = ys.clone().rfind(filled)?;
                text.push(letter_or_one(ch, xs.len(), bottom - top + 1, |x, y| {
                    ink(xs.start + x, top + y)
                })?);
            } else {
                text.push(ch);
            }
        }
        if glyphs.next().is_some() {
            return None;
        }
        result.push(text);
    }
    Some(result)
}

// WinRT confuses a flat lowercase L with the sloping flag of a one.
fn letter_or_one(
    raw: char,
    w: usize,
    h: usize,
    ink: impl Fn(usize, usize) -> bool,
) -> Option<char> {
    if h < 20 || w >= h {
        return None;
    }
    let left = |y| (0..w).find(|&x| ink(x, y));
    let count = |y| (0..w).filter(|&x| ink(x, y)).count();
    // A plain sans-serif bar can corroborate a letter but cannot correct a digit.
    if w * 4 <= h {
        return (raw == 'l' && (0..h).all(|y| count(y) * 4 >= w * 3)).then_some(raw);
    }
    let stem = left(h / 2)?;
    if stem * 4 < w || count(h / 2) * 5 > 3 * w {
        return None;
    }
    let (a, b, c) = (left(0)?, left(h / 12)?, left(h / 6)?);
    let foot = count(h - 2) * 4 >= w * 3;
    if a * 3 >= w && a > b && b > c && c < stem && (foot || left(h - 2)? == stem) {
        Some('1')
    } else if foot && a * 5 <= w && b * 5 <= w && c == stem {
        Some('l')
    } else {
        None
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn too_many_lines_is_an_error_not_an_empty_scan() {
        assert!(super::check_line_count(24).is_ok());
        assert!(super::check_line_count(25).is_err());
    }
    use super::*;

    #[test]
    fn distinguishes_flat_and_sloped_caps_only_when_aligned() {
        let mut pixels = vec![255; 32 * 26];
        for y in 0..24 {
            let row = &mut pixels[(y + 1) * 32..][..32];
            let cap = if y < 3 { 0 } else { 6 };
            let flag = if y <= 4 { 6 - y } else { 6 };
            row[1 + cap..11].fill(0);
            row[17 + flag..27].fill(0);
            if y >= 21 {
                row[1..15].fill(0);
                row[17..31].fill(0);
            }
        }
        let read = |name: &str, bitmap: &[u8]| refine(&[name.to_owned()], bitmap, 32);
        for _ in 0..2 {
            assert_eq!(read("1l", &pixels).unwrap(), ["l1"]);
            assert_eq!(read("l 1", &pixels).unwrap(), ["l 1"]);
            assert_eq!(read("I7", &pixels).unwrap(), ["I7"]);
            assert!(read("1l1", &pixels).is_none());
            assert!(read("l", &pixels).is_none());
            pixels.iter_mut().for_each(|p| *p = 255 - *p);
        }
        pixels[22 * 32..].fill(255);
        assert!(read("1l", &pixels).is_none());
        assert!(letter_or_one('l', 6, 12, |_, _| true).is_none());
        assert_eq!(letter_or_one('l', 4, 24, |_, _| true), Some('l'));
        assert!(letter_or_one('1', 4, 24, |_, _| true).is_none());
    }
}
