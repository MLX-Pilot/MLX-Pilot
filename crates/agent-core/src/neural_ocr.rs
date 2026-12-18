//! Local line transcription. Scores rank suggestions and never authorize file access.

#[derive(Debug, Clone)]
pub struct Recognition {
    pub text: String,
    pub min_score: f32,
}

#[cfg(all(
    windows,
    target_env = "msvc",
    any(target_arch = "x86_64", target_arch = "aarch64")
))]
mod ppocr;

#[cfg(not(all(
    windows,
    target_env = "msvc",
    any(target_arch = "x86_64", target_arch = "aarch64")
)))]
mod ppocr {
    pub fn installed(_: &std::path::Path) -> bool {
        false
    }
    pub(super) async fn recognize(
        _: image::RgbImage,
        _: &std::path::Path,
        _: bool,
    ) -> anyhow::Result<super::Recognition> {
        anyhow::bail!("Local neural OCR unavailable on this platform")
    }
}

pub use ppocr::installed;

/// Read a single line using the app's private cache, never a user-selected workspace.
pub async fn recognize(
    line: image::RgbImage,
    cache_dir: &std::path::Path,
) -> anyhow::Result<Recognition> {
    ppocr::recognize(line, cache_dir, true).await
}

/// Never initiate an asset download from an Agent turn or while offline.
pub async fn recognize_cached(
    line: image::RgbImage,
    cache_dir: &std::path::Path,
) -> anyhow::Result<Recognition> {
    ppocr::recognize(line, cache_dir, false).await
}
