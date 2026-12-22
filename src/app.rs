use std::{
    path::PathBuf,
    thread,
    time::{Duration, Instant},
};

use auto_launch::{AutoLaunch, AutoLaunchBuilder, WindowsEnableMode};
use tao::event_loop::{ControlFlow, EventLoopProxy};

use crate::{
    photo::{self, Photo},
    settings::Settings,
};

const WEBSITE_URL: &str = "https://muetab.com";
const RETRY_DELAY: Duration = Duration::from_secs(5 * 60);

pub enum UserEvent {
    #[cfg_attr(target_os = "linux", allow(dead_code))]
    Tray(tray_icon::TrayIconEvent),
    #[cfg_attr(not(target_os = "linux"), allow(dead_code))]
    Action(Action),
    /// A new photo is about to become the wallpaper.
    Chosen(Photo),
    /// The wallpaper changed, or couldn't.
    Changed(Result<(), String>),
    /// A photo was added to the queue, which may be full now.
    Queued(Result<bool, String>),
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Action {
    Change,
    SetInterval(u64),
    AllCategories,
    ToggleCategory(&'static str),
    SetQuality(&'static str),
    #[cfg_attr(target_os = "linux", allow(dead_code))]
    SetTheme(&'static str),
    ToggleLogin,
    /// Opens a page of the popup, which handles this itself.
    #[cfg_attr(target_os = "linux", allow(dead_code))]
    Open(&'static str),
    Website,
    Quit,
}

/// Everything the popup or menu shows.
#[derive(Clone, Default, PartialEq)]
pub struct State {
    pub photo: Option<Photo>,
    pub settings: Settings,
    pub login: bool,
    pub changing: bool,
    pub error: Option<(&'static str, &'static str)>,
}

impl State {
    /// A title and subtitle for the current photo, or for what is happening to it.
    pub fn status(&self) -> (String, String) {
        if self.changing {
            return (
                "Finding a photo…".into(),
                "This can take a few seconds".into(),
            );
        }
        if let Some((title, subtitle)) = self.error {
            return (title.into(), subtitle.into());
        }
        let Some(photo) = &self.photo else {
            return ("No photo yet".into(), String::new());
        };
        let title = photo.location.clone().unwrap_or("Mue photo".into());
        let photographer = photo.photographer.as_ref();
        (
            title,
            photographer.map_or(String::new(), |name| format!("Photo by {name}")),
        )
    }

    /// Whether to show an option as chosen.
    pub fn is_on(&self, action: Action) -> bool {
        let settings = &self.settings;
        match action {
            Action::SetInterval(minutes) => settings.minutes == minutes,
            Action::AllCategories => settings.categories.is_empty(),
            Action::ToggleCategory(name) => settings.categories.iter().any(|c| c == name),
            Action::SetQuality(name) => settings.quality == name,
            Action::SetTheme(name) => settings.theme == name,
            Action::ToggleLogin => self.login,
            Action::Change | Action::Open(_) | Action::Website | Action::Quit => false,
        }
    }

    pub fn is_enabled(&self, action: Action) -> bool {
        action != Action::Change || !self.changing
    }
}

pub struct App {
    pub state: State,
    pub proxy: EventLoopProxy<UserEvent>,
    data_dir: PathBuf,
    auto_launch: AutoLaunch,
    next_change: Instant,
    /// When to download another photo, unless the queue is full.
    next_download: Option<Instant>,
    /// Whether a thread is changing the wallpaper or downloading. Only one runs at a time.
    busy: bool,
}

impl App {
    pub fn new(data_dir: PathBuf, proxy: EventLoopProxy<UserEvent>) -> Self {
        let mut app = Self {
            state: State {
                photo: Photo::current(&data_dir),
                settings: Settings::load(&data_dir),
                ..State::default()
            },
            proxy,
            data_dir,
            auto_launch: auto_launch(),
            next_change: Instant::now(),
            next_download: Some(Instant::now()),
            busy: false,
        };
        app.refresh_login();
        app.schedule_change();
        app
    }

    /// Start at login can also be changed outside the app, such as in Task Manager.
    pub fn refresh_login(&mut self) {
        self.state.login = self.auto_launch.is_enabled().unwrap_or(false);
    }

    /// Counts from when the wallpaper last changed, so that restarting the app or
    /// choosing another interval doesn't start the wait again.
    fn schedule_change(&mut self) {
        let age = self.state.photo.as_ref().map_or(Duration::MAX, Photo::age);
        self.next_change = Instant::now() + self.state.settings.interval().saturating_sub(age);
    }

    pub fn perform(&mut self, action: Action) {
        let settings = &mut self.state.settings;
        match action {
            Action::Change => {
                self.state.changing = true;
                self.next_change = Instant::now();
            }
            Action::SetInterval(minutes) => {
                settings.minutes = minutes;
                self.schedule_change();
            }
            Action::AllCategories => settings.categories.clear(),
            Action::ToggleCategory(name) => settings.toggle_category(name),
            Action::SetQuality(name) => settings.quality = name.into(),
            Action::SetTheme(name) => settings.theme = name.into(),
            Action::ToggleLogin => {
                let result = if self.state.login {
                    self.auto_launch.disable()
                } else {
                    self.auto_launch.enable()
                };
                self.state.error = result
                    .is_err()
                    .then_some(("Couldn't change start at login", "Please try again"));
                self.refresh_login();
            }
            Action::Website => {
                let _ = open::that(WEBSITE_URL);
            }
            Action::Open(_) | Action::Quit => {}
        }
        self.state.settings.save(&self.data_dir);
        // The photos in the queue may be for other categories or another quality.
        self.next_download = Some(Instant::now());
    }

    /// Changes the wallpaper or downloads a photo if it's time to, and returns when to
    /// check again.
    pub fn work(&mut self) -> ControlFlow {
        if self.busy {
            return ControlFlow::Wait;
        }
        let now = Instant::now();
        let next_download = self.next_download.unwrap_or(self.next_change);
        if now < self.next_change && now < next_download {
            return ControlFlow::WaitUntil(self.next_change.min(next_download));
        }

        self.busy = true;
        let changing = now >= self.next_change;
        self.state.changing = changing;
        if !changing {
            self.next_download = None;
        }
        let data_dir = self.data_dir.clone();
        let query = self.state.settings.query();
        let proxy = self.proxy.clone();
        thread::spawn(move || {
            let _ = proxy.send_event(if changing {
                let result = photo::advance(&data_dir, &query).and_then(|photo| {
                    let _ = proxy.send_event(UserEvent::Chosen(photo.clone()));
                    photo.set_as_wallpaper()
                });
                UserEvent::Changed(result.map_err(|error| error.to_string()))
            } else {
                let result = photo::fill_queue(&data_dir, &query);
                UserEvent::Queued(result.map_err(|error| error.to_string()))
            });
        });
        ControlFlow::Wait
    }

    /// Shows the photo straight away, as setting the wallpaper can take a while.
    pub fn show(&mut self, photo: Photo) {
        self.state.photo = Some(photo);
        self.state.changing = false;
        self.state.error = None;
    }

    pub fn finish_change(&mut self, result: Result<(), String>) {
        self.busy = false;
        self.next_download = Some(Instant::now());
        match result {
            // Another change was asked for while this one was finishing.
            Ok(()) if self.state.changing => {}
            Ok(()) => self.next_change = Instant::now() + self.state.settings.interval(),
            Err(message) => {
                self.state.changing = false;
                eprintln!("could not change wallpaper: {message}");
                self.state.error = Some(("Couldn't change wallpaper", "Trying again in 5 minutes"));
                self.next_change = Instant::now() + RETRY_DELAY;
                self.next_download = Some(self.next_change);
            }
        }
    }

    pub fn finish_download(&mut self, result: Result<bool, String>) {
        self.busy = false;
        match result {
            Ok(true) => {}
            Ok(false) => self.next_download = Some(Instant::now()),
            Err(message) => {
                eprintln!("could not download a photo: {message}");
                self.next_download = Some(Instant::now() + RETRY_DELAY);
            }
        }
    }
}

fn auto_launch() -> AutoLaunch {
    let exe = std::env::current_exe().expect("no path to this executable");
    AutoLaunchBuilder::new()
        .set_app_name("Mue Desktop")
        .set_app_path(&exe.to_string_lossy())
        .set_windows_enable_mode(WindowsEnableMode::CurrentUser)
        .build()
        .expect("start at login options are valid")
}
