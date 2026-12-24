//! A line of status that comes and goes.

use crate::style::visuals;
use crate::style::{Icon, TextStyle};
use crate::ui::{Layout, Response, Sense, Ui};
use crate::widgets::{IconImage, Label, Spinner, TextTone};
use crate::{Color, Vec2};

const HEIGHT: f32 = 30.0;
const PADDING: f32 = 10.0;
const ICON: f32 = 16.0;
const ICON_GAP: f32 = 8.0;
const RADIUS: f32 = 8.0;

/// The initial offset of the contents below their place.
const DROP: f32 = 4.0;

/// The opacity a leaving pill counts as gone at.
const HIDDEN: f32 = 0.001;

/// A small button that says what is going on, such as "Saving" or "Update available".
///
/// Show it in every frame and say whether it is wanted. It slides in and out by itself, and eases
/// into the width of a new text.
///
/// ```
/// use pgui::prelude::*;
///
/// fn sync_status(ui: &mut Ui<'_>, percent: Option<u32>) {
///     let text = format!("{}%", percent.unwrap_or(100));
///     let pill = StatusPill::new(text).icon(Icon::Sync).room_for("100%");
///
///     if pill.show(ui, percent.is_some()).is_some_and(|pill| pill.clicked()) {
///         // Show the details.
///     }
/// }
/// ```
#[derive(Debug, Clone)]
#[must_use = "show it with `.show(ui, ...)`"]
pub struct StatusPill {
    text: String,
    widest: Option<String>,
    icon: Icon,
    is_busy: bool,
    is_selected: bool,
    tone: TextTone,
    icon_tone: Option<TextTone>,
}

impl StatusPill {
    /// A pill that says `text`.
    pub fn new(text: impl Into<String>) -> Self {
        Self {
            text: text.into(),
            widest: None,
            icon: Icon::Update,
            is_busy: false,
            is_selected: false,
            tone: TextTone::Dim,
            icon_tone: None,
        }
    }

    /// Sets the icon before the text.
    pub fn icon(mut self, icon: Icon) -> Self {
        self.icon = icon;
        self
    }

    /// Keeps the icon turning.
    pub fn busy(mut self) -> Self {
        self.is_busy = true;
        self
    }

    /// Keeps room for `text`, so a number that counts up does not make the pill twitch.
    pub fn room_for(mut self, text: impl Into<String>) -> Self {
        self.widest = Some(text.into());
        self
    }

    /// Sets the colour of the text and the icon.
    pub fn tone(mut self, tone: TextTone) -> Self {
        self.tone = tone;
        self
    }

    /// Gives the icon a colour of its own.
    pub fn icon_tone(mut self, tone: TextTone) -> Self {
        self.icon_tone = Some(tone);
        self
    }

    /// Lights the text up, such as while a popup with the details is open.
    pub fn selected(mut self, is_selected: bool) -> Self {
        self.is_selected = is_selected;
        self
    }

    /// Shows the pill while it is wanted or on its way out. Returns nothing once it is gone.
    pub fn show(self, ui: &mut Ui<'_>, is_wanted: bool) -> Option<Response> {
        const LIGHT_STRENGTH: f32 = 0.75;

        let id = ui.next_auto_id();
        let shown = ui.ctx_mut().animate_in(id.with("shown"), is_wanted);
        let width_id = id.with("width");
        if shown <= HIDDEN && !is_wanted {
            ui.ctx_mut().forget_animation(width_id);
            return None;
        }

        let wanted_width = self.width(ui);
        let width = ui.ctx_mut().animate(width_id, wanted_width);
        let area = ui.allocate_space(Vec2::new(width, HEIGHT));

        // As wide as the text needs, even while the pill is still growing to that width.
        let drop = ui.ctx().snap(DROP * (1.0 - shown));
        let row = area
            .with_size(wanted_width, HEIGHT)
            .translate(Vec2::new(0.0, drop));

        let layout = Layout::left_to_right().with_spacing(ICON_GAP);
        let mut ui = ui.child(row.inset_xy(PADDING, 0.0), layout);
        ui.set_clip_rect(area);
        ui.multiply_opacity(shown);
        ui.set_inert(!is_wanted);

        let response = ui.interact(area, id, Sense::CLICK);
        let glow = ui
            .ctx_mut()
            .animate_bool(id.with("glow"), response.hovered());

        let is_lit = response.hovered() || self.is_selected;
        let light = ui.ctx_mut().animate_bool(id.with("light"), is_lit);
        visuals::row_highlight(&mut ui.painter(), area, RADIUS, glow, 0.0);

        let icon_color = self.icon_tone.unwrap_or(self.tone).color(&ui);
        self.show_icon(&mut ui, icon_color);

        let resting = self.tone.color(&ui);
        let color = resting.mix(ui.theme().text, LIGHT_STRENGTH * light);
        ui.add(
            Label::new(self.text)
                .style(TextStyle::Secondary)
                .color(color),
        );

        Some(response)
    }

    fn width(&self, ui: &Ui<'_>) -> f32 {
        let widest = self.widest.as_ref().unwrap_or(&self.text);
        let text = ui.ctx().text_width(TextStyle::Secondary, widest).ceil();

        PADDING * 2.0 + ICON + ICON_GAP + text
    }

    fn show_icon(&self, ui: &mut Ui<'_>, color: Color) {
        if self.is_busy {
            ui.add(Spinner::default().icon(self.icon).size(ICON).color(color));
        } else {
            ui.add(IconImage::new(self.icon, ICON).color(color));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::input::{CursorKind, InputEvent};
    use crate::{Context, RawInput};

    fn is_there(ctx: &mut Context, is_wanted: bool) -> bool {
        let mut is_there = false;
        let input = RawInput {
            time: ctx.input().time + std::time::Duration::from_millis(100),
            ..RawInput::default()
        };

        ctx.run(input, |ui| {
            is_there = StatusPill::new("Saving").show(ui, is_wanted).is_some();
        });

        is_there
    }

    #[test]
    fn a_pill_is_hovered_on_its_text_and_icon_too() {
        let mut ctx = Context::new();
        let mut frame = |position: Option<Vec2>| {
            let time = ctx.input().time + std::time::Duration::from_millis(100);
            let events = position.map(|position| InputEvent::PointerMove { position });
            let input = RawInput {
                time,
                events: events.into_iter().collect(),
                ..RawInput::default()
            };

            let mut pill = None;
            let output = ctx.run(input, |ui| {
                pill = StatusPill::new("Update available").show(ui, true);
            });

            (pill.expect("the pill is wanted"), output.cursor)
        };

        for _ in 0..10 {
            frame(None);
        }

        let area = frame(None).0.rect;
        let middle = area.center().y;
        let on_icon = Vec2::new(area.x + PADDING + ICON * 0.5, middle);
        let on_text = Vec2::new(area.x + PADDING + ICON + ICON_GAP + 4.0, middle);
        let on_edge = Vec2::new(area.x + 1.0, middle);

        for position in [on_icon, on_text, on_edge] {
            let (pill, cursor) = frame(Some(position));
            assert!(pill.hovered(), "not hovered at {position:?}");
            assert_eq!(cursor, CursorKind::Hand);
        }
    }

    #[test]
    fn a_pill_fades_out_before_it_is_gone() {
        let mut ctx = Context::new();
        assert!(!is_there(&mut ctx, false));

        for _ in 0..10 {
            assert!(is_there(&mut ctx, true));
        }

        assert!(is_there(&mut ctx, false));

        let frames_left = (0..100).take_while(|_| is_there(&mut ctx, false)).count();
        assert!(frames_left < 100);
    }
}
