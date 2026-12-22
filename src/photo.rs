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
use serde_json::{Value, json};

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

impl Photo {
    fn load(dir: PathBuf) -> Option<Self> {
        let info: Value = serde_json::from_slice(&fs::read(dir.join("info.json")).ok()?).ok()?;
        // The API leaves unknown locations empty.
        let text = |key: &str| {
            let text = info[key].as_str().filter(|text| !text.is_empty());
            text.map(str::to_owned)
        };
        Some(Self {
            query: text("query")?,
            location: text("location"),
            photographer: text("photographer"),
            dir,
        })
    }

    /// The photo that is the wallpaper now.
    pub fn current(data_dir: &Path) -> Option<Self> {
        entries(&data_dir.join("photos"))
            .into_iter()
            .find_map(Self::load)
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
        wallpaper::set_from_path(path)?;
        #[cfg(target_os = "linux")]
        set_gnome_dark_wallpaper(path);
        Ok(())
    }
}

/// GNOME has a separate wallpaper for dark mode, which the wallpaper crate doesn't
/// set. Other desktops don't have this setting, so failing is fine.
#[cfg(target_os = "linux")]
fn set_gnome_dark_wallpaper(path: &str) {
    let _ = std::process::Command::new("gsettings")
        .args(["set", "org.gnome.desktop.background", "picture-uri-dark"])
        .arg(format!("file://{path}"))
        .status();
}

/// Makes the next photo the current one, downloading it first if none are ready.
pub fn advance(data_dir: &Path, query: &str) -> Result<Photo> {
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

    for entry in entries(&photos) {
        if entry != dir {
            remove(&entry);
        }
    }
    Ok(Photo { dir, ..next })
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

/// Adds a random photo to the queue. It is saved as a JPEG, because not every desktop
/// can use the API's WebP files as a wallpaper.
fn download(data_dir: &Path, query: &str) -> Result<()> {
    let agent: ureq::Agent = ureq::Agent::config_builder()
        .timeout_global(Some(Duration::from_secs(120)))
        .build()
        .into();
    let url = format!("{API_URL}?{query}");

    // Small categories often repeat, so try a few times for one that isn't in use.
    let mut attempts = 0;
    let (photo, dir) = loop {
        attempts += 1;
        let photo: Value = agent.get(&url).call()?.body_mut().read_json()?;
        let id = photo["id"]
            .as_str()
            .filter(|id| !id.is_empty() && id.chars().all(|c| c.is_ascii_alphanumeric()))
            .ok_or("API response has no valid id")?;
        let dir = data_dir.join("next").join(id);
        let in_use = dir.exists() || data_dir.join("photos").join(id).exists();
        if !in_use || attempts == 5 {
            break (photo, dir);
        }
    };

    let bytes = agent
        .get(photo["file"].as_str().ok_or("API response has no file")?)
        .call()?
        .body_mut()
        .with_config()
        .limit(100 * 1024 * 1024)
        .read_to_vec()?;
    let image = DynamicImage::from(image::load_from_memory(&bytes)?.into_rgb8());
    let thumbnail = image.resize_to_fill(THUMBNAIL_SIZE.0, THUMBNAIL_SIZE.1, FilterType::Triangle);
    let info = json!({
        "query": query,
        "location": photo["location"]["name"],
        "photographer": photo["photographer"],
    });

    fs::create_dir_all(&dir)?;
    save_jpeg(&image, 95, &dir.join("photo.jpg"))?;
    save_jpeg(&thumbnail, 85, &dir.join("thumbnail.jpg"))?;
    // Photos without this file are ignored, so it goes last.
    fs::write(dir.join("info.json"), info.to_string())?;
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
        fs::write(dir.join("info.json"), json!({ "query": query }).to_string()).unwrap();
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

        let first = advance(&dir, "quality=high").unwrap();
        assert!(first.dir.ends_with("photos/a"));
        assert!(first.age() < Duration::from_secs(60));
        assert_eq!(Photo::current(&dir), Some(first));

        let info = r#"{"query":"q","location":"","photographer":"A"}"#;
        fs::write(dir.join("photos/a/info.json"), info).unwrap();
        assert_eq!(Photo::current(&dir).unwrap().location, None);

        advance(&dir, "quality=normal").unwrap();
        assert_eq!(entries(&dir.join("photos")), [dir.join("photos").join("b")]);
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

        let photo = advance(&dir, query).unwrap();
        let (width, height) = image::image_dimensions(photo.dir.join("photo.jpg")).unwrap();
        assert!(width >= 600 && height >= 600, "{width}x{height}");
        let thumbnail = image::image_dimensions(photo.thumbnail()).unwrap();
        assert_eq!(thumbnail, THUMBNAIL_SIZE);
        assert!(photo.photographer.is_some());
        fs::remove_dir_all(dir).unwrap();
    }
}
