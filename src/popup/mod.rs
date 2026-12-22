//! The window that opens from the tray icon. It is drawn directly rather than
//! with a browser, so it opens quickly and the app stays small.

mod view;

use std::{
    fs,
    num::NonZeroU32,
    rc::Rc,
    sync::Arc,
    time::{Duration, Instant},
};

use softbuffer::{Context, Surface};
use tao::{
    dpi::{PhysicalPosition, PhysicalSize},
    event::{ElementState, Event, MouseButton, WindowEvent},
    event_loop::EventLoopWindowTarget,
    keyboard::{Key, ModifiersState},
    window::{CursorIcon, Theme, Window, WindowBuilder},
};
use tray_icon::{MouseButtonState, Rect, TrayIconBuilder, TrayIconEvent};

use crate::app::{Action, App, State, UserEvent};
use view::{CONTROLS, SETTINGS, View};

/// Gap between the popup, the tray icon and the edges of the screen.
const MARGIN: f64 = 12.0;

pub struct Ui {
    popup: Option<Popup>,
    closed_at: Option<Instant>,
}

impl Ui {
    pub fn new(app: &App) -> Self {
        let proxy = app.proxy.clone();
        TrayIconEvent::set_event_handler(Some(move |event| {
            // Mouse movement would otherwise wake the app constantly.
            if let TrayIconEvent::Click {
                button_state: MouseButtonState::Up,
                ..
            } = event
            {
                let _ = proxy.send_event(UserEvent::Tray(event));
            }
        }));
        Self {
            popup: None,
            closed_at: None,
        }
    }

    pub fn attach(&self, builder: TrayIconBuilder) -> TrayIconBuilder {
        builder
    }

    pub fn handle(
        &mut self,
        event: &Event<UserEvent>,
        target: &EventLoopWindowTarget<UserEvent>,
        state: &State,
    ) -> Option<Action> {
        match event {
            Event::UserEvent(UserEvent::Tray(TrayIconEvent::Click { rect, .. })) => {
                // Clicking the icon while the popup is open takes its focus, which has
                // already closed it by now. Don't open it again.
                let just_closed = self
                    .closed_at
                    .is_some_and(|time| time.elapsed() < Duration::from_millis(400));
                if self.popup.is_none() && !just_closed {
                    match Popup::open(target, *rect, state) {
                        Ok(popup) => self.popup = Some(popup),
                        Err(error) => eprintln!("could not open the popup: {error}"),
                    }
                }
                None
            }
            Event::RedrawRequested(_) => {
                self.popup.as_mut()?.draw(state);
                None
            }
            Event::WindowEvent { event, .. } => {
                let response = self.popup.as_mut()?.handle(event, state);
                if let Response::Close | Response::Act(Action::Website) = response {
                    self.popup = None;
                    self.closed_at = Some(Instant::now());
                }
                match response {
                    Response::Act(action) => Some(action),
                    _ => None,
                }
            }
            _ => None,
        }
    }

    pub fn update(&mut self, state: &State) {
        if let Some(popup) = &mut self.popup {
            popup.view.photo = load_thumbnail(state);
            popup.update_cursor(state);
            popup.window.request_redraw();
        }
    }
}

fn load_thumbnail(state: &State) -> Option<Arc<Vec<u8>>> {
    let photo = state.photo.as_ref()?;
    fs::read(photo.thumbnail()).ok().map(Arc::new)
}

enum Response {
    None,
    Close,
    Act(Action),
}

struct Popup {
    window: Rc<Window>,
    surface: Surface<Rc<Window>, Rc<Window>>,
    view: View,
    cursor: (f64, f64),
    pressed: Option<usize>,
    modifiers: ModifiersState,
}

