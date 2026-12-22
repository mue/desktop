use std::{cell::RefCell, rc::Rc};

use slint::{
    LogicalPosition, PhysicalSize, Rgb8Pixel,
    platform::{
        Key, Platform, PointerEventButton, WindowAdapter, WindowEvent,
        software_renderer::{MinimalSoftwareWindow, RepaintBufferType},
    },
};

use super::{model::fill, *};

struct TestPlatform(Rc<MinimalSoftwareWindow>);

impl Platform for TestPlatform {
    fn create_window_adapter(&self) -> Result<Rc<dyn WindowAdapter>, PlatformError> {
        Ok(self.0.clone())
    }
}

struct Screen(Rc<MinimalSoftwareWindow>);

impl Screen {
    fn click(&self, x: f32, y: f32) {
        let position = LogicalPosition::new(x, y);
        let button = PointerEventButton::Left;
        self.0
            .dispatch_event(WindowEvent::PointerMoved { position });
        self.0
            .dispatch_event(WindowEvent::PointerPressed { position, button });
        self.0
            .dispatch_event(WindowEvent::PointerReleased { position, button });
    }

    fn press(&self, key: impl Into<slint::SharedString>) {
        let text = key.into();
        self.0
            .dispatch_event(WindowEvent::KeyPressed { text: text.clone() });
        self.0.dispatch_event(WindowEvent::KeyReleased { text });
        self.draw();
    }

    fn draw(&self) -> Vec<Rgb8Pixel> {
        slint::platform::update_timers_and_animations();
        let mut pixels = vec![Rgb8Pixel::default(); 328 * 341];
        self.0.request_redraw();
        self.0.draw_if_needed(|renderer| {
            renderer.render(&mut pixels, 328);
        });
        pixels
    }

    fn pixel(&self, x: usize, y: usize) -> [u8; 3] {
        self.draw()[y * 328 + x].into()
    }
}

#[test]
fn clicks_and_hovering_work_on_each_page() {
    let window = MinimalSoftwareWindow::new(RepaintBufferType::NewBuffer);
    window.set_size(PhysicalSize::new(328, 341));
    slint::platform::set_platform(Box::new(TestPlatform(window.clone()))).unwrap();

    let popup = Popup::new().unwrap();
    let model = Model::get(&popup);
    let mut state = State::default();

    state.settings.theme = "light".into();
    fill(&model, &state);
    popup.show().unwrap();

    let screen = Screen(window);
    screen.draw();

    let calls = Rc::new(RefCell::new(Vec::new()));
    let record = |name: &'static str| {
        let calls = calls.clone();
        move |index| calls.borrow_mut().push((name, index))
    };
    model.on_set_interval(record("interval"));
    model.on_set_category(record("category"));
    model.on_set_quality(record("quality"));
    model.on_set_theme(record("theme"));

    screen.click(38.0, 260.0);

    assert_eq!(screen.pixel(12, 317), [255, 255, 255]);
    screen.click(42.0, 317.0);
    assert_eq!(screen.pixel(12, 317), [245, 245, 245]);
    screen.click(126.0, 97.0);
    screen.click(250.0, 149.0);
    screen.draw();

    screen.click(38.0, 61.0);
    screen.click(250.0, 149.0);
    screen.draw();
    screen.click(250.0, 239.0);
    screen.draw();
    screen.click(250.0, 195.0);
    screen.draw();
    screen.click(250.0, 255.0);
    screen.draw();

    screen.click(32.0, 317.0);
    assert_eq!(screen.pixel(12, 317), [245, 245, 245]);
    screen.click(290.0, 260.0);
    assert_eq!(
        *calls.borrow(),
        [
            ("interval", 0),
            ("category", 4),
            ("quality", 3),
            ("theme", 2),
            ("interval", 5)
        ]
    );

    calls.borrow_mut().clear();
    popup.invoke_reset();

    screen.press(Key::Tab);
    screen.press(Key::Tab);
    screen.press(Key::Space);

    state.settings.minutes = 15;
    fill(&model, &state);

    screen.draw();
    screen.press(Key::Tab);
    screen.press(Key::Space);
    assert_eq!(*calls.borrow(), [("interval", 0), ("interval", 1)]);
}
