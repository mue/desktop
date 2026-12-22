mod backend;
mod image;
mod model;
#[cfg(not(target_os = "linux"))]
mod position;
#[cfg(test)]
mod tests;

use std::time::{Duration, Instant};

use slint::{
    ComponentHandle, PlatformError,
    winit_030::{EventResult, WinitWindowAccessor, winit::event::WindowEvent},
};

use crate::{
    app::{State, UserEvent},
    photo::Photo,
    send,
};

slint::include_modules!();

const HAS_MENU: bool = cfg!(target_os = "linux");

pub struct Ui {
    tray: Tray,
    popup: Popup,
    loaded_photo: Option<Photo>,
    closed_at: Option<Instant>,
}

impl Ui {
    pub fn new() -> Result<Self, PlatformError> {
        backend::select()?;
        let tray = Tray::new()?;
        let popup = Popup::new()?;

        model::connect(&Model::get(&tray));
        model::connect(&Model::get(&popup));

        popup.window().on_winit_window_event(|_, event| {
            if let WindowEvent::Focused(false) = event {
                send(UserEvent::ClosePopup);
            }
            EventResult::Propagate
        });

        tray.show()?;
        Ok(Self {
            tray,
            popup,
            loaded_photo: None,
            closed_at: None,
        })
    }

    pub fn open_popup(&mut self, state: &State) {
        let just_closed = self
            .closed_at
            .is_some_and(|time| time.elapsed() < Duration::from_millis(400));

        if HAS_MENU || just_closed || self.popup.window().is_visible() {
            return;
        }

        self.popup.invoke_reset();
        #[cfg(not(target_os = "linux"))]
        position::place(self.popup.window());

        if let Err(error) = self.popup.show() {
            log::error!("could not open the popup: {error}");
        }

        self.popup
            .window()
            .with_winit_window(|window| window.focus_window());
        self.update(state);
    }

    pub fn close_popup(&mut self) {
        if self.popup.window().is_visible() {
            let _ = self.popup.hide();
            self.closed_at = Some(Instant::now());
        }
    }

    pub fn update(&mut self, state: &State) {
        model::fill(&Model::get(&self.tray), state);
        model::fill(&Model::get(&self.popup), state);

        if self.popup.window().is_visible() && self.loaded_photo != state.photo {
            self.loaded_photo = state.photo.clone();
            let (photo, blurred) = state
                .photo
                .as_ref()
                .and_then(image::load)
                .unwrap_or_default();

            let model = Model::get(&self.popup);

            model.set_photo(photo);
            model.set_blurred_photo(blurred);
        }
    }
}