impl Popup {
    fn open(
        target: &EventLoopWindowTarget<UserEvent>,
        icon: Rect,
        state: &State,
    ) -> Result<Self, Box<dyn std::error::Error>> {
        let icon_center = icon.position.x + f64::from(icon.size.width) / 2.0;
        let monitor = target
            .monitor_from_point(icon_center, icon.position.y)
            .or_else(|| target.primary_monitor())
            .ok_or("no monitor")?;
        let scale = monitor.scale_factor();
        let size = PhysicalSize::new(
            (f64::from(view::WIDTH) * scale).round() as u32,
            (f64::from(view::HEIGHT) * scale).round() as u32,
        );
        let position = position(
            (icon.position.x, icon.position.y),
            (icon.size.width.into(), icon.size.height.into()),
            (monitor.position().x.into(), monitor.position().y.into()),
            monitor.size().width.into(),
            (size.width.into(), size.height.into()),
            MARGIN * scale,
        );

        let window = WindowBuilder::new()
            .with_title("Mue")
            .with_inner_size(size)
            .with_position(PhysicalPosition::new(position.0, position.1))
            .with_decorations(false)
            .with_resizable(false)
            .with_always_on_top(true)
            .with_visible(false);
        #[cfg(windows)]
        let window = {
            use tao::platform::windows::WindowBuilderExtWindows;
            window.with_skip_taskbar(true)
        };
        let window = Rc::new(window.build(target)?);
        #[cfg(windows)]
        round_corners(&window);

        let context = Context::new(window.clone())?;
        let mut surface = Surface::new(&context, window.clone())?;
        surface.resize(
            NonZeroU32::new(size.width).ok_or("empty window")?,
            NonZeroU32::new(size.height).ok_or("empty window")?,
        )?;

        let mut popup = Self {
            view: View::new(
                scale as f32,
                window.theme() == Theme::Dark,
                load_thumbnail(state),
            ),
            window,
            surface,
            cursor: (0.0, 0.0),
            pressed: None,
            modifiers: ModifiersState::empty(),
        };
        popup.window.set_visible(true);
        popup.draw(state);
        popup.window.set_focus();
        Ok(popup)
    }

    fn draw(&mut self, state: &State) {
        let pixels = self.view.draw(state);
        let Ok(mut buffer) = self.surface.buffer_mut() else {
            return;
        };
        for (target, pixel) in buffer.iter_mut().zip(pixels.pixels()) {
            *target = u32::from_be_bytes([0, pixel.red(), pixel.green(), pixel.blue()]);
        }
        let _ = buffer.present();
    }

    fn handle(&mut self, event: &WindowEvent, state: &State) -> Response {
        match event {
            WindowEvent::Focused(false) | WindowEvent::CloseRequested => return Response::Close,
            WindowEvent::ThemeChanged(theme) => {
                self.view.system_dark = *theme == Theme::Dark;
                self.window.request_redraw();
            }
            WindowEvent::CursorMoved { position, .. } => {
                self.cursor = (position.x, position.y);
                self.hover(self.view.control_at(self.cursor), state);
            }
            WindowEvent::CursorLeft { .. } => self.hover(None, state),
            WindowEvent::MouseInput {
                state: button_state,
                button: MouseButton::Left,
                ..
            } => {
                let control = self.view.control_at(self.cursor);
                if *button_state == ElementState::Pressed {
                    self.pressed = control;
                    self.focus(None);
                    if control.is_none() && self.view.is_menu_open() {
                        self.open_page(SETTINGS);
                    }
                } else if let Some(pressed) = self.pressed.take()
                    && control == Some(pressed)
                {
                    return self.activate(pressed);
                }
            }
            WindowEvent::ModifiersChanged(modifiers) => self.modifiers = *modifiers,
            WindowEvent::KeyboardInput { event, .. } if event.state == ElementState::Pressed => {
                match event.logical_key {
                    Key::Escape if self.view.is_menu_open() => self.open_page(SETTINGS),
                    Key::Escape => return Response::Close,
                    Key::Tab => self.move_focus(!self.modifiers.shift_key()),
                    Key::ArrowRight | Key::ArrowDown => self.move_focus(true),
                    Key::ArrowLeft | Key::ArrowUp => self.move_focus(false),
                    Key::Enter | Key::Space if !event.repeat => {
                        if let Some(control) = self.view.focused {
                            return self.activate(control);
                        }
                    }
                    _ => {}
                }
            }
            _ => {}
        }
        Response::None
    }

