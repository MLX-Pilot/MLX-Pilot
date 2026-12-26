use super::{io_error, unavailable, ProviderError, RELEASE};
use futures_util::StreamExt;
use serde_json::Value;
use sha2::{Digest, Sha256};
use std::io;
use std::path::{Component, Path, PathBuf};
use std::time::Duration;
use tokio::io::AsyncWriteExt;

const DOWNLOADS: &str = "https://github.com/Niko1221/Strata/releases/download";
const CONTROL: &str = if super::WINDOWS_X64 {
    "0.1.89"
} else {
    "0.1.82"
};

pub(super) fn feed_url() -> String {
    format!("{DOWNLOADS}/{RELEASE}/{}", FEED.name)
}

pub(super) struct Asset {
    name: &'static str,
    pub(super) bytes: u64,
    pub(super) sha256: &'static str,
}

impl Asset {
    async fn download_to(&self, folder: &Path) -> Result<PathBuf, ProviderError> {
        self.download_from(folder, &format!("{DOWNLOADS}/{RELEASE}/{}", self.name))
            .await
    }

    async fn download_from(&self, folder: &Path, url: &str) -> Result<PathBuf, ProviderError> {
        let client = reqwest::Client::builder()
            .https_only(true)
            .timeout(Duration::from_secs(900))
            .build()
            .map_err(|error| unavailable(format!("Configure Strata download: {error}")))?;
        let response = client
            .get(url)
            .send()
            .await
            .and_then(reqwest::Response::error_for_status)
            .map_err(|error| unavailable(format!("Download Strata {}: {error}", self.name)))?;
        let file = folder.join(self.name);
        let mut output = tokio::fs::File::create(&file)
            .await
            .map_err(io_error("Create Strata download staging file"))?;
        let mut received = 0u64;
        let mut digest = Sha256::new();
        let mut stream = response.bytes_stream();
        while let Some(chunk) = stream.next().await {
            let chunk = chunk.map_err(|error| {
                unavailable(format!("Read Strata {} download: {error}", self.name))
            })?;
            received += chunk.len() as u64;
            if received > self.bytes {
                return Err(unavailable(format!(
                    "Strata {} exceeded its published size",
                    self.name
                )));
            }
            output
                .write_all(&chunk)
                .await
                .map_err(io_error("Write Strata download"))?;
            digest.update(&chunk);
        }
        if received != self.bytes || format!("{:x}", digest.finalize()) != self.sha256 {
            return Err(unavailable(format!(
                "Strata {} failed SHA-256 or size verification",
                self.name
            )));
        }
        output
            .sync_all()
            .await
            .map_err(io_error("Flush Strata download"))?;
        Ok(file)
    }
}

pub(super) fn control_asset() -> Option<Asset> {
    let (name, bytes, sha256) = match (std::env::consts::OS, std::env::consts::ARCH) {
        ("windows", "x86_64") => (
            "strata-control-0.1.89-windows-x86_64.zip",
            64_031_496,
            "602ee382f29b16cde739b5c5712222337a727c2994481b2fdb2a993a894f128a",
        ),
        ("linux", "x86_64") => (
            "strata-control-0.1.82-linux-x86_64.tar.gz",
            96800748,
            "3a10b3950841a2cee7ac68306800225d0998bb2e80418929f0db58f047f2b3fa",
        ),
        ("macos", "aarch64") => (
            "strata-control-0.1.82-macos-arm64.tar.gz",
            43972019,
            "74275599041b377ea519690dbffa21db7af752bc23e0f4a12238e056403adf71",
        ),
        _ => return None,
    };
    Some(Asset {
        name,
        bytes,
        sha256,
    })
}

// The native Qwen4 vision pack is shared by both generations of weights.
pub(super) const QWEN4_VISION: Asset = Asset {
    name: "Qwen4-35B-A3B-Vision.strata",
    bytes: 893_190_144,
    sha256: "950cf1924f70cc7022d77a8608e2530441c877c4668095571392ded39f2005b0",
};
const QWEN4_VISION_URL: &str = concat!(
    "https://huggingface.co/strata-engine/Qwen4-35B-A3B-Strata/resolve/",
    "7075570aadec5c33168c9295521d032bc2b83c48/Qwen4-35B-A3B-Vision.strata"
);

