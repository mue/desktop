use crate::{photo::Photo, settings::Settings};

pub enum UserEvent {
    Wake,
    OpenPopup,
    ClosePopup,
    Action(Action),
    Chosen(Photo),
    Changed(Result<(), String>),
    Queued(Result<bool, String>),
    Update(String),
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Action {
    Change,
    SetInterval(u64),
    AllCategories,
    ToggleCategory(&'static str),
    SetQuality(&'static str),
    SetTheme(&'static str),
    ToggleLogin,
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
    pub update: Option<String>,
}

impl State {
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
            Action::Change | Action::Website | Action::Update | Action::Quit => false,
        }
    }
}
