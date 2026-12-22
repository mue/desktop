mod login;
mod state;

use std::{
    panic::{self, AssertUnwindSafe},
    path::PathBuf,
    thread,
    time::{Duration, SystemTime},
};

use auto_launch::AutoLaunch;

use crate::{
    photo::{self, Photo},
    send,
    settings::Settings,
    update,
};

pub use state::{Action, State, UserEvent};

const WEBSITE_URL: &str = "https://muetab.com";

const RETRY_DELAY: Duration = Duration::from_secs(5 * 60);
const SETTLE_DELAY: Duration = Duration::from_secs(2);

const UPDATE_INTERVAL: Duration = Duration::from_secs(24 * 60 * 60);
const CLOCK_INTERVAL: Duration = Duration::from_secs(60);

pub struct App {
    pub state: State,
    data_dir: PathBuf,
    auto_launch: AutoLaunch,
    next_change: SystemTime,
    next_download: Option<SystemTime>,
    next_update_check: SystemTime,
    busy: bool,
}

impl App {
    pub fn new(data_dir: PathBuf) -> Self {
        let mut app = Self {
            state: State {
                photo: Photo::current(&data_dir),
                settings: Settings::load(&data_dir),
                ..State::default()
            },
            data_dir,
            auto_launch: login::auto_launch(),
            next_change: SystemTime::now(),
            next_download: Some(SystemTime::now()),
            next_update_check: SystemTime::now(),
            busy: false,
        };

        app.refresh_login();
        app.schedule_change();
        app
    }

    pub fn refresh_login(&mut self) {
        self.state.login = self.auto_launch.is_enabled().unwrap_or(false);
    }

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

            Action::Quit => {}
        }

        self.state.settings.save(&self.data_dir);
        if self.state.settings.query() != old_query {
            self.next_download = Some(SystemTime::now() + SETTLE_DELAY);
        }
    }

    pub fn work(&mut self) -> Option<Duration> {
        let now = SystemTime::now();

        if now >= self.next_update_check {
            self.next_update_check = now + UPDATE_INTERVAL;
            self.check_for_update();
        }

        if self.busy {
            return None;
        }

        self.next_change = self.next_change.min(now + self.state.settings.interval());
        let next_download = self.next_download.unwrap_or(self.next_change);

        if now < self.next_change && now < next_download {
            let next = self.next_change.min(next_download);
            let wait = next.duration_since(now).unwrap_or_default();
            return Some(wait.min(CLOCK_INTERVAL));
        }

        self.busy = true;
        let changing = now >= self.next_change;
        self.state.changing = changing;

        if !changing {
            self.next_download = None;
        }

        let data_dir = self.data_dir.clone();
        let query = self.state.settings.query();

        thread::spawn(move || {
            send(if changing {
                UserEvent::Changed(attempt(|| {
                    photo::advance(&data_dir, &query, |photo| {
                        send(UserEvent::Chosen(photo.clone()));
                        photo.set_as_wallpaper()
                    })
                }))
            } else {
                UserEvent::Queued(attempt(|| photo::fill_queue(&data_dir, &query)))
            });
        });
        None
    }

    fn check_for_update(&self) {
        thread::spawn(|| match update::check() {
            Ok(Some(version)) => send(UserEvent::Update(version)),
            Ok(None) => {}
            Err(error) => log::warn!("could not check for an update: {error}"),
        });
    }

    pub fn show(&mut self, photo: Photo) {
        self.state.photo = Some(photo);
        self.state.changing = false;
        self.state.error = None;
    }

    pub fn finish_change(&mut self, result: Result<(), String>) {
        self.busy = false;
        self.next_download = Some(SystemTime::now());

        match result {
            Ok(()) if self.state.changing => {}
            Ok(()) => {
                self.next_change = SystemTime::now() + self.state.settings.interval();
            }

            Err(message) => {
                self.state.changing = false;
                log::warn!("could not change wallpaper: {message}");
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

        self.next_download.get_or_insert(next);
    }
}

fn attempt<T>(work: impl FnOnce() -> photo::Result<T>) -> Result<T, String> {
    match panic::catch_unwind(AssertUnwindSafe(work)) {
        Ok(result) => result.map_err(|error| error.to_string()),
        Err(_) => Err("something went wrong".into()),
    }
}

#[cfg(test)]
mod tests {
    use super::attempt;

    #[test]
    fn panics_become_errors() {
        assert_eq!(attempt(|| Ok(1)), Ok(1));
        assert_eq!(attempt::<()>(|| Err("no".into())), Err("no".into()));
        assert!(attempt::<()>(|| panic!("this is expected")).is_err());
    }
}