pub(super) fn qwen4_vision_path(directory: &Path) -> Option<PathBuf> {
    let path = super::confined_file(directory, &directory.join(QWEN4_VISION.name))?;
    (std::fs::metadata(&path).ok()?.len() == QWEN4_VISION.bytes).then_some(path)
}

pub(super) async fn install_qwen4_vision(root: &Path, model: &Path) -> Result<(), ProviderError> {
    let target = root.join("data/models/qwen4-35b-a3b");
    for directory in model
        .parent()
        .into_iter()
        .chain(std::iter::once(target.as_path()))
    {
        let path = directory.join(QWEN4_VISION.name);
        if std::fs::symlink_metadata(&path).is_ok_and(|info| !info.is_file()) {
            return Err(unavailable(
                "The Qwen4 vision component must be a regular file",
            ));
        }
    }
    let existing = model
        .parent()
        .and_then(qwen4_vision_path)
        .or_else(|| qwen4_vision_path(&target));
    if let Some(path) = existing {
        let verified = tokio::task::spawn_blocking(move || {
            let mut input = std::fs::File::open(path)?;
            let mut hash = Sha256::new();
            let bytes = io::copy(&mut input, &mut hash)?;
            Ok::<_, io::Error>(
                bytes == QWEN4_VISION.bytes
                    && format!("{:x}", hash.finalize()) == QWEN4_VISION.sha256,
            )
        })
        .await
        .map_err(|error| unavailable(format!("Vision integrity worker ended: {error}")))?
        .map_err(io_error("Validate the Qwen4 vision sidecar"))?;
        return if verified {
            Ok(())
        } else {
            Err(unavailable(
                "The existing Qwen4 vision sidecar failed SHA-256 verification",
            ))
        };
    }
    tokio::fs::create_dir_all(&target)
        .await
        .map_err(io_error("Create the managed Qwen4 model folder"))?;
    let path = target.join(QWEN4_VISION.name);
    if tokio::fs::symlink_metadata(&path).await.is_ok() {
        return Err(unavailable(
            "The managed Qwen4 vision sidecar is incomplete",
        ));
    }
    if fs2::available_space(&target).is_ok_and(|bytes| bytes < QWEN4_VISION.bytes) {
        return Err(unavailable(
            "Not enough disk space to install the Qwen4 vision sidecar",
        ));
    }
    let staging =
        tempfile::tempdir_in(&target).map_err(io_error("Stage the Qwen4 vision sidecar"))?;
    let file = QWEN4_VISION
        .download_from(staging.path(), QWEN4_VISION_URL)
        .await?;
    // Link atomically without replacing an asset installed by another process.
    tokio::fs::hard_link(file, path)
        .await
        .map_err(io_error("Activate the verified Qwen4 vision sidecar"))
}

pub(super) const FEED: Asset = if super::WINDOWS_X64 {
    Asset {
        name: "strata-feed.json",
        bytes: 71_965,
        sha256: "20ce54b25060fc396cab0534047ca08b620e32202a6376fa2ca600273d8bac2b",
    }
} else {
    Asset {
        name: "strata-feed.json",
        bytes: 61555,
        sha256: "9c04eb86b1c9318d84bf6f3fd5648b6873e342831dac7865d7e0ed7508f90d56",
    }
};
const SIGNATURE: Asset = if super::WINDOWS_X64 {
    Asset {
        name: "strata-feed.json.sig",
        bytes: 151,
        sha256: "a7f141754008bdb49bd3cbe73afc4b0a06cc2cf5116854fb7fd2eaa9e96c8dcf",
    }
} else {
    Asset {
        name: "strata-feed.json.sig",
        bytes: 151,
        sha256: "823d2925090e25dc5f7693796181aacb48b1f641412ef58abcd7cee1b0576227",
    }
};
const LICENSE: Asset = Asset {
    name: "STRATA-LICENSE.txt",
    bytes: 1093,
    sha256: "949b9b0aada7476006469e58ee4ffb0e0f68c2d9137e90a356757b61a09d37f0",
};
const LICENSE_URL: &str = if super::WINDOWS_X64 {
    "https://raw.githubusercontent.com/Niko1221/Strata/7c98495a367b22cd968bb46f0a474058dbaf377b/LICENSE"
} else {
    "https://raw.githubusercontent.com/Niko1221/Strata/5b5df5c206da229f3b68069034b8f85d7eff482b/LICENSE"
};

