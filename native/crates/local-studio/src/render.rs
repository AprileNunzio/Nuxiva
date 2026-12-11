use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::error::{StudioError, StudioResult};
use crate::media::{Media, MediaKind};
use crate::request::{ImageRequest, ImageSize};

pub const MAX_JOB_BYTES: usize = 64 << 10;
const MAX_STEM: usize = 64;

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct RawJob {
    model: String,
    prompt: String,
    size: String,
    #[serde(default = "one")]
    count: u8,
    out_dir: String,
    stem: String,
}

const fn one() -> u8 {
    1
}

#[derive(Debug)]
pub struct Job {
    pub request: ImageRequest,
    pub out_dir: PathBuf,
    pub stem: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Saved {
    pub path: String,
    pub mime: &'static str,
    pub bytes: usize,
}

pub(crate) fn valid_stem(stem: &str) -> bool {
    !stem.is_empty()
        && stem.len() <= MAX_STEM
        && stem
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || matches!(b, b'_' | b'-'))
}

pub(crate) fn safe_dir(raw: &str) -> StudioResult<PathBuf> {
    let path = PathBuf::from(raw);
    let plain = path.is_absolute()
        && path.components().all(|c| {
            matches!(
                c,
                std::path::Component::RootDir | std::path::Component::Normal(_)
            )
        });
    if !plain {
        return Err(StudioError::Invalid("out_dir"));
    }
    let meta = fs::symlink_metadata(&path).map_err(|_| StudioError::Invalid("out_dir"))?;
    if !meta.is_dir() || meta.file_type().is_symlink() {
        return Err(StudioError::Invalid("out_dir"));
    }
    Ok(path)
}

pub fn parse_job(raw: &[u8]) -> StudioResult<Job> {
    if raw.len() > MAX_JOB_BYTES {
        return Err(StudioError::TooLarge);
    }
    let job: RawJob = serde_json::from_slice(raw).map_err(|_| StudioError::Malformed("job"))?;
    if !valid_stem(&job.stem) {
        return Err(StudioError::Invalid("stem"));
    }
    let size = ImageSize::parse(&job.size).ok_or(StudioError::Invalid("size"))?;
    let request = ImageRequest {
        model: job.model,
        prompt: job.prompt,
        size,
        count: job.count,
    };
    request.to_json()?;
    Ok(Job {
        request,
        out_dir: safe_dir(&job.out_dir)?,
        stem: job.stem,
    })
}

pub(crate) const fn extension(kind: MediaKind) -> &'static str {
    match kind {
        MediaKind::Png => "png",
        MediaKind::Jpeg => "jpg",
        MediaKind::Webp => "webp",
        MediaKind::Wav => "wav",
        MediaKind::Mp3 => "mp3",
        MediaKind::Flac => "flac",
        MediaKind::Ogg => "ogg",
    }
}

fn create(path: &Path) -> std::io::Result<fs::File> {
    let mut options = OpenOptions::new();
    options.write(true).create_new(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.mode(0o600);
    }
    options.open(path)
}

pub(crate) fn write_one(dir: &Path, name: &str, media: &Media) -> StudioResult<Saved> {
    let path = dir.join(name);
    let mut file = create(&path).map_err(|_| StudioError::Invalid("out_file"))?;
    let written = file.write_all(&media.bytes).and_then(|()| file.sync_all());
    if written.is_err() {
        drop(fs::remove_file(&path));
        return Err(StudioError::Transport);
    }
    Ok(Saved {
        path: path.to_string_lossy().into_owned(),
        mime: media.kind.mime(),
        bytes: media.bytes.len(),
    })
}

pub fn save_images(job: &Job, images: &[Media]) -> StudioResult<Vec<Saved>> {
    if images.is_empty() || images.iter().any(|m| !m.kind.is_image()) {
        return Err(StudioError::Malformed("media"));
    }
    let mut saved = Vec::with_capacity(images.len());
    for (index, media) in images.iter().enumerate() {
        let name = format!("{}_{index}.{}", job.stem, extension(media.kind));
        match write_one(&job.out_dir, &name, media) {
            Ok(entry) => saved.push(entry),
            Err(error) => {
                for done in &saved {
                    drop(fs::remove_file(&done.path));
                }
                return Err(error);
            }
        }
    }
    Ok(saved)
}
