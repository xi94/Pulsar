//! The rows of a menu.

use std::time::Duration;

use crate::graphics::{Texture, UvRect};
use crate::style::theme::hovered;
use crate::style::{Icon, TextStyle};
use crate::ui::countdown::Countdown;
use crate::ui::visuals::{POPUP_ROUNDNESS, POPUP_ROW_LIFT};
use crate::ui::{Align2, Id, Response, Sense, Ui, Widget};
use crate::widgets::{CONFIRM_LABEL, keycaps_size, paint_keycaps};
use crate::{Color, Vec2};

const MIN_HEIGHT: f32 = 28.0;
const PADDING_Y: f32 = 4.0;
const RADIUS: f32 = 6.0;
const INSET: f32 = 10.0;
const ICON: f32 = 16.0;
const ICON_GAP: f32 = 10.0;
const SHORTCUT_GAP: f32 = 24.0;

/// A row in a menu. Choosing it closes the menu.
///
/// ```
/// use pgui::prelude::*;
///
/// fn row_menu(ui: &mut Ui<'_>) {
///     let copy = MenuItem::new("Copy").icon(Icon::Copy).shortcut("Ctrl+C");
///
///     if ui.add(copy).clicked() {
///         // Copy the row.
///     }
///
///     ui.menu_separator();
///
///     if ui.add(MenuItem::new("Delete").destructive()).clicked() {
///         // The user has confirmed, so delete the row.
///     }
/// }
/// ```
#[derive(Debug, Clone)]
#[must_use = "add it with `ui.add(...)`"]
pub struct MenuItem {
    id_salt: Id,
    label: String,
    icon: Option<Icon>,
    logo: Option<Texture>,
    has_logo: bool,
    shortcut: Option<String>,
    detail: String,
    enabled: bool,
    destructive: bool,
}

impl MenuItem {
    /// An item that can be chosen.
    #[track_caller]
    pub fn new(label: impl Into<String>) -> Self {
        Self {
            id_salt: Id::of_caller(),
            label: label.into(),
            icon: None,
            logo: None,
            has_logo: false,
            shortcut: None,
            detail: String::new(),
            enabled: true,
            destructive: false,
        }
    }

    /// Shows an icon before the label.
    pub fn icon(mut self, icon: Icon) -> Self {
        self.icon = Some(icon);
        self
    }

    /// Shows a white picture of the application's own in place of a built-in icon, in the same
    /// colour as the icons. The row keeps room for it while it is still loading.
    pub fn logo(mut self, logo: Option<Texture>) -> Self {
        self.has_logo = true;
        self.logo = logo;
        self
    }

    /// Shows a keyboard shortcut such as "Ctrl+C" as little keys at the right.
    pub fn shortcut(mut self, shortcut: impl Into<String>) -> Self {
        self.shortcut = Some(shortcut.into());
        self
    }

    /// Shows a few quiet words at the right, such as the state of what the row is about.
    pub fn detail(mut self, detail: impl Into<String>) -> Self {
        self.detail = detail.into();
        self
    }

    /// Greys the row out and ignores clicks while `enabled` is false.
    pub fn enabled(mut self, enabled: bool) -> Self {
        self.enabled = enabled;
        self
    }

    /// Colours the row red and asks for a second click. The response reports the click only once
    /// the user has confirmed.
    pub fn destructive(mut self) -> Self {
        self.destructive = true;
        self
    }

    fn natural_width(&self, ui: &Ui<'_>) -> f32 {
        let has_icon = self.icon.is_some() || self.has_logo;
        let icon = if has_icon { ICON + ICON_GAP } else { 0.0 };
        let label = ui.ctx().text_width(TextStyle::Body, &self.label);
        let shortcut = self.shortcut.as_deref().map_or(0.0, |shortcut| {
            SHORTCUT_GAP + keycaps_size(ui.ctx(), TextStyle::Secondary, shortcut).x
        });

        let detail = if self.detail.is_empty() {
            0.0
        } else {
            SHORTCUT_GAP + ui.ctx().text_width(TextStyle::Secondary, &self.detail)
        };

        (INSET * 2.0 + icon + label + shortcut + detail).ceil()
    }

