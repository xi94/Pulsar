//! The widgets that most windows are made of, each in its plainest form.
//!
//! Run it with `cargo run -p pgui --example widgets`.

use pgui::prelude::*;

const COUNTRIES: [&str; 12] = [
    "Austria", "Belgium", "Canada", "Denmark", "Estonia", "Finland", "Germany", "Iceland", "Japan",
    "Norway", "Sweden", "Uruguay",
];

pgui::choices! {
    enum Size {
        Small = "small", "Small";
        #[default]
        Medium = "medium", "Medium";
        Large = "large", "Large";
    }
}

struct Widgets {
    name: String,
    notes: String,
    is_subscribed: bool,
    is_dark: bool,
    size: Size,
    country: String,
    volume: f32,
    speed: f32,
    angle: i32,
    weight: f32,
    copies: u8,
    color: Color,
    clicks: u32,
    is_asking: bool,
}

impl Default for Widgets {
    fn default() -> Self {
        Self {
            name: String::new(),
            notes: String::new(),
            is_subscribed: true,
            is_dark: true,
            size: Size::default(),
            country: "Sweden".to_owned(),
            volume: 0.5,
            speed: 1.5,
            angle: 20,
            weight: 12.0,
            copies: 1,
            color: Color::rgb(0x77, 0x8C, 0xDD),
            clicks: 0,
            is_asking: false,
        }
    }
}

impl App for Widgets {
    fn ui(&mut self, ui: &mut Ui<'_>, _app: &mut AppContext<'_>) {
        CentralPanel::default().show(ui, |ui| {
            self.show_text(ui);
            ui.separator();

            self.show_choices(ui);
            ui.separator();

            self.show_numbers(ui);
            ui.separator();

            self.show_buttons(ui);
        });

        self.show_question(ui);
    }
}

impl Widgets {
    fn show_text(&mut self, ui: &mut Ui<'_>) {
        ui.heading("Text");
        ui.label("Labels run over several lines when they have to, so nothing is cut off.");
        ui.weak("Less important text is dimmer.");

        ui.horizontal(|ui| {
            ui.label("Name");
            ui.text_edit(&mut self.name);
        });

        ui.add(TextEdit::new(&mut self.notes).hint("Notes"));
    }

    fn show_choices(&mut self, ui: &mut Ui<'_>) {
        ui.heading("Choices");
        ui.checkbox(&mut self.is_subscribed, "Subscribe");

        ui.horizontal(|ui| {
            ui.toggle(&mut self.is_dark);
            ui.label("Dark");
        });

        ui.segmented(&mut self.size, Size::ALL);
        ui.dropdown(&mut self.size, Size::ALL);

        let list = ListBox::new(&mut self.country, COUNTRIES)
            .searchable("Search countries")
            .visible_rows(4);

        ui.add(list);
        ui.color_picker(&mut self.color);
    }

    fn show_numbers(&mut self, ui: &mut Ui<'_>) {
        ui.heading("Numbers");
        ui.slider(&mut self.volume, 0.0..=1.0);
        ui.add(Slider::new(&mut self.speed, 0.5..=3.0).kind(SliderKind::Multiply));
        ui.add(Slider::new(&mut self.angle, 0..=360).kind(SliderKind::Degrees));

        let weight = Slider::new(&mut self.weight, 0.0..=50.0)
            .kind(SliderKind::Custom(" kg"))
            .label("Weight");

        ui.add(weight);
        ui.stepper(&mut self.copies, 1..=20);
        ui.progress_bar(self.volume);
    }

    fn show_buttons(&mut self, ui: &mut Ui<'_>) {
        ui.heading("Buttons");

        ui.horizontal(|ui| {
            if ui.primary_button("Click me").clicked() {
                self.clicks += 1;
            }

            if ui.button("Start over").clicked() {
                self.is_asking = true;
            }

            ui.spinner();
        });

        ui.label(format!("Clicked {} times", self.clicks));
    }

    fn show_question(&mut self, ui: &mut Ui<'_>) {
        let dialog = Modal::new().show(ui, self.is_asking, |ui| {
            ui.heading("Start over?");
            ui.label("This puts everything back to how it was.");

            if ui.primary_button("Start over").clicked() {
                *self = Self::default();
            }
        });

        if dialog.is_some_and(|dialog| dialog.close_requested) {
            self.is_asking = false;
        }
    }
}

fn main() -> pgui::Result<()> {
    let options = AppOptions::new("Widgets").with_size(480.0, 560.0);
    pgui::run(options, |_app| Widgets::default())
}
