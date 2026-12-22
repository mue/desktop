//! The tray icon's menu and, except on Linux, the popup. Linux tray icons can only
//! open a menu.

mod menu;
#[cfg(not(target_os = "linux"))]
mod popup;

use tao::{event::Event, event_loop::EventLoopWindowTarget};
use tray_icon::TrayIconBuilder;

use crate::app::{Action, App, State, UserEvent};

pub struct Ui {
    menu: menu::TrayMenu,
    #[cfg(not(target_os = "linux"))]
    popup: popup::TrayPopup,
}

impl Ui {
    pub fn new(app: &App) -> Self {
        Self {
            menu: menu::TrayMenu::new(app),
            #[cfg(not(target_os = "linux"))]
            popup: popup::TrayPopup::new(app),
        }
    }

    /// Right-clicking opens the menu, which works with screen readers, unlike the popup.
    pub fn attach(&self, builder: TrayIconBuilder) -> TrayIconBuilder {
        builder
            .with_menu(self.menu.context_menu())
            .with_menu_on_left_click(cfg!(target_os = "linux"))
    }

    /// Choices from the menu arrive as `UserEvent::Action` instead.
    #[cfg_attr(target_os = "linux", allow(unused_variables))]
    pub fn handle(
        &mut self,
        event: &Event<UserEvent>,
        target: &EventLoopWindowTarget<UserEvent>,
        state: &State,
    ) -> Option<Action> {
        #[cfg(not(target_os = "linux"))]
        return self.popup.handle(event, target, state);
        #[cfg(target_os = "linux")]
        None
    }

    pub fn update(&mut self, state: &State) {
        self.menu.update(state);
        #[cfg(not(target_os = "linux"))]
        self.popup.update(state);
    }
}