    /// Draws the row. `left` is how much of the time to confirm is left, while the row waits
    /// for that.
    fn paint(&self, ui: &mut Ui<'_>, response: &Response, left: Option<f32>) {
        const DANGER_SHARE: f32 = 0.13;
        const DISABLED_SHARE: f32 = 0.5;
        const BAR_HEIGHT: f32 = 1.5;

        let hover = ui.ctx_mut().animate_bool(response.id, response.hovered);
        let lit = if left.is_some() { 1.0 } else { hover };

        let theme = *ui.theme();
        let danger = if left.is_some() {
            theme.confirm_red()
        } else {
            theme.error
        };

        let (label_ink, icon_ink) = if !self.enabled {
            (theme.text_faint, theme.text_faint)
        } else if self.destructive {
            (danger, danger)
        } else {
            (theme.text, theme.text_dim)
        };

        let highlight = if self.destructive {
            danger.faded_by(DANGER_SHARE * lit)
        } else {
            theme.tint(POPUP_ROW_LIFT * lit)
        };

        let row = response.rect;
        let mut content = row.inset_xy(INSET, 0.0);
        let mut painter = ui.painter();
        painter.with_roundness(POPUP_ROUNDNESS, |painter| {
            painter.rect(row, RADIUS, highlight);
        });

        if self.icon.is_some() || self.has_logo {
            let area = content.split_left(ICON).centered(ICON, ICON);
            content.split_left(ICON_GAP);

            if let Some(logo) = self.logo {
                painter.image(area, logo.id, icon_ink, 0.0, UvRect::FULL);
            } else if let Some(icon) = self.icon {
                painter.icon(area, icon, icon_ink);
            }
        }

        let label = if left.is_some() {
            CONFIRM_LABEL
        } else {
            &self.label
        };

        painter.text_in(
            content,
            Align2::LEFT_CENTER,
            TextStyle::Body,
            label,
            label_ink,
        );

        if let Some(left) = left {
            let text = Vec2::new(
                painter.text_width(TextStyle::Body, label),
                painter.line_height(TextStyle::Body),
            );

            let text = Align2::LEFT_CENTER.place(content, text);
            let bar = text
                .translate(Vec2::new(0.0, text.h))
                .with_size(text.w * left, BAR_HEIGHT);

            painter.rect(bar, BAR_HEIGHT * 0.5, danger);
        }

        if let Some(shortcut) = &self.shortcut {
            let backdrop = theme.popup.mix(hovered(theme.popup), lit);
            let opacity = if self.enabled { 1.0 } else { DISABLED_SHARE };

            painter.faded(opacity, |painter| {
                paint_keycaps(painter, content, TextStyle::Secondary, shortcut, backdrop);
            });

            let keys = keycaps_size(painter.ctx(), TextStyle::Secondary, shortcut);
            content.split_right(keys.x + SHORTCUT_GAP);
        }

        painter.text_in(
            content,
            Align2::RIGHT_CENTER,
            TextStyle::Secondary,
            &self.detail,
            theme.text_faint,
        );
    }
}

impl Widget for MenuItem {
    fn ui(self, ui: &mut Ui<'_>) -> Response {
        const TIME_TO_CONFIRM: Duration = Duration::from_secs(3);

        let line = ui.ctx().line_height(TextStyle::Body);
        let natural = self.natural_width(ui);
        let size = Vec2::new(
            ui.available_width().max(natural),
            (line + PADDING_Y * 2.0).max(MIN_HEIGHT),
        );

        ui.reserve_width(natural);

        let sense = if self.enabled {
            Sense::CLICK.keeping_focus()
        } else {
            Sense::HOVER
        };

        let id = ui.widget_id("menu_item", self.id_salt);
        let countdown = id.with(("confirm", &self.label));
        let mut response = ui.allocate_with_id(id, size, sense);
        response.hovered &= self.enabled;

        let left = Countdown::remaining(ui, countdown, TIME_TO_CONFIRM);
        self.paint(ui, &response, left);

        if response.clicked() {
            if self.destructive && left.is_none() {
                Countdown::start(ui, countdown);
                response.clicked = false;
            } else {
                ui.ctx_mut().close_popup();
            }
        }

        response
    }
}

