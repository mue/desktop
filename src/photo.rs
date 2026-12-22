//! Each photo has its own folder, holding the wallpaper, a thumbnail and its details.
//! Photos are downloaded to `next` ahead of time, so that changing the wallpaper only
//! has to move one to `photos`.

use std::{
    error::Error,
    fs::{self, File},
    path::{Path, PathBuf},
    time::{Duration, SystemTime},
};

use image::{DynamicImage, codecs::jpeg::JpegEncoder, imageops::FilterType};
use serde::{Deserialize, Serialize};

const API_URL: &str = "https://api.muetab.com/v2/images/random";
const THUMBNAIL_SIZE: (u32, u32) = (656, 392);
/// How many photos to have ready.
const QUEUE_LENGTH: usize = 3;

type Result<T> = std::result::Result<T, Box<dyn Error>>;

#[derive(Clone, Debug, PartialEq)]
pub struct Photo {
    dir: PathBuf,
    /// The settings it was downloaded with.
    query: String,
    pub location: Option<String>,
    pub photographer: Option<String>,
}

/// The parts of the API's response that are used.
#[derive(Deserialize)]
struct ApiPhoto {
    id: String,
    file: String,
    photographer: Option<String>,
    location: Option<ApiLocation>,
}

#[derive(Deserialize)]
struct ApiLocation {
    name: Option<String>,
}

/// The contents of info.json.
#[derive(Default, Serialize, Deserialize)]
struct Info {
    query: String,
    location: Option<String>,
    photographer: Option<String>,
}

impl Photo {
    fn load(dir: PathBuf) -> Option<Self> {
        let info: Info = serde_json::from_slice(&fs::read(dir.join("info.json")).ok()?).ok()?;
        // The API leaves unknown locations empty.
        let known = |text: &String| !text.is_empty();
        Some(Self {
            query: info.query,
            location: info.location.filter(known),
            photographer: info.photographer.filter(known),
            dir,
        })
    }

    /// The photo that is the wallpaper now.
    pub fn current(data_dir: &Path) -> Option<Self> {
        entries(&data_dir.join("photos"))
            .into_iter()
            .filter_map(Self::load)
            // There are two if the app closed while changing the wallpaper.
            .min_by_key(Self::age)
    }

    #[cfg_attr(target_os = "linux", allow(dead_code))]
    pub fn thumbnail(&self) -> PathBuf {
        self.dir.join("thumbnail.jpg")
    }

    /// How long ago it became the wallpaper.
    pub fn age(&self) -> Duration {
        let shown = fs::metadata(self.dir.join("info.json")).and_then(|info| info.modified());
        shown.map_or(Duration::MAX, |time| time.elapsed().unwrap_or_default())
    }

    pub fn set_as_wallpaper(&self) -> Result<()> {
        let path = self.dir.join("photo.jpg");
        let path = path.to_str().ok_or("photo path is not valid UTF-8")?;
        crate::wallpaper::set(path)
    }
}

/// Makes the next photo the current one, downloading it first if none are ready. `set`
/// makes it the wallpaper. If that fails, the old photo stays the current one.
pub fn advance(data_dir: &Path, query: &str, set: impl FnOnce(&Photo) -> Result<()>) -> Result<()> {
    if queue(data_dir, query).is_empty() {
        download(data_dir, query)?;
    }
    let next = queue(data_dir, query).pop().ok_or("no photo is ready")?;
    let photos = data_dir.join("photos");
    fs::create_dir_all(&photos)?;
    let dir = photos.join(next.dir.file_name().ok_or("photo has no name")?);
    remove(&dir);
    fs::rename(&next.dir, &dir)?;
    // `age` counts from now, not from the download.
    File::options()
        .append(true)
        .open(dir.join("info.json"))?
        .set_modified(SystemTime::now())?;

    let queued = next.dir.clone();
    if let Err(error) = set(&Photo {
        dir: dir.clone(),
        ..next
    }) {
        if fs::rename(&dir, queued).is_err() {
            remove(&dir);
        }
        return Err(error);
    }

    // The desktop may read the old photo until now.
    for entry in entries(&photos) {
        if entry != dir {
            remove(&entry);
        }
    }
    Ok(())
}

/// Downloads one more photo if the queue isn't full. Returns whether it is now.
pub fn fill_queue(data_dir: &Path, query: &str) -> Result<bool> {
    for entry in entries(&data_dir.join("next")) {
        if Photo::load(entry.clone()).is_none_or(|photo| photo.query != query) {
            remove(&entry);
        }
    }
    if queue(data_dir, query).len() < QUEUE_LENGTH {
        download(data_dir, query)?;
    }
    Ok(queue(data_dir, query).len() >= QUEUE_LENGTH)
}

fn queue(data_dir: &Path, query: &str) -> Vec<Photo> {
    entries(&data_dir.join("next"))
        .into_iter()
        .filter_map(Photo::load)
        .filter(|photo| photo.query == query)
        .collect()
}

fn entries(dir: &Path) -> Vec<PathBuf> {
    let entries = fs::read_dir(dir).into_iter().flatten().flatten();
    entries.map(|entry| entry.path()).collect()
}

fn remove(path: &Path) {
    let _ = if path.is_dir() {
        fs::remove_dir_all(path)
    } else {
        fs::remove_file(path)
    };
}

pub fn agent() -> ureq::Agent {
    ureq::Agent::config_builder()
        .timeout_global(Some(Duration::from_secs(120)))
        .build()
        .into()
}

