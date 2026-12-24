//! Pages that slide in and out, for assistants that lead through a few steps.

use std::hash::Hash;

use crate::Vec2;
use crate::animation::{MAX_ENTRANCE_STEP, STANDARD_SECONDS, ease_out_cubic};
use crate::ui::{Id, Ui};

const SLIDE_DISTANCE: f32 = 28.0;

/// One of several pages, over the whole space left. When another page is shown than before, the old
/// one slides out and the new one in.
///
/// The `depth` says how far into the assistant a page is. Going deeper slides to the left, and
/// going back to the right. Use [`Ui::rising_in`] on a page to have its parts appear one after the
/// other.
///
/// ```
/// use pgui::prelude::*;
///
/// #[derive(Clone, Copy, PartialEq, Eq, Hash)]
/// enum Page {
///     Welcome,
///     Name,
/// }
///
/// fn assistant(ui: &mut Ui<'_>, page: &mut Page, name: &mut String) {
///     let depth = match *page {
///         Page::Welcome => 0,
///         Page::Name => 1,
///     };
///
///     Pages::new("assistant", *page, depth).show(ui, |ui, shown| match shown {
///         Page::Welcome => {
///             ui.heading("Welcome");
///             if ui.button("Start").clicked() {
///                 *page = Page::Name;
///             }
///         }
///         Page::Name => {
///             ui.text_edit(name);
///             if ui.button("Back").clicked() {
///                 *page = Page::Welcome;
///             }
///         }
///     });
/// }
/// ```
#[derive(Debug, Clone, Copy)]
#[must_use = "show it with `.show(ui, ...)`"]
pub struct Pages<T> {
    id_salt: Id,
    page: T,
    depth: u32,
}

/// The state of the page on screen.
#[derive(Debug, Clone, Copy)]
struct Visit<T> {
    page: T,
    depth: u32,

    /// Counts the changes of page, so that a page that is shown again starts afresh.
    number: u32,

    /// The page that slides out.
    previous: Option<T>,
    goes_deeper: bool,

    /// The progress of the slide, from 0 to 1.
    progress: f32,
}

impl<T: Copy + PartialEq + Hash + 'static> Pages<T> {
    /// Shows `page`, which lies `depth` steps away from the first page.
    pub fn new(id_salt: impl Hash, page: T, depth: u32) -> Self {
        Self {
            id_salt: Id::new(id_salt),
            page,
            depth,
        }
    }

    /// Shows the page with `add`, which is called for the one that slides out as well. Neither
    /// reacts to the user while they move. Returns what `add` returned for the current page.
    pub fn show<R>(self, ui: &mut Ui<'_>, mut add: impl FnMut(&mut Ui<'_>, T) -> R) -> R {
        let visit = self.advance(ui);
        let eased = ease_out_cubic(visit.progress);
        let direction = if visit.goes_deeper { 1.0 } else { -1.0 };

        if let Some(previous) = visit.previous {
            let shift = -direction * SLIDE_DISTANCE * eased;
            let salt = (self.id_salt, visit.number.wrapping_sub(1));

            show_page(ui, salt, shift, 1.0 - eased, true, |ui| add(ui, previous));
        }

        let shift = direction * SLIDE_DISTANCE * (1.0 - eased);
        let salt = (self.id_salt, visit.number);
        show_page(ui, salt, shift, eased, visit.progress < 1.0, |ui| {
            add(ui, self.page)
        })
    }

    fn advance(&self, ui: &mut Ui<'_>) -> Visit<T> {
        let id = ui.make_id(self.id_salt);
        let mut visit = ui.ctx().memory().get(id).unwrap_or(Visit {
            page: self.page,
            depth: self.depth,
            number: 0,
            previous: None,
            goes_deeper: true,
            progress: 1.0,
        });

        if visit.page != self.page {
            visit = Visit {
                page: self.page,
                depth: self.depth,
                number: visit.number.wrapping_add(1),
                previous: Some(visit.page),
                goes_deeper: self.depth >= visit.depth,
                progress: 0.0,
            };

            ui.ctx_mut().clear_focus();
        }

        let step = ui.input().delta_seconds.min(MAX_ENTRANCE_STEP);
        visit.progress =
            ui.ctx()
                .animator()
                .step_toward(visit.progress, 1.0, STANDARD_SECONDS, step);

        if visit.progress >= 1.0 {
            visit.previous = None;
        }

        ui.ctx_mut().memory_mut().insert(id, visit);
        visit
    }
}

fn show_page<R>(
    ui: &mut Ui<'_>,
    salt: impl Hash,
    shift: f32,
    opacity: f32,
    is_inert: bool,
    add: impl FnOnce(&mut Ui<'_>) -> R,
) -> R {
    // Texts sit on whole pixels, so everything around them has to move that way too.
    let shift = ui.ctx().snap(shift);
    let region = ui.available_rect().translate(Vec2::new(shift, 0.0));
    let layout = ui.layout();

    let mut page = ui.child(region, layout);
    page.multiply_opacity(opacity);
    page.set_inert(is_inert);

    page.push_id(salt, add).inner
}

#[cfg(test)]
mod tests {
    use std::time::{Duration, Instant};

    use super::*;
    use crate::{Context, RawInput, Rect};

    const FRAME: Duration = Duration::from_millis(16);

    /// Shows `page` in one frame and returns which pages were shown, and where.
    fn show(ctx: &mut Context, time: Instant, page: u32) -> Vec<(u32, Rect)> {
        let input = RawInput {
            time,
            ..RawInput::default()
        };

        let mut shown = Vec::new();
        ctx.run(input, |ui| {
            Pages::new("pages", page, page).show(ui, |ui, page| {
                shown.push((page, ui.max_rect()));
            });
        });

        shown
    }

    #[test]
    fn a_new_page_slides_in_while_the_old_one_leaves() {
        let mut ctx = Context::new();
        let start = Instant::now();

        let at_rest = show(&mut ctx, start, 0);
        let [(0, place)] = at_rest[..] else {
            panic!("only the first page is there, not {at_rest:?}");
        };

        let moving = show(&mut ctx, start + FRAME, 1);
        let [(0, old), (1, new)] = moving[..] else {
            panic!("both pages are there, not {moving:?}");
        };

        assert!(old.x < place.x && new.x > place.x);

        for frame in 2..60 {
            show(&mut ctx, start + FRAME * frame, 1);
        }

        assert_eq!(show(&mut ctx, start + FRAME * 60, 1), [(1, place)]);
    }

    #[test]
    fn going_back_slides_the_other_way() {
        let mut ctx = Context::new();
        let start = Instant::now();

        let place = show(&mut ctx, start, 1)[0].1;
        let moving = show(&mut ctx, start + FRAME, 0);

        assert!(moving[0].1.x > place.x);
        assert!(moving[1].1.x < place.x);
    }
}
