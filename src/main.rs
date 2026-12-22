#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod app;
mod photo;
mod settings;

// Linux tray icons can only open a normal menu.
#[cfg(target_os = "linux")]
#[path = "menu.rs"]
mod ui;
#[cfg(not(target_os = "linux"))]
#[path = "popup/mod.rs"]
mod ui;

use std::fs::{self, File};

use image::imageops::FilterType;
use tao::{
    event::{Event, StartCause},
    event_loop::{ControlFlow, EventLoopBuilder},
};
use tray_icon::{Icon, TrayIconBuilder};

use app::{Action, App, UserEvent};
use ui::Ui;

fn main() {
    let data_dir = dirs::data_local_dir()
        .expect("no local data directory")
        .join("Mue Desktop");
    fs::create_dir_all(&data_dir).expect("could not create data directory");

    // Held until exit, so that a second copy of the app closes straight away.
    let lock = File::create(data_dir.join("lock")).expect("could not create lock file");
    if lock.try_lock().is_err() {
        return;
    }

    let event_loop = EventLoopBuilder::<UserEvent>::with_user_event().build();
    let mut app = App::new(data_dir, event_loop.create_proxy());
    let mut ui = None;
    let mut shown_state = app.state.clone();
    let mut tray = None;

    event_loop.run(move |event, target, control_flow| {
        let _ = &lock;

        if let Event::NewEvents(StartCause::Init) = event {
            let created = Ui::new(&app);
            let builder = TrayIconBuilder::new()
                .with_tooltip("Mue")
                .with_icon(load_icon());
            tray = Some(
                created
                    .attach(builder)
                    .build()
                    .expect("could not create tray icon"),
            );
            ui = Some(created);
        }
        let Some(ui) = &mut ui else { return };

        if let Event::UserEvent(UserEvent::Tray(_)) = event {
            app.refresh_login();
        }
        let mut action = ui.handle(&event, target, &app.state);
        match event {
            Event::UserEvent(UserEvent::Action(chosen)) => action = Some(chosen),
            Event::UserEvent(UserEvent::Chosen(photo)) => app.show(photo),
            Event::UserEvent(UserEvent::Changed(result)) => app.finish_change(result),
            Event::UserEvent(UserEvent::Queued(result)) => app.finish_download(result),
            _ => {}
        }
        match action {
            Some(Action::Quit) => {
                tray.take();
                *control_flow = ControlFlow::Exit;
                return;
            }
            Some(action) => app.perform(action),
            None => {}
        }
        *control_flow = app.work();

        if app.state != shown_state {
            ui.update(&app.state);
            shown_state = app.state.clone();
        }
    });
}

fn load_icon() -> Icon {
    let icon = image::load_from_memory(include_bytes!("../assets/img/icon.png"))
        .expect("icon is a valid PNG")
        .resize(64, 64, FilterType::Lanczos3)
        .into_rgba8();
    let (width, height) = icon.dimensions();
    Icon::from_rgba(icon.into_raw(), width, height).expect("icon is valid RGBA")
}
