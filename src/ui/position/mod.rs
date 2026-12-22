#[cfg(target_os = "macos")]
mod macos;
#[cfg(windows)]
mod windows;

#[cfg(target_os = "macos")]
pub use macos::place;
#[cfg(windows)]
pub use windows::place;

const SIZE: (f32, f32) = (328.0, 341.0);
const MARGIN: f32 = 12.0;