impl Ui<'_> {
    /// An item of a menu.
    ///
    /// ```
    /// # use pgui::prelude::*;
    /// # fn show(ui: &mut Ui<'_>) {
    /// let button = ui.button("File");
    ///
    /// ui.context_menu(&button, |ui| {
    ///     if ui.menu_item("Open").clicked() {
    ///         println!("Open a file");
    ///     }
    /// });
    /// # }
    /// ```
    #[track_caller]
    pub fn menu_item(&mut self, label: impl Into<String>) -> Response {
        self.add(MenuItem::new(label))
    }

    /// An item of a menu with an icon before its label.
    #[track_caller]
    pub fn menu_item_with_icon(&mut self, icon: Icon, label: impl Into<String>) -> Response {
        self.add(MenuItem::new(label).icon(icon))
    }

    /// The head of an application's own menu: its picture, with its name and a remark beside it.
    /// The picture's place stays empty while it is still loading.
    ///
    /// ```
    /// use pgui::prelude::*;
    ///
    /// fn app_menu(ui: &mut Ui<'_>, logo: Option<Texture>) {
    ///     ui.menu_header(logo, "Notes", "Version 2.1");
    ///     ui.menu_separator();
    ///     ui.menu_item("Check for updates");
    /// }
    /// ```
    pub fn menu_header(&mut self, picture: Option<Texture>, title: &str, remark: &str) {
        const PADDING_Y: f32 = 8.0;
        const PICTURE: f32 = 32.0;
        const GAP: f32 = 12.0;

        let title_height = self.ctx().line_height(TextStyle::BodyStrong);
        let remark_height = self.ctx().line_height(TextStyle::Secondary);
        let text_height = title_height + remark_height;

        let title_width = self.ctx().text_width(TextStyle::BodyStrong, title);
        let remark_width = self.ctx().text_width(TextStyle::Secondary, remark);
        self.reserve_width(INSET * 2.0 + PICTURE + GAP + title_width.max(remark_width));

        let height = text_height.max(PICTURE) + PADDING_Y * 2.0;
        let area = self.allocate_space(Vec2::new(self.available_width(), height));
        let mut content = area.inset_xy(INSET, PADDING_Y);

        let place = content.split_left(PICTURE).centered(PICTURE, PICTURE);
        content.split_left(GAP);

        let mut lines = content.centered(content.w, text_height);
        let title_line = lines.split_top(title_height);

        let mut painter = self.painter();
        let theme = *painter.theme();

        if let Some(picture) = picture {
            painter.image(place, picture.id, Color::WHITE, 0.0, UvRect::FULL);
        }

        let align = Align2::LEFT_CENTER;
        painter.text_in(title_line, align, TextStyle::BodyStrong, title, theme.text);
        painter.text_in(lines, align, TextStyle::Secondary, remark, theme.text_dim);
    }

    /// A hairline between groups of menu rows.
    pub fn menu_separator(&mut self) {
        const SPACE: f32 = 9.0;

        let area = self.allocate_space(Vec2::new(self.available_width(), SPACE));
        let line = area.inset_xy(INSET, 0.0);
        let color = self.theme().separator;

        self.painter()
            .hline(line.x, line.right(), line.center().y, color);
    }
}

#[cfg(test)]
mod tests {
    use std::rc::Rc;

    use super::SHORTCUT_GAP;
    use crate::prelude::*;
    use crate::text::test_fonts;
    use crate::{Id, RawInput};

    #[test]
    fn a_menu_grows_for_its_widest_row() {
        const WIDTH: f32 = 600.0;

        let mut ctx = Context::new();
        let mut row = Rect::ZERO;
        ctx.open_popup_at(Id::new("menu"), Vec2::ZERO);

        for _ in 0..3 {
            ctx.run(RawInput::default(), |ui| {
                Popup::at(Id::new("menu"), Vec2::ZERO).show(ui, |ui| {
                    ui.reserve_width(WIDTH);
                    row = ui.add(MenuItem::new("Copy")).rect;
                });
            });
        }

        assert_eq!(row.w, WIDTH);
    }

    #[test]
    fn a_menu_grows_for_the_detail_of_a_row() {
        let width_of = |item: MenuItem| {
            let mut ctx = Context::new();
            let mut width = 0.0;
            ctx.set_fonts(Rc::new(test_fonts()));

            ctx.run(RawInput::default(), |ui| {
                width = item.natural_width(ui);
            });

            width
        };

        let plain = width_of(MenuItem::new("Check for updates"));
        let detailed = width_of(MenuItem::new("Check for updates").detail("Up to date"));

        assert!(detailed > plain + SHORTCUT_GAP);
    }
}
