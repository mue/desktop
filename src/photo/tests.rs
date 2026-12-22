use std::{fs::File, time::SystemTime};

use super::{
    download::THUMBNAIL_SIZE,
    queue::{QUEUE_LENGTH, queue},
    *,
};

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
