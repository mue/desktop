use windows_sys::Win32::{
    Foundation::RECT,
    UI::{
        HiDpi::GetDpiForSystem,
        WindowsAndMessaging::{SPI_GETWORKAREA, SystemParametersInfoW},
    },
};

use super::{MARGIN, SIZE};

pub fn place(window: &slint::Window) {
    let mut area = RECT::default();
    let scale = unsafe {
        SystemParametersInfoW(SPI_GETWORKAREA, 0, (&raw mut area).cast(), 0);
        GetDpiForSystem() as f32 / 96.0
    };

    let [left, top, right, bottom] =
        [area.left, area.top, area.right, area.bottom].map(|edge| edge as f32);

    let x = if left > 0.0 {
        left + MARGIN * scale
    } else {
        right - (SIZE.0 + MARGIN) * scale
    };

    let y = if top > 0.0 {
        top + MARGIN * scale
    } else {
        bottom - (SIZE.1 + MARGIN) * scale
    };

    window.set_position(slint::PhysicalPosition::new(x as i32, y as i32));
}
