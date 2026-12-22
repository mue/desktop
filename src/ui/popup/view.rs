//! Turns the app's state into a picture, using the design in popup.svg.

use std::sync::{Arc, LazyLock};

use resvg::{
    tiny_skia::{Pixmap, Rect, Transform},
    usvg::{
        Font, FontData, FontKey, FontResolver, ImageHrefResolver, ImageKind, Options, Resolvers,
        Tree,
    },
};

use crate::{
    app::{Action, State},
    settings::{CATEGORIES, INTERVALS, QUALITIES, THEMES},
};

const DESIGN: &str = include_str!("popup.svg");
pub const WIDTH: f32 = 328.0;
pub const HEIGHT: f32 = 341.0;
const MAX_INFO_WIDTH: f32 = 224.0;

/// The pages of the popup, as the classes that show them in popup.svg.
pub const MAIN: &str = "main";
pub const SETTINGS: &str = "settings";
const QUALITY_MENU: &str = "settings quality";
const THEME_MENU: &str = "settings theme";

/// The ids in popup.svg of everything that can be clicked, in keyboard order.
pub static CONTROLS: LazyLock<Vec<(&str, Action)>> = LazyLock::new(|| {
    let mut controls = vec![("change", Action::Change)];
    controls.extend(INTERVALS.map(|(id, _, minutes)| (id, Action::SetInterval(minutes))));
    controls.push(("all", Action::AllCategories));
    controls.extend(CATEGORIES.map(|(id, _)| (id, Action::ToggleCategory(id))));
    controls.push(("quality", Action::Open(QUALITY_MENU)));
    controls.extend(QUALITIES.map(|(id, _)| (id, Action::SetQuality(id))));
    controls.push(("theme", Action::Open(THEME_MENU)));
    controls.extend(THEMES.map(|(id, _)| (id, Action::SetTheme(id))));
    controls.push(("open-settings", Action::Open(SETTINGS)));
    controls.push(("update", Action::Update));
    controls.push(("login", Action::ToggleLogin));
    controls.push(("close-settings", Action::Open(MAIN)));
    controls.push(("website", Action::Website));
    controls.push(("quit", Action::Quit));
    controls
});

pub struct View {
    pub scale: f32,
    pub system_dark: bool,
    pub page: &'static str,
    pub hovered: Option<usize>,
    pub focused: Option<usize>,
    /// The JPEG to show at the top.
    pub photo: Option<Arc<Vec<u8>>>,
    /// Where each of the controls was last drawn, unless it's on the other page.
    areas: Vec<Option<Rect>>,
}

impl View {
    pub fn new(scale: f32, system_dark: bool, photo: Option<Arc<Vec<u8>>>) -> Self {
        Self {
            scale,
            system_dark,
            page: MAIN,
            hovered: None,
            focused: None,
            photo,
            areas: Vec::new(),
        }
    }

    /// Finds the control at a position in physical pixels.
    pub fn control_at(&self, (x, y): (f64, f64)) -> Option<usize> {
        let (x, y) = (x as f32 / self.scale, y as f32 / self.scale);
        (0..CONTROLS.len()).find(|control| {
            self.is_usable(*control)
                && self.areas[*control].is_some_and(|area| {
                    (area.left()..area.right()).contains(&x)
                        && (area.top()..area.bottom()).contains(&y)
                })
        })
    }

    pub fn is_menu_open(&self) -> bool {
        self.page == QUALITY_MENU || self.page == THEME_MENU
    }

    /// Whether the control is on this page, and not behind an open menu.
    pub fn is_usable(&self, control: usize) -> bool {
        let in_menu = matches!(
            CONTROLS[control].1,
            Action::SetQuality(_) | Action::SetTheme(_)
        );
        self.areas[control].is_some() && in_menu == self.is_menu_open()
    }

    pub fn draw(&mut self, state: &State) -> Pixmap {
        let theme = match state.settings.theme.as_str() {
            "auto" if self.system_dark => "dark",
            theme => theme,
        };
        let (title, subtitle) = state.status();
        let (title, title_width) = fit("title", &title);
        let (subtitle, subtitle_width) = fit("subtitle", &subtitle);
        let mut svg = DESIGN
            .replace("{theme}", theme)
            .replace("{page}", self.page)
            .replace(
                "{update}",
                if state.update.is_some() {
                    "has-update"
                } else {
                    ""
                },
            )
            .replace("{quality}", label(&QUALITIES, &state.settings.quality))
            .replace("{theme_name}", label(&THEMES, &state.settings.theme))
            .replace(
                "{title_y}",
                if subtitle.is_empty() { "165" } else { "156.5" },
            )
            .replace(
                "{info_width}",
                &(title_width.max(subtitle_width) + 24.0).to_string(),
            )
            .replace("{title}", &title)
            .replace("{subtitle}", &subtitle);
        for (index, (id, action)) in CONTROLS.iter().enumerate() {
            let disabled = !state.is_enabled(*action);
            let classes = [
                (self.hovered == Some(index) && !disabled, "hover"),
                (self.focused == Some(index), "focus"),
                (disabled, "disabled"),
                (state.is_on(*action), "on"),
            ];
            let classes: Vec<_> = classes.iter().filter(|c| c.0).map(|c| c.1).collect();
            svg = svg.replace(
                &format!("id=\"{id}\""),
                &format!("id=\"{id}\" class=\"{}\"", classes.join(" ")),
            );
        }

        let tree = parse(&svg, self.photo.clone());
        self.areas = CONTROLS.iter().map(|(id, _)| bounds(&tree, id)).collect();
        let size = |length: f32| (length * self.scale).round() as u32;
        let mut pixmap = Pixmap::new(size(WIDTH), size(HEIGHT)).expect("popup is not empty");
        let scale = Transform::from_scale(self.scale, self.scale);
        resvg::render(&tree, scale, &mut pixmap.as_mut());
        pixmap
    }
}

