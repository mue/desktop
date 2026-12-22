use slint::{Model as _, ModelRc, VecModel};

use super::{Choice, HAS_MENU, Model};
use crate::{
    app::{Action, State, UserEvent},
    send,
    settings::{CATEGORIES, INTERVALS, QUALITIES, THEMES},
};

pub fn connect(model: &Model) {
    let act = |action| send(UserEvent::Action(action));
    model.set_has_menu(HAS_MENU);
    model.on_change(move || act(Action::Change));
    model.on_set_interval(move |index| act(Action::SetInterval(INTERVALS[index as usize].2)));
    model.on_set_category(move |index| {
        act(match index {
            0 => Action::AllCategories,
            _ => Action::ToggleCategory(CATEGORIES[index as usize - 1].0),
        });
    });

    model.on_set_quality(move |index| act(Action::SetQuality(QUALITIES[index as usize].0)));
    model.on_set_theme(move |index| act(Action::SetTheme(THEMES[index as usize].0)));
    model.on_toggle_login(move || act(Action::ToggleLogin));
    model.on_open_website(move || act(Action::Website));
    model.on_open_update(move || act(Action::Update));
    model.on_quit(move || act(Action::Quit));

    model.on_open_popup(|| send(UserEvent::OpenPopup));
    model.on_close_popup(|| send(UserEvent::ClosePopup));
}

pub fn fill(model: &Model, state: &State) {
    let choice = |label: &str, short: &str, action| Choice {
        label: label.into(),
        short: short.into(),
        on: state.is_on(action),
    };

    let settings = &state.settings;
    let mut categories = vec![choice("All", "All", Action::AllCategories)];
    categories.extend(CATEGORIES.map(|(id, name)| choice(name, name, Action::ToggleCategory(id))));
    let (title, subtitle) = state.status();

    model.set_title(title.into());
    model.set_subtitle(subtitle.into());
    model.set_changing(state.changing);

    model.set_intervals(list(
        model.get_intervals(),
        INTERVALS.map(|(short, label, minutes)| choice(label, short, Action::SetInterval(minutes))),
    ));

    model.set_categories(list(model.get_categories(), categories));
    model.set_qualities(list(
        model.get_qualities(),
        QUALITIES.map(|(id, name)| choice(name, name, Action::SetQuality(id))),
    ));

    model.set_themes(list(
        model.get_themes(),
        THEMES.map(|(id, name)| choice(name, name, Action::SetTheme(id))),
    ));

    model.set_quality(label(&QUALITIES, &settings.quality).into());
    model.set_theme(label(&THEMES, &settings.theme).into());
    model.set_login(state.login);
    model.set_update(state.update.clone().unwrap_or_default().into());
}

fn list(current: ModelRc<Choice>, choices: impl Into<Vec<Choice>>) -> ModelRc<Choice> {
    let choices = choices.into();
    if current.row_count() != choices.len() {
        return ModelRc::new(VecModel::from(choices));
    }

    for (index, choice) in choices.into_iter().enumerate() {
        if current.row_data(index).as_ref() != Some(&choice) {
            current.set_row_data(index, choice);
        }
    }

    current
}

fn label(options: &[(&str, &'static str)], id: &str) -> &'static str {
    options.iter().find(|o| o.0 == id).map_or("", |o| o.1)
}
