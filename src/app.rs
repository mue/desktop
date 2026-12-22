use std::{
    path::PathBuf,
    thread,
    time::{Duration, Instant, SystemTime},
};

use auto_launch::{AutoLaunch, AutoLaunchBuilder, WindowsEnableMode};
use tao::event_loop::{ControlFlow, EventLoopProxy};

use crate::{
    photo::{self, Photo},
    settings::Settings,
    update,
};

const WEBSITE_URL: &str = "https://muetab.com";
const RETRY_DELAY: Duration = Duration::from_secs(5 * 60);
/// How long to wait for more changes to the settings before downloading photos for them.
const SETTLE_DELAY: Duration = Duration::from_secs(2);
const UPDATE_INTERVAL: Duration = Duration::from_secs(24 * 60 * 60);
/// `Instant` stops while the computer sleeps, so the clock is checked at least this often.
const CLOCK_INTERVAL: Duration = Duration::from_secs(60);

pub enum UserEvent {
    #[cfg_attr(target_os = "linux", allow(dead_code))]
    Tray(tray_icon::TrayIconEvent),
    Action(Action),
    /// A new photo is about to become the wallpaper.
    Chosen(Photo),
    /// The wallpaper changed, or couldn't.
    Changed(Result<(), String>),
    /// A photo was added to the queue, which may be full now.
    Queued(Result<bool, String>),
    /// A newer version of the app is out.
    Update(String),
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
    Update,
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
    /// The newer version that is available.
    pub update: Option<String>,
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
            Action::Change | Action::Open(_) | Action::Website | Action::Update | Action::Quit => {
                false
            }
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
    next_change: SystemTime,
    /// When to download another photo, unless the queue is full.
    next_download: Option<SystemTime>,
    next_update_check: SystemTime,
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
            next_change: SystemTime::now(),
            next_download: Some(SystemTime::now()),
            next_update_check: SystemTime::now(),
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
        self.next_change = SystemTime::now() + self.state.settings.interval().saturating_sub(age);
    }

    pub fn perform(&mut self, action: Action) {
        let old_query = self.state.settings.query();
        let settings = &mut self.state.settings;
        match action {
            Action::Change => {
                self.state.changing = true;
                self.next_change = SystemTime::now();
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
                self.state.error = result.err().map(|error| {
                    log::warn!("could not change start at login: {error}");
                    ("Couldn't change start at login", "Please try again")
                });
                self.refresh_login();
            }
            Action::Website => {
                let _ = open::that(WEBSITE_URL);
            }
            Action::Update => {
                let _ = open::that(update::DOWNLOAD_URL);
            }
            Action::Open(_) | Action::Quit => {}
        }
        self.state.settings.save(&self.data_dir);
        // The photos in the queue are for other categories or another quality.
        if self.state.settings.query() != old_query {
            self.next_download = Some(SystemTime::now() + SETTLE_DELAY);
        }
    }

    /// Changes the wallpaper, downloads a photo or looks for an update if it's time to,
    /// and returns when to check again.
    pub fn work(&mut self) -> ControlFlow {
        let now = SystemTime::now();
        if now >= self.next_update_check {
            self.next_update_check = now + UPDATE_INTERVAL;
            self.check_for_update();
        }
        if self.busy {
            return ControlFlow::Wait;
        }
        // The clock may have been set back.
        self.next_change = self.next_change.min(now + self.state.settings.interval());
        let next_download = self.next_download.unwrap_or(self.next_change);
        if now < self.next_change && now < next_download {
            let next = self.next_change.min(next_download);
            let wait = next.duration_since(now).unwrap_or_default();
            return ControlFlow::WaitUntil(Instant::now() + wait.min(CLOCK_INTERVAL));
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
                let result = photo::advance(&data_dir, &query, |photo| {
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

    fn check_for_update(&self) {
        let proxy = self.proxy.clone();
        thread::spawn(move || match update::check() {
            Ok(Some(version)) => {
                let _ = proxy.send_event(UserEvent::Update(version));
            }
            Ok(None) => {}
            Err(error) => log::warn!("could not check for an update: {error}"),
        });
    }

    /// Shows the photo straight away, as setting the wallpaper can take a while.
    pub fn show(&mut self, photo: Photo) {
        self.state.photo = Some(photo);
        self.state.changing = false;
        self.state.error = None;
    }

    pub fn finish_change(&mut self, result: Result<(), String>) {
        self.busy = false;
        self.next_download = Some(SystemTime::now());
        match result {
            // Another change was asked for while this one was finishing.
            Ok(()) if self.state.changing => {}
            Ok(()) => {
                self.next_change = SystemTime::now() + self.state.settings.interval();
            }
            Err(message) => {
                self.state.changing = false;
                log::warn!("could not change wallpaper: {message}");
                // The old wallpaper is still there.
                self.state.photo = Photo::current(&self.data_dir);
                self.state.error = Some(("Couldn't change wallpaper", "Trying again in 5 minutes"));
                self.next_change = SystemTime::now() + RETRY_DELAY;
                self.next_download = Some(self.next_change);
            }
        }
    }

    pub fn finish_download(&mut self, result: Result<bool, String>) {
        self.busy = false;
        let next = match result {
            Ok(true) => return,
            Ok(false) => SystemTime::now(),
            Err(message) => {
                log::warn!("could not download a photo: {message}");
                SystemTime::now() + RETRY_DELAY
            }
        };
        // The settings may have changed since, which already chose a time.
        self.next_download.get_or_insert(next);
    }
}

fn auto_launch() -> AutoLaunch {
    AutoLaunchBuilder::new()
        .set_app_name("Mue Desktop")
        .set_app_path(&executable().to_string_lossy())
        .set_windows_enable_mode(WindowsEnableMode::CurrentUser)
        .build()
        .expect("start at login options are valid")
}

/// The file to run at login.
fn executable() -> PathBuf {
    let exe = std::env::current_exe().expect("no path to this executable");
    // An AppImage runs from a temporary folder, so use the AppImage itself. The variables
    // can also come from another AppImage that started this app.
    #[cfg(target_os = "linux")]
    if let (Some(image), Some(dir)) = (std::env::var_os("APPIMAGE"), std::env::var_os("APPDIR"))
        && exe.starts_with(dir)
    {
        return image.into();
    }
    exe
}