pub(super) fn python_path(control: &Path) -> PathBuf {
    control.join(if cfg!(windows) {
        "python/python.exe"
    } else {
        "python/bin/python3.12"
    })
}

pub(super) async fn install_control(root: &Path, target: &Path) -> Result<(), ProviderError> {
    let asset = control_asset()
        .ok_or_else(|| unavailable("Strata Control has no pinned package for this platform"))?;
    tokio::fs::create_dir_all(root)
        .await
        .map_err(io_error("Create Strata installation folder"))?;
    if target.exists() {
        return Err(unavailable(
            "The pinned Strata folder exists without its verified installation marker",
        ));
    }
    let staging = tempfile::tempdir_in(root)
        .map_err(io_error("Create Strata installation staging folder"))?;
    let archive = asset.download_to(staging.path()).await?;
    let content = staging.path().join("control");
    let destination = content.clone();
    let _staging = tokio::task::spawn_blocking(move || {
        extract(&archive, &destination)?;
        Ok(staging)
    })
    .await
    .map_err(|error| unavailable(format!("Strata extraction worker ended: {error}")))?
    .map_err(io_error("Extract the verified Strata Control archive"))?;
    verify_layout(&content).map_err(io_error("Check the extracted Strata Control package"))?;
    LICENSE.download_from(&content, LICENSE_URL).await?;
    tokio::fs::write(content.join(".verified-sha256"), asset.sha256)
        .await
        .map_err(io_error("Record verified Strata release"))?;
    tokio::fs::rename(content, target)
        .await
        .map_err(io_error("Activate the verified Strata Control package"))?;
    Ok(())
}

pub(super) fn feed_dir(root: &Path) -> PathBuf {
    root.join(format!("feed-{RELEASE}"))
}

pub(super) async fn install_feed(root: &Path) -> Result<(), ProviderError> {
    let target = feed_dir(root);
    if matches_asset(&target, &FEED) && matches_asset(&target, &SIGNATURE) {
        return Ok(());
    }
    if target.exists() {
        return Err(unavailable(
            "The cached Strata release feed failed integrity verification",
        ));
    }
    let staging =
        tempfile::tempdir_in(root).map_err(io_error("Create Strata feed staging folder"))?;
    let feed = staging.path().join("feed");
    tokio::fs::create_dir(&feed)
        .await
        .map_err(io_error("Create verified Strata feed folder"))?;
    tokio::try_join!(FEED.download_to(&feed), SIGNATURE.download_to(&feed))?;
    tokio::fs::rename(feed, target)
        .await
        .map_err(io_error("Activate the verified Strata feed"))?;
    Ok(())
}

fn matches_asset(dir: &Path, asset: &Asset) -> bool {
    use std::io::Read;
    let Ok(file) = std::fs::File::open(dir.join(asset.name)) else {
        return false;
    };
    let mut buffer = Vec::new();
    file.take(asset.bytes + 1).read_to_end(&mut buffer).is_ok()
        && buffer.len() as u64 == asset.bytes
        && format!("{:x}", Sha256::digest(&buffer)) == asset.sha256
}

pub(super) fn verify_layout(content: &Path) -> io::Result<()> {
    // The pinned macOS archive ships VERSION and COMMIT but no BUNDLE.json.
    let valid_bundle = if cfg!(target_os = "macos") {
        std::fs::read_to_string(content.join("COMMIT"))?.trim()
            == "99c01cf004ee0a05b36e8a26722b5b5bb1c3888c"
    } else {
        let manifest: Value = serde_json::from_slice(&std::fs::read(content.join("BUNDLE.json"))?)?;
        let target = if cfg!(windows) {
            "windows-x86_64"
        } else {
            "linux-x86_64"
        };
        manifest["component"] == "strata-control"
            && manifest["version"] == CONTROL
            && manifest["target"] == target
    };
    if !valid_bundle
        || std::fs::read_to_string(content.join("VERSION"))?.trim() != CONTROL
        || ![
            python_path(content),
            content.join("strata.py"),
            content.join("setup.py"),
        ]
        .iter()
        .all(|path| {
            path.symlink_metadata()
                .is_ok_and(|metadata| metadata.is_file())
        })
    {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "Strata package has the wrong layout or version",
        ));
    }
    Ok(())
}

