use base64::{engine::general_purpose::STANDARD, Engine};
use windows::{
    Graphics::Imaging::{BitmapAlphaMode, BitmapDecoder, BitmapPixelFormat},
    Media::Ocr::OcrEngine,
    Storage::Streams::{DataWriter, InMemoryRandomAccessStream},
};

pub(super) async fn lines(data: &str) -> Option<Vec<String>> {
    let bytes = STANDARD.decode(data).ok()?;
    let stream = InMemoryRandomAccessStream::new().ok()?;
    let writer = DataWriter::CreateDataWriter(&stream).ok()?;
    writer.WriteBytes(&bytes).ok()?;
    if writer.StoreAsync().ok()?.await.ok()? as usize != bytes.len() {
        return None;
    }
    writer.DetachStream().ok()?;
    stream.Seek(0).ok()?;

    let decoder = BitmapDecoder::CreateAsync(&stream).ok()?.await.ok()?;
    let limit = OcrEngine::MaxImageDimension().ok()?;
    if decoder.PixelWidth().ok()? > limit || decoder.PixelHeight().ok()? > limit {
        return None;
    }
    let bitmap = decoder
        .GetSoftwareBitmapConvertedAsync(BitmapPixelFormat::Bgra8, BitmapAlphaMode::Ignore)
        .ok()?
        .await
        .ok()?;
    let engine = OcrEngine::TryCreateFromUserProfileLanguages().ok()?;
    let result = engine.RecognizeAsync(&bitmap).ok()?.await.ok()?;
    let lines = result.Lines().ok()?;
    (0..lines.Size().ok()?)
        .map(|i| String::try_from(lines.GetAt(i).ok()?.Text().ok()?).ok())
        .collect()
}
