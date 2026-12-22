use std::{
    fs::{self, File},
    path::Path,
    time::SystemTime,
};

use super::{Photo, Result, download::download, entries, remove};

pub const QUEUE_LENGTH: usize = 3;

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

    for entry in entries(&photos) {
        if entry != dir {
            remove(&entry);
        }
    }

    Ok(())
}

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

pub fn queue(data_dir: &Path, query: &str) -> Vec<Photo> {
    entries(&data_dir.join("next"))
        .into_iter()
        .filter_map(Photo::load)
        .filter(|photo| photo.query == query)
        .collect()
}
