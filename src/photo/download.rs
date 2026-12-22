//! Gets photos from the Mue API.

use std::{fs, path::Path, time::Duration};

use image::{DynamicImage, codecs::jpeg::JpegEncoder, imageops::FilterType};
use serde::Deserialize;

use super::{Info, Result};

const API_URL: &str = "https://api.muetab.com/v2/images/random";
pub const THUMBNAIL_SIZE: (u32, u32) = (656, 392);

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

pub fn agent() -> ureq::Agent {
    ureq::Agent::config_builder()
        .timeout_connect(Some(Duration::from_secs(30)))
        // Slow downloads can finish, but ones that stop don't hold up the app.
        .timeout_per_read(Some(Duration::from_secs(30)))
        .timeout_global(Some(Duration::from_secs(10 * 60)))
        .build()
        .into()
}

/// Adds a random photo to the queue. It is saved as a JPEG, because not every desktop
/// can use the API's WebP files as a wallpaper.
pub fn download(data_dir: &Path, query: &str) -> Result<()> {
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
