#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod app;
mod logging;
mod photo;
mod settings;
mod ui;
mod update;
mod wallpaper;

use std::{
    cell::RefCell,
    fs::{self, File},
};

use slint::{Timer, TimerMode};

use app::{Action, App, State, UserEvent};
use ui::Ui;

thread_local! {
    static RUNNING: RefCell<Option<Running>> = const { RefCell::new(None) };
}

struct Running {
    app: App,
    ui: Ui,
    shown_state: State,
    timer: Timer,
}

fn main() {
    let data_dir = dirs::data_local_dir()
        .expect("no local data directory")
        .join("com.muetab.desktop");

    fs::create_dir_all(&data_dir).expect("could not create data directory");

    let lock = File::create(data_dir.join("lock")).expect("could not create lock file");
    if lock.try_lock().is_err() {
        return;
    }

    logging::start(&data_dir);

    let mut ui = Ui::new().expect("could not create the tray icon and popup");
    let app = App::new(data_dir);
    ui.update(&app.state);

    RUNNING.set(Some(Running {
        shown_state: app.state.clone(),
        app,
        ui,
        timer: Timer::default(),
    }));

    send(UserEvent::Wake);
    slint::run_event_loop_until_quit().expect("could not run the event loop");

    RUNNING.take();
}

fn send(event: UserEvent) {
    let _ = slint::invoke_from_event_loop(move || {
        RUNNING.with_borrow_mut(|running| {
            if let Some(running) = running {
                running.handle(event);
            }
        });
    });
}

impl Running {
    fn handle(&mut self, event: UserEvent) {
        let Self { app, ui, .. } = self;
        match event {
            UserEvent::Wake => {}
            UserEvent::OpenPopup => {
                app.refresh_login();
                ui.open_popup(&app.state);
            }

            UserEvent::ClosePopup => ui.close_popup(),
            UserEvent::Action(Action::Quit) => {
                let _ = slint::quit_event_loop();
                return;
            }

            UserEvent::Action(action) => {
                if let Action::Website | Action::Update = action {
                    ui.close_popup();
                }
                app.perform(action);
            }

            UserEvent::Chosen(photo) => app.show(photo),
            UserEvent::Changed(result) => app.finish_change(result),
            UserEvent::Queued(result) => app.finish_download(result),
            UserEvent::Update(version) => app.state.update = Some(version),
        }

        match app.work() {
            Some(wait) => self
                .timer
                .start(TimerMode::SingleShot, wait, || send(UserEvent::Wake)),
            None => self.timer.stop(),
        }

        if app.state != self.shown_state {
            ui.update(&app.state);
            self.shown_state = app.state.clone();
        }
    }
}