fn label(options: &[(&str, &'static str)], id: &str) -> &'static str {
    options.iter().find(|o| o.0 == id).map_or("", |o| o.1)
}

fn parse(svg: &str, photo: Option<Arc<Vec<u8>>>) -> Tree {
    let resolvers = Resolvers {
        image_href: ImageHrefResolver {
            resolve_data: Box::new(|_, _, _, _| None),
            resolve_string: Box::new(move |_, _, _| photo.clone().map(ImageKind::JPEG)),
        },
        font: &Lexend,
    };
    Tree::from_str(svg, &Options::default(), &resolvers).expect("popup.svg is valid")
}

fn bounds(tree: &Tree, id: &str) -> Option<Rect> {
    tree.node_by_id(id)?.abs_bounding_box()
}

/// Escapes the text, shortening it if it's too wide, and measures it.
fn fit(id: &str, text: &str) -> (String, f32) {
    let style = &DESIGN[DESIGN.find("<style>").unwrap()..DESIGN.find("<defs>").unwrap()];
    let measure = |text: &str| {
        let text = text.replace('&', "&amp;").replace('<', "&lt;");
        let svg = format!(
            r#"<svg xmlns="http://www.w3.org/2000/svg">{style}<text id="{id}">{text}</text></svg>"#
        );
        let width = bounds(&parse(&svg, None), id).map_or(0.0, |bounds| bounds.width());
        (text, width)
    };
    let mut fitted = measure(text);
    let mut length = text.chars().count();
    while fitted.1 > MAX_INFO_WIDTH && length > 0 {
        length -= 1;
        let start: String = text.chars().take(length).collect();
        fitted = measure(&format!("{}…", start.trim_end()));
    }
    fitted
}

/// Uses Lexend Deca for all text.
struct Lexend;

impl FontResolver for Lexend {
    fn select_font(&self, _: &Font) -> Option<FontKey> {
        Some(FontKey(0))
    }

    fn select_fallback(&self, _: char, _: &Font, _: &[FontKey]) -> Option<FontKey> {
        None
    }

    fn load(&self, _: FontKey) -> Option<FontData> {
        let font: &[u8] = include_bytes!("../../../assets/fonts/LexendDeca.ttf");
        Some(FontData::new(font, 0))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn clicks_find_the_right_control() {
        let state = State::default();
        let mut view = View::new(2.0, true, None);
        view.draw(&state);
        let action_at = |view: &View, x, y| {
            let control = view.control_at((x * 2.0, y * 2.0));
            control.map(|index| CONTROLS[index].1)
        };
        assert_eq!(action_at(&view, 5.0, 5.0), None);
        assert_eq!(action_at(&view, 292.0, 160.0), Some(Action::Change));
        assert_eq!(action_at(&view, 38.0, 260.0), Some(Action::SetInterval(15)));
        assert_eq!(action_at(&view, 42.0, 317.0), Some(Action::Open(SETTINGS)));
        assert_eq!(action_at(&view, 298.0, 317.0), Some(Action::Quit));

        // The update button only shows when there is one.
        assert_eq!(action_at(&view, 176.0, 317.0), None);
        let updated = State {
            update: Some("1.0.0".into()),
            ..State::default()
        };
        view.draw(&updated);
        assert_eq!(action_at(&view, 176.0, 317.0), Some(Action::Update));

        view.page = SETTINGS;
        view.draw(&state);
        assert_eq!(action_at(&view, 38.0, 61.0), Some(Action::AllCategories));
        assert_eq!(
            action_at(&view, 126.0, 97.0),
            Some(Action::ToggleCategory("animals"))
        );
        assert_eq!(
            action_at(&view, 250.0, 149.0),
            Some(Action::Open(QUALITY_MENU))
        );
        assert_eq!(
            action_at(&view, 250.0, 195.0),
            Some(Action::Open(THEME_MENU))
        );
        assert_eq!(action_at(&view, 290.0, 241.0), Some(Action::ToggleLogin));
        assert_eq!(action_at(&view, 32.0, 317.0), Some(Action::Open(MAIN)));
        assert_eq!(action_at(&view, 271.0, 317.0), Some(Action::Website));

        view.page = QUALITY_MENU;
        view.draw(&state);
        assert_eq!(
            action_at(&view, 250.0, 149.0),
            Some(Action::SetQuality("original"))
        );
        assert_eq!(
            action_at(&view, 250.0, 239.0),
            Some(Action::SetQuality("datasaver"))
        );
        // Controls behind the menu can't be clicked.
        assert_eq!(action_at(&view, 38.0, 61.0), None);

        view.page = THEME_MENU;
        view.draw(&state);
        assert_eq!(
            action_at(&view, 250.0, 255.0),
            Some(Action::SetTheme("dark"))
        );
    }

    #[test]
    fn text_is_shortened_and_escaped() {
        let (text, width) = fit("title", "Llanfairpwllgwyngyllgogerychwyrndrobwll, UK");
        assert!(text.ends_with('…') && width <= MAX_INFO_WIDTH);
        assert_eq!(fit("title", "A & <B>").0, "A &amp; &lt;B>");
    }
}