/// Adds a random photo to the queue. It is saved as a JPEG, because not every desktop
/// can use the API's WebP files as a wallpaper.
fn download(data_dir: &Path, query: &str) -> Result<()> {
    let agent = agent();
    let url = format!("{API_URL}?{query}");

    // Small categories often repeat, so try a few times for one that isn't in use.
    let mut attempts = 0;
    let (photo, dir) = loop {
        attempts += 1;
        let photo: ApiPhoto = agent.get(&url).call()?.body_mut().read_json()?;
        let id = &photo.id;
        if id.is_empty() || !id.chars().all(|c| c.is_ascii_alphanumeric()) {
            return Err("API response has no valid id".into());
        }
        let dir = data_dir.join("next").join(id);
        // A folder without details is from a download that didn't finish.
        let in_use = dir.join("info.json").exists() || data_dir.join("photos").join(id).exists();
        if !in_use {
            break (photo, dir);
        }
        if attempts == 5 {
            return Err("only found photos that are already in use".into());
        }
    };

    let bytes = agent
        .get(&photo.file)
        .call()?
        .body_mut()
        .with_config()
        .limit(100 * 1024 * 1024)
        .read_to_vec()?;
    let image = DynamicImage::from(image::load_from_memory(&bytes)?.into_rgb8());
    let thumbnail = image.resize_to_fill(THUMBNAIL_SIZE.0, THUMBNAIL_SIZE.1, FilterType::Triangle);
    let info = Info {
        query: query.into(),
        location: photo.location.and_then(|location| location.name),
        photographer: photo.photographer,
    };

    fs::create_dir_all(&dir)?;
    save_jpeg(&image, 95, &dir.join("photo.jpg"))?;
    save_jpeg(&thumbnail, 85, &dir.join("thumbnail.jpg"))?;
    // Photos without this file are ignored, so it goes last.
    fs::write(dir.join("info.json"), serde_json::to_vec(&info)?)?;
    Ok(())
}

fn save_jpeg(image: &DynamicImage, quality: u8, path: &Path) -> Result<()> {
    let mut jpeg = Vec::new();
    image.write_with_encoder(JpegEncoder::new_with_quality(&mut jpeg, quality))?;
    fs::write(path, jpeg)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_dir(name: &str) -> PathBuf {
        std::env::temp_dir().join(format!("mue-{name}-{}", std::process::id()))
    }

    fn add_to_queue(data_dir: &Path, id: &str, query: &str) {
        let dir = data_dir.join("next").join(id);
        fs::create_dir_all(&dir).unwrap();
        let info = Info {
            query: query.into(),
            ..Info::default()
        };
        fs::write(dir.join("info.json"), serde_json::to_vec(&info).unwrap()).unwrap();
    }

    #[test]
    fn advancing_uses_a_matching_photo_and_removes_the_old_one() {
        let dir = temp_dir("advance");
        add_to_queue(&dir, "a", "quality=high");
        add_to_queue(&dir, "b", "quality=normal");
        let info = File::options()
            .append(true)
            .open(dir.join("next/a/info.json"));
        let yesterday = SystemTime::now() - Duration::from_secs(86400);
        info.unwrap().set_modified(yesterday).unwrap();
        assert_eq!(Photo::current(&dir), None);

        advance(&dir, "quality=high", |_| Ok(())).unwrap();
        let first = Photo::current(&dir).unwrap();
        assert!(first.dir.ends_with("photos/a"));
        assert!(first.age() < Duration::from_secs(60));

        let info = r#"{"query":"q","location":"","photographer":"A"}"#;
        fs::write(dir.join("photos/a/info.json"), info).unwrap();
        assert_eq!(Photo::current(&dir).unwrap().location, None);

        advance(&dir, "quality=normal", |photo| {
            // Both exist until the wallpaper has changed.
            assert!(photo.dir.ends_with("photos/b") && first.dir.exists());
            Ok(())
        })
        .unwrap();
        assert_eq!(entries(&dir.join("photos")), [dir.join("photos").join("b")]);
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn failing_to_set_the_wallpaper_keeps_the_old_photo() {
        let dir = temp_dir("failed");
        add_to_queue(&dir, "a", "q");
        advance(&dir, "q", |_| Ok(())).unwrap();
        add_to_queue(&dir, "b", "q");

        assert!(advance(&dir, "q", |_| Err("no desktop".into())).is_err());
        assert!(Photo::current(&dir).unwrap().dir.ends_with("photos/a"));
        assert_eq!(entries(&dir.join("photos")).len(), 1);
        assert_eq!(queue(&dir, "q").len(), 1);
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    #[ignore = "uses the live Mue API"]
    fn fills_the_queue_and_drops_photos_for_other_settings() {
        let dir = temp_dir("queue");
        add_to_queue(&dir, "old", "quality=normal");
        let query = "quality=datasaver&categories=animals";
        while !fill_queue(&dir, query).unwrap() {}
        assert_eq!(entries(&dir.join("next")).len(), QUEUE_LENGTH);

        advance(&dir, query, |_| Ok(())).unwrap();
        let photo = Photo::current(&dir).unwrap();
        let (width, height) = image::image_dimensions(photo.dir.join("photo.jpg")).unwrap();
        assert!(width >= 600 && height >= 600, "{width}x{height}");
        let thumbnail = image::image_dimensions(photo.thumbnail()).unwrap();
        assert_eq!(thumbnail, THUMBNAIL_SIZE);
        assert!(photo.photographer.is_some());
        fs::remove_dir_all(dir).unwrap();
    }
}
