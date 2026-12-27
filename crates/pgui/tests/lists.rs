//! Checks of the list box and the dropdown, written against the public API.

use pgui::prelude::*;
use pgui::{InputEvent, Key, Modifiers, RawInput};

const CITIES: [&str; 12] = [
    "Amsterdam",
    "Berlin",
    "Copenhagen",
    "Dublin",
    "Edinburgh",
    "Florence",
    "Geneva",
    "Helsinki",
    "Istanbul",
    "Jena",
    "Kyoto",
    "Lisbon",
];

/// A window with one list, bound to a city.
struct Screen {
    ctx: Context,
    city: String,
    show: fn(&mut Ui<'_>, &mut String) -> Response,
}

impl Screen {
    fn new(show: fn(&mut Ui<'_>, &mut String) -> Response) -> Self {
        Self {
            ctx: Context::new(),
            city: "Berlin".to_owned(),
            show,
        }
    }

    fn frame(&mut self, events: Vec<InputEvent>) -> Rect {
        let input = RawInput {
            screen_size: Vec2::new(600.0, 700.0),
            events,
            ..RawInput::default()
        };

        let mut area = Rect::ZERO;
        self.ctx
            .run(input, |ui| area = (self.show)(ui, &mut self.city).rect);

        area
    }

    fn click(&mut self, position: Vec2) {
        let modifiers = Modifiers::default();

        self.frame(vec![InputEvent::PointerMove { position }]);
        self.frame(vec![InputEvent::PointerDown {
            position,
            modifiers,
        }]);
        self.frame(vec![InputEvent::PointerUp { position }]);
        self.frame(Vec::new());
    }

    fn press(&mut self, key: Key) {
        let modifiers = Modifiers::default();
        self.frame(vec![InputEvent::KeyDown { key, modifiers }]);
    }

    /// Types with a frame in between each letter, in which nothing happens.
    fn type_text(&mut self, text: &str) {
        for letter in text.chars() {
            self.frame(vec![InputEvent::Character(letter)]);
            self.frame(Vec::new());
        }
    }
}

#[test]
fn a_dropdown_opens_and_picks_with_the_keys() {
    let mut screen = Screen::new(|ui, city| ui.dropdown(city, CITIES));
    let button = screen.frame(Vec::new());

    screen.click(button.center());
    assert!(screen.ctx.any_popup_open());

    screen.press(Key::Down);
    screen.press(Key::Enter);
    assert_eq!(screen.city, "Copenhagen");
}

#[test]
fn a_search_narrows_a_dropdown_down() {
    let mut screen =
        Screen::new(|ui, city| ui.add(Dropdown::new(city, CITIES).searchable("Search cities")));

    let button = screen.frame(Vec::new());
    screen.click(button.center());
    screen.type_text("HEL");
    screen.press(Key::Enter);

    assert_eq!(screen.city, "Helsinki");
}

#[test]
fn a_search_without_results_picks_nothing() {
    let mut screen =
        Screen::new(|ui, city| ui.add(Dropdown::new(city, CITIES).searchable("Search cities")));

    let button = screen.frame(Vec::new());
    screen.click(button.center());
    screen.type_text("xyz");
    screen.press(Key::Enter);

    assert_eq!(screen.city, "Berlin");
}

#[test]
fn a_list_box_picks_with_a_click_and_then_with_the_keys() {
    let mut screen = Screen::new(|ui, city| ui.list_box(city, CITIES));
    let area = screen.frame(Vec::new());

    screen.click(Vec2::new(area.center().x, area.y + 20.0));
    assert_eq!(screen.city, "Amsterdam");

    screen.press(Key::Down);
    screen.press(Key::Down);
    assert_eq!(screen.city, "Copenhagen");
}

#[test]
fn a_list_box_leaves_the_keys_alone_until_it_is_clicked() {
    let mut screen = Screen::new(|ui, city| ui.list_box(city, CITIES));

    screen.frame(Vec::new());
    screen.press(Key::Down);

    assert_eq!(screen.city, "Berlin");
}

#[test]
fn a_search_in_a_list_box_passes_the_arrow_keys_on() {
    let mut screen =
        Screen::new(|ui, city| ui.add(ListBox::new(city, CITIES).searchable("Search cities")));

    let area = screen.frame(Vec::new());
    screen.click(Vec2::new(area.center().x, area.y + 20.0));
    screen.type_text("en");
    screen.press(Key::Down);
    assert_eq!(screen.city, "Copenhagen");

    screen.press(Key::Down);
    assert_eq!(screen.city, "Florence");
}

#[test]
fn a_long_list_box_scrolls_instead_of_growing() {
    let mut four_rows = Screen::new(|ui, city| ui.add(ListBox::new(city, CITIES).visible_rows(4)));

    let mut eight_rows = Screen::new(|ui, city| ui.list_box(city, CITIES));

    assert!(four_rows.frame(Vec::new()).h < eight_rows.frame(Vec::new()).h);
    assert!(eight_rows.frame(Vec::new()).h < 300.0);
}

#[test]
fn a_list_is_wide_enough_for_what_its_search_says() {
    const HINT: &str = "Search all of the countries";

    let mut ctx = Context::new();
    let mut chosen = 1;
    let mut width = 0.0;

    ctx.run(RawInput::default(), |ui| {
        let list = ListBox::new(&mut chosen, [(1, "One"), (2, "Two")]).searchable(HINT);
        width = ui.add(list).rect.w;
    });

    assert!(width > ctx.text_width(TextStyle::Secondary, HINT));
}

#[test]
fn a_list_box_starts_at_what_is_chosen() {
    let mut screen = Screen::new(|ui, city| ui.add(ListBox::new(city, CITIES).visible_rows(4)));
    "Lisbon".clone_into(&mut screen.city);

    let list = screen.frame(Vec::new());
    screen.frame(Vec::new());

    let last_row = Vec2::new(list.center().x, list.bottom() - 15.0);
    screen.click(last_row);
    assert_eq!(screen.city, "Lisbon");
}

#[test]
fn plain_texts_and_choices_are_options_by_themselves() {
    let mut ctx = Context::new();
    let mut city = "Kyoto".to_owned();
    let mut shape = CaretShape::default();
    let saved = vec!["Kyoto".to_owned(), "Lisbon".to_owned()];

    ctx.run(RawInput::default(), |ui| {
        ui.dropdown(&mut city, ["Kyoto", "Lisbon"]);
        ui.list_box(&mut city, CITIES);
        ui.list_box(&mut city, &saved);
        ui.segmented(&mut shape, CaretShape::ALL);
    });

    assert_eq!(city, "Kyoto");
}