    fn activate(&mut self, control: usize) -> Response {
        let action = CONTROLS[control].1;
        if let Action::Open(page) = action {
            self.open_page(page);
            return Response::None;
        }
        if self.view.is_menu_open() {
            self.open_page(SETTINGS);
        }
        Response::Act(action)
    }

    fn open_page(&mut self, page: &'static str) {
        // Going back returns the keyboard focus to the button that led here.
        let opener = Action::Open(self.view.page);
        self.view.focused = self
            .view
            .focused
            .and_then(|_| CONTROLS.iter().position(|control| control.1 == opener));
        self.view.page = page;
        self.view.hovered = None;
        self.window.request_redraw();
    }

    fn hover(&mut self, control: Option<usize>, state: &State) {
        if self.view.hovered != control {
            self.view.hovered = control;
            self.update_cursor(state);
            self.window.request_redraw();
        }
    }

    fn update_cursor(&self, state: &State) {
        self.window.set_cursor_icon(match self.view.hovered {
            Some(control) if state.is_enabled(CONTROLS[control].1) => CursorIcon::Hand,
            Some(_) => CursorIcon::NotAllowed,
            None => CursorIcon::Default,
        });
    }

    fn focus(&mut self, control: Option<usize>) {
        if self.view.focused != control {
            self.view.focused = control;
            self.window.request_redraw();
        }
    }

    fn move_focus(&mut self, forwards: bool) {
        let usable: Vec<_> = (0..CONTROLS.len())
            .filter(|control| self.view.is_usable(*control))
            .collect();
        let count = usable.len();
        let current = usable
            .iter()
            .position(|control| Some(*control) == self.view.focused);
        let next = match (current, forwards) {
            (Some(index), true) => (index + 1) % count,
            (Some(index), false) => (index + count - 1) % count,
            (None, true) => 0,
            (None, false) => count - 1,
        };
        self.focus(Some(usable[next]));
    }
}

/// Centres the popup over the icon, or under it if the taskbar is at the top.
fn position(
    icon: (f64, f64),
    icon_size: (f64, f64),
    monitor: (f64, f64),
    monitor_width: f64,
    size: (f64, f64),
    margin: f64,
) -> (f64, f64) {
    let right = monitor.0 + monitor_width - size.0 - margin;
    let x = (icon.0 + (icon_size.0 - size.0) / 2.0)
        .min(right)
        .max(monitor.0 + margin);
    let above = icon.1 - size.1 - margin;
    let y = if above >= monitor.1 {
        above
    } else {
        icon.1 + icon_size.1 + margin
    };
    (x, y)
}

/// Windows 11 also gives rounded windows a shadow. Windows 10 ignores this.
#[cfg(windows)]
fn round_corners(window: &Window) {
    use tao::platform::windows::WindowExtWindows;
    use windows_sys::Win32::Graphics::Dwm::{
        DWMWA_WINDOW_CORNER_PREFERENCE, DWMWCP_ROUND, DwmSetWindowAttribute,
    };
    let preference = DWMWCP_ROUND;
    // SAFETY: the window is open, and the pointer and size describe `preference`.
    unsafe {
        DwmSetWindowAttribute(
            window.hwnd() as _,
            DWMWA_WINDOW_CORNER_PREFERENCE as u32,
            (&raw const preference).cast(),
            size_of_val(&preference) as u32,
        );
    }
}

#[cfg(test)]
mod tests {
    use super::position;

    #[test]
    fn stays_on_screen_next_to_the_icon() {
        let place = |icon| position(icon, (24.0, 40.0), (0.0, 0.0), 1920.0, (328.0, 381.0), 12.0);
        // Taskbar at the bottom, with the icon in the middle and then at the edge.
        assert_eq!(place((1000.0, 1040.0)), (848.0, 647.0));
        assert_eq!(place((1890.0, 1040.0)), (1580.0, 647.0));
        // Taskbar at the top and at the left.
        assert_eq!(place((1000.0, 0.0)), (848.0, 52.0));
        assert_eq!(place((0.0, 1000.0)), (12.0, 607.0));
    }
}
