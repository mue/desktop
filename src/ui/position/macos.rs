use objc2::MainThreadMarker;
use objc2_app_kit::{NSEvent, NSScreen};

use super::{MARGIN, SIZE};

pub fn place(window: &slint::Window) {
    let Some(main_thread) = MainThreadMarker::new() else {
        return;
    };

    let cursor = NSEvent::mouseLocation();
    let screens = NSScreen::screens(main_thread);
    let Some(primary) = screens.firstObject() else {
        return;
    };

    let screen = screens
        .iter()
        .find(|screen| {
            let frame = screen.frame();
            (frame.origin.x..=frame.origin.x + frame.size.width).contains(&cursor.x)
                && (frame.origin.y..=frame.origin.y + frame.size.height).contains(&cursor.y)
        })
        .unwrap_or_else(|| primary.clone());

    let area = screen.visibleFrame();
    let margin = f64::from(MARGIN);

    let left = area.origin.x + margin;
    let right = area.origin.x + area.size.width - f64::from(SIZE.0) - margin;

    let x = (cursor.x - f64::from(SIZE.0) / 2.0).min(right).max(left);
    let y = primary.frame().size.height - (area.origin.y + area.size.height) + margin;

    window.set_position(slint::LogicalPosition::new(x as f32, y as f32));
}
