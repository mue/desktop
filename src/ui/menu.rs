use tray_icon::menu::{
    CheckMenuItem, ContextMenu, Menu, MenuEvent, MenuItem, PredefinedMenuItem, Submenu,
};

use crate::{
    app::{Action, App, State, UserEvent},
    settings::{CATEGORIES, INTERVALS, QUALITIES},
};

/// A normal tray menu.
pub struct TrayMenu {
    menu: Menu,
    status: MenuItem,
    change: MenuItem,
    /// Only in the menu once there is an update.
    update: MenuItem,
    options: Vec<(CheckMenuItem, Action)>,
}

impl TrayMenu {
    pub fn new(app: &App) -> Self {
        let proxy = app.proxy.clone();
        let status = MenuItem::new("", false, None);
        let change = MenuItem::new("Change wallpaper", true, None);
        let option = |label, action| (CheckMenuItem::new(label, true, false, None), action);
        let intervals =
            INTERVALS.map(|(_, label, minutes)| option(label, Action::SetInterval(minutes)));
        let mut categories = vec![option("All", Action::AllCategories)];
        categories
            .extend(CATEGORIES.map(|(name, label)| option(label, Action::ToggleCategory(name))));
        let qualities = QUALITIES.map(|(name, label)| option(label, Action::SetQuality(name)));
        let login = option("Start at login", Action::ToggleLogin);
        let update = MenuItem::new("", true, None);
        let website = MenuItem::new("Mue Website", true, None);
        let quit = MenuItem::new("Quit", true, None);
        let menu = Menu::with_items(&[
            &status,
            &change,
            &PredefinedMenuItem::separator(),
            &submenu("Change every", &intervals),
            &submenu("Categories", &categories),
            &submenu("Quality", &qualities),
            &login.0,
            &PredefinedMenuItem::separator(),
            &website,
            &quit,
        ])
        .expect("could not build menu");

        let mut options = vec![login];
        options.extend(intervals);
        options.extend(categories);
        options.extend(qualities);
        let mut actions = vec![
            (change.id().clone(), Action::Change),
            (update.id().clone(), Action::Update),
            (website.id().clone(), Action::Website),
            (quit.id().clone(), Action::Quit),
        ];
        actions.extend(
            options
                .iter()
                .map(|(item, action)| (item.id().clone(), *action)),
        );
        MenuEvent::set_event_handler(Some(std::sync::Arc::new(move |event: MenuEvent| {
            if let Some((_, action)) = actions.iter().find(|(id, _)| *id == event.id) {
                let _ = proxy.send_event(UserEvent::Action(*action));
            }
        })));

        let mut ui = Self {
            menu,
            status,
            change,
            update,
            options,
        };
        ui.update(&app.state);
        ui
    }

    pub fn context_menu(&self) -> Box<dyn ContextMenu> {
        Box::new(self.menu.clone())
    }

    pub fn update(&mut self, state: &State) {
        let (title, subtitle) = state.status();
        self.status.set_text(if subtitle.is_empty() {
            title
        } else {
            format!("{title} - {subtitle}")
        });
        if let Some(version) = &state.update {
            if self.update.text().is_empty() {
                self.menu
                    .insert(&self.update, 2)
                    .expect("could not add to menu");
            }
            self.update.set_text(format!("Get version {version}"));
        }
        self.change.set_enabled(state.is_enabled(Action::Change));
        for (item, action) in &self.options {
            item.set_checked(state.is_on(*action));
        }
    }
}

fn submenu(label: &str, options: &[(CheckMenuItem, Action)]) -> Submenu {
    let menu = Submenu::new(label, true);
    for (item, _) in options {
        menu.append(item).expect("could not build menu");
    }
    menu
}
