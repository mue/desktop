//! Writes problems to log.txt in the data directory, as release builds have no console.

use std::{
    fs::{self, File},
    panic,
    path::Path,
};

use simplelog::{ConfigBuilder, LevelFilter, WriteLogger};

const MAX_SIZE: u64 = 1024 * 1024;

pub fn start(data_dir: &Path) {
    let path = data_dir.join("log.txt");
    if fs::metadata(&path).is_ok_and(|file| file.len() > MAX_SIZE) {
        let _ = fs::remove_file(&path);
    }
    // The app still works without a log.
    if let Ok(file) = File::options().create(true).append(true).open(path) {
        let config = ConfigBuilder::new()
            .set_time_format_rfc3339()
            .add_filter_allow_str(env!("CARGO_CRATE_NAME"))
            .build();
        let _ = WriteLogger::init(LevelFilter::Info, config, file);
    }

    let default_hook = panic::take_hook();
    panic::set_hook(Box::new(move |info| {
        log::error!("{info}");
        default_hook(info);
    }));
    log::info!("started version {}", env!("CARGO_PKG_VERSION"));
}
