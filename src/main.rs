#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod app;
mod logging;
mod photo;
mod settings;
mod ui;
mod update;
mod wallpaper;

use std::fs::{self, File};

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
        .join("com.muetab.desktop");
    fs::create_dir_all(&data_dir).expect("could not create data directory");

    // Held until exit, so that a second copy of the app closes straight away.
    let lock = File::create(data_dir.join("lock")).expect("could not create lock file");
    if lock.try_lock().is_err() {
        return;
    }
    logging::start(&data_dir);

    #[cfg_attr(not(target_os = "macos"), allow(unused_mut))]
    let mut event_loop = EventLoopBuilder::<UserEvent>::with_user_event().build();
    // Keeps the app out of the Dock.
    #[cfg(target_os = "macos")]
    {
        use tao::platform::macos::{ActivationPolicy, EventLoopExtMacOS};
        event_loop.set_activation_policy(ActivationPolicy::Accessory);
    }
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
            Event::UserEvent(UserEvent::Update(version)) => app.state.update = Some(version),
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
    let icon = image::load_from_memory(include_bytes!("../assets/img/tray.png"))
        .expect("icon is a valid PNG")
        .into_rgba8();
    let (width, height) = icon.dimensions();
    Icon::from_rgba(icon.into_raw(), width, height).expect("icon is valid RGBA")
}