fn extract(archive: &Path, destination: &Path) -> io::Result<()> {
    let input = std::fs::File::open(archive)?;
    std::fs::create_dir(destination)?;
    if archive
        .extension()
        .is_some_and(|extension| extension == "zip")
    {
        let mut archive = zip::ZipArchive::new(input)?;
        for index in 0..archive.len() {
            let mut entry = archive.by_index(index)?;
            // zip 9 normalizes absolute names and parent components in enclosed_name().
            if entry.is_symlink() || !archive_path_ok(Path::new(entry.name()?.as_ref())) {
                return Err(unsafe_entry());
            }
            let path = destination.join(entry.enclosed_name().ok_or_else(unsafe_entry)?);
            if entry.is_dir() {
                std::fs::create_dir_all(path)?;
            } else {
                if let Some(parent) = path.parent() {
                    std::fs::create_dir_all(parent)?;
                }
                let mut file = std::fs::OpenOptions::new()
                    .write(true)
                    .create_new(true)
                    .open(path)?;
                io::copy(&mut entry, &mut file)?;
            }
        }
    } else {
        let mut archive = tar::Archive::new(flate2::read::GzDecoder::new(input));
        let mut links = Vec::new();
        for entry in archive.entries()? {
            let mut entry = entry?;
            let path = entry.path()?.into_owned();
            if !archive_path_ok(&path) {
                return Err(unsafe_entry());
            }
            let kind = entry.header().entry_type();
            if kind.is_symlink() {
                let target = entry
                    .link_name()?
                    .filter(|target| link_target_ok(&path, target))
                    .ok_or_else(unsafe_entry)?;
                links.push((path, target.into_owned()));
            } else if !(kind.is_file() || kind.is_dir()) || !entry.unpack_in(destination)? {
                return Err(unsafe_entry());
            }
        }
        // Defer links so archive file writes can never traverse one.
        for (path, target) in links {
            create_symlink(destination, &path, &target)?;
        }
    }
    Ok(())
}

#[cfg(unix)]
fn create_symlink(destination: &Path, path: &Path, target: &Path) -> io::Result<()> {
    let link = destination.join(path);
    if let Some(parent) = link.parent() {
        // The archive may contain sibling paths linked to one another, but a link's parent must be real.
        let mut parent_rel = parent
            .strip_prefix(destination)
            .map_err(|_| unsafe_entry())?
            .components();
        let mut current = destination.to_path_buf();
        parent_rel.try_for_each(|part| {
            current.push(part);
            std::fs::create_dir(&current).or_else(|error| {
                if error.kind() == io::ErrorKind::AlreadyExists
                    && current.symlink_metadata()?.is_dir()
                {
                    Ok(())
                } else {
                    Err(error)
                }
            })
        })?;
        if !parent
            .join(target)
            .canonicalize()?
            .starts_with(destination.canonicalize()?)
        {
            return Err(unsafe_entry());
        }
    }
    std::os::unix::fs::symlink(target, link)
}

#[cfg(not(unix))]
fn create_symlink(_: &Path, _: &Path, _: &Path) -> io::Result<()> {
    Err(unsafe_entry())
}

fn archive_path_ok(path: &Path) -> bool {
    !path.as_os_str().is_empty()
        && path.components().all(|part| match part {
            Component::Normal(part) => !part.to_string_lossy().contains([':', '\\']),
            _ => false,
        })
}

fn link_target_ok(path: &Path, target: &Path) -> bool {
    if target.as_os_str().is_empty() {
        return false;
    }
    let mut depth = path.components().count() - 1;
    target.components().all(|part| match part {
        Component::Normal(part) if !part.to_string_lossy().contains([':', '\\']) => {
            depth += 1;
            true
        }
        Component::ParentDir if depth > 0 => {
            depth -= 1;
            true
        }
        _ => false,
    })
}

