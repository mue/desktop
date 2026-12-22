mod download;
mod queue;
#[cfg(test)]
mod tests;

use std::{
    error::Error,
    fs,
    path::{Path, PathBuf},
    time::Duration,
};

use serde::{Deserialize, Serialize};

pub use download::agent;
pub use queue::{advance, fill_queue};

pub type Result<T> = std::result::Result<T, Box<dyn Error>>;

#[derive(Clone, Debug, PartialEq)]
pub struct Photo {
    dir: PathBuf,
    query: String,
    pub location: Option<String>,
    pub photographer: Option<String>,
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
            .min_by_key(Self::age)
    }

    pub fn thumbnail(&self) -> PathBuf {
        self.dir.join("thumbnail.jpg")
    }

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