fn unsafe_entry() -> io::Error {
    io::Error::new(
        io::ErrorKind::InvalidData,
        "Strata archive contains an unsafe entry",
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::strata_runtime::StrataRuntime;

    #[test]
    fn managed_commands_require_the_pinned_control_and_feed() -> io::Result<()> {
        let Some(asset) = control_asset() else {
            return Ok(());
        };
        let temp = tempfile::tempdir()?;
        let runtime = StrataRuntime::new(temp.path().into());
        let control = temp.path().join(format!("control-{RELEASE}"));
        let python = python_path(&control);
        std::fs::create_dir_all(python.parent().unwrap())?;
        for path in [python, control.join("strata.py"), control.join("setup.py")] {
            std::fs::write(path, [])?;
        }
        std::fs::write(control.join(".verified-sha256"), asset.sha256)?;
        if cfg!(target_os = "macos") {
            std::fs::write(
                control.join("COMMIT"),
                "99c01cf004ee0a05b36e8a26722b5b5bb1c3888c",
            )?;
        } else {
            let target = if cfg!(windows) {
                "windows-x86_64"
            } else {
                "linux-x86_64"
            };
            let manifest =
                serde_json::json!({"component":"strata-control","version":CONTROL,"target":target});
            std::fs::write(control.join("BUNDLE.json"), manifest.to_string())?;
        }
        std::fs::write(control.join("VERSION"), CONTROL)?;
        let cmd = runtime.command("setup.py", temp.path()).unwrap();
        let env = |key: &str| {
            cmd.as_std()
                .get_envs()
                .find(|(name, _)| *name == key)
                .unwrap()
                .1
                .unwrap()
        };
        assert_eq!(
            env("STRATA_COMPONENTS_DIR"),
            temp.path().join(format!("components-{RELEASE}"))
        );
        assert_eq!(
            env("STRATA_UPDATE_FEED"),
            temp.path().join(format!("feed-{RELEASE}"))
        );
        assert_eq!(
            env("MLX_STRATA_FEED_URL"),
            std::ffi::OsStr::new(&feed_url())
        );
        for version in [
            if super::super::WINDOWS_X64 {
                "0.1.82"
            } else {
                "0.1.89"
            },
            "0.1.90",
        ] {
            std::fs::write(control.join("VERSION"), version)?;
            assert!(!runtime.installed());
        }
        Ok(())
    }

    #[tokio::test]
    async fn upgrades_isolate_the_feed_and_reject_corrupt_current_files() {
        let dir = tempfile::tempdir().unwrap();
        let legacy = dir.path().join("feed");
        std::fs::create_dir(&legacy).unwrap();
        std::fs::write(legacy.join(FEED.name), b"previous").unwrap();
        let current = feed_dir(dir.path());
        std::fs::create_dir(&current).unwrap();
        std::fs::write(current.join(FEED.name), b"corrupt").unwrap();
        assert!(install_feed(dir.path()).await.is_err());
        assert_eq!(std::fs::read(legacy.join(FEED.name)).unwrap(), b"previous");
    }

    #[test]
    fn rejects_unsafe_zip_names_before_normalization() {
        for name in ["/absolute.txt", "data/../other.txt"] {
            let dir = tempfile::tempdir().unwrap();
            let archive = dir.path().join("release.zip");
            let mut writer = zip::ZipWriter::new(std::fs::File::create(&archive).unwrap());
            writer
                .start_file(name, zip::write::SimpleFileOptions::default())
                .unwrap();
            writer.finish().unwrap();
            let error = extract(&archive, &dir.path().join("out")).unwrap_err();
            assert_eq!(error.kind(), io::ErrorKind::InvalidData, "{name}");
        }
    }

    #[test]
    fn path_and_link_targets_must_stay_in_the_package() {
        assert!(archive_path_ok(Path::new("python/bin/python3.12")));
        assert!(!archive_path_ok(Path::new("data/../../other")));
        assert!(!archive_path_ok(Path::new("README.txt:hidden")));
        let link = Path::new("python/share/terminfo/1/sample");
        assert!(link_target_ok(link, Path::new("../a/sample")));
        assert!(!link_target_ok(link, Path::new("../../../../../outside")));
        assert!(!link_target_ok(link, Path::new("/outside")));
    }
}
