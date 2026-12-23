//! The lock screen: choosing the master password, typing it, and starting over without it.

use pgui::prelude::*;
use zeroize::{Zeroize as _, Zeroizing};

/// Longer passwords than this are cut off, so a pasted document cannot stall the key derivation.
const PASSWORD_MAX: usize = 256;

/// Where the middle of the form sits. Slightly above the middle looks centred.
const OPTICAL_CENTER: f32 = 0.46;

const LOGO: f32 = 72.0;

const FORM_WIDTH: f32 = 320.0;
const FIELD_HEIGHT: f32 = 38.0;
const FIELD_GAP: f32 = 10.0;

/// The cover arrives before the form does, and leaves after it.
const STAGGER: f32 = 0.55;
const ARRIVING_SCALE: f32 = 0.94;
const LEAVING_SCALE: f32 = 1.06;

const VIEW_GONE: f32 = 0.02;

/// What a password typed on the lock screen is for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Purpose {
    /// Opening the vault.
    Unlock,

    /// Protecting a vault, either a new one or the open one with a new password.
    NewPassword,
}

/// What the user asked for.
#[derive(Debug)]
pub(crate) enum LockRequest {
    Unlock(Zeroizing<String>),
    SetPassword(Zeroizing<String>),
    DeleteVault,
}

/// Why the last attempt did not work.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum LockProblem {
    WrongPassword,
    PasswordsDiffer,
    Failed,
}

impl LockProblem {
    const fn message(self) -> &'static str {
        match self {
            Self::WrongPassword => "That password isn't right",
            Self::PasswordsDiffer => "The passwords don't match",
            Self::Failed => "Something went wrong. Try again",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
enum View {
    Passwords,

    /// Deleting the vault after forgetting its password.
    Reset,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
enum Field {
    Password,
    Confirmation,
}

/// The screen in front of the library. It covers the window until [`LockScreen::leave`].
pub(crate) struct LockScreen {
    purpose: Purpose,
    is_active: bool,

    view: View,

    /// The view that comes next. The one on screen fades out first.
    next_view: View,

    password: Zeroizing<String>,
    confirmation: Zeroizing<String>,
    is_masked: bool,

    problem: Option<LockProblem>,
    shakes: bool,
    wanted_focus: Option<Field>,

    cover: f32,
    form: f32,

    /// Whether the next frame starts with the cover where it ends up.
    skips_animation: bool,

    /// How often it has come back. Each time starts with its own opening.
    returns: u32,
}

impl LockScreen {
    pub(crate) fn new(purpose: Purpose) -> Self {
        Self {
            purpose,
            is_active: true,
            view: View::Passwords,
            next_view: View::Passwords,
            password: empty_password(),
            confirmation: empty_password(),
            is_masked: true,
            problem: None,
            shakes: false,
            wanted_focus: Some(Field::Password),
            cover: 1.0,
            form: 1.0,
            skips_animation: false,
            returns: 0,
        }
    }

    /// Covers the window again.
    pub(crate) fn arrive(&mut self, purpose: Purpose) {
        *self = Self {
            cover: self.cover,
            form: self.form,
            returns: self.returns + 1,
            ..Self::new(purpose)
        };
    }

    /// Lets the library through.
    pub(crate) fn leave(&mut self) {
        self.is_active = false;
        self.clear_passwords();
    }

    /// Tells the user that the last request did not work.
    pub(crate) fn fail(&mut self, problem: LockProblem) {
        self.clear_passwords();
        self.shakes = problem != LockProblem::Failed;
        self.problem = Some(problem);
    }

    /// Whether the window belongs to the lock screen.
    pub(crate) fn is_active(&self) -> bool {
        self.is_active
    }

    /// How much of the window is covered, from 0 to 1.
    pub(crate) fn cover(&self) -> f32 {
        self.cover
    }

    /// Arrives or leaves at once, while nobody can see the window.
    pub(crate) fn skip_animation(&mut self) {
        let shown = if self.is_active { 1.0 } else { 0.0 };

        self.cover = shown;
        self.form = shown;
        self.skips_animation = true;
    }

    /// Moves the cover along. Call it before anything that depends on [`LockScreen::cover`].
    pub(crate) fn animate(&mut self, ui: &mut Ui<'_>) {
        let cover_id = ui.make_id("lock_cover");
        let form_id = ui.make_id("lock_form");
        let ctx = ui.ctx_mut();

        if std::mem::take(&mut self.skips_animation) {
            ctx.forget_animation(cover_id);
            ctx.forget_animation(form_id);
        }

        if self.is_active {
            self.cover = ctx.animate_bool(cover_id, true);
            self.form = ctx.animate_bool(form_id, self.cover > STAGGER);
        } else {
            self.form = ctx.animate_bool(form_id, false);
            self.cover = ctx.animate_bool(cover_id, self.form >= STAGGER);
        }
    }

    /// Shows the form in the space left, below the `logo`. `is_busy` says that a password is being
    /// checked.
    pub(crate) fn show(
        &mut self,
        ui: &mut Ui<'_>,
        logo: Option<Texture>,
        is_busy: bool,
    ) -> Option<LockRequest> {
        if self.form <= 0.0 {
            return None;
        }

        let view_shown = self.animate_view(ui);
        let intro = ui.intro(("lock", self.returns));
        let scale = if self.is_active {
            ARRIVING_SCALE
        } else {
            LEAVING_SCALE
        };

        ui.scope(|ui| {
            ui.multiply_opacity(self.form * view_shown);
            ui.set_inert(!self.is_active || is_busy || self.view != self.next_view);

            ui.zoomed(scale + (1.0 - scale) * self.form, |ui| {
                let layout = Layout::top_down()
                    .with_cross_align(Align::Center)
                    .with_spacing(0.0);

                ui.block_centered_at(OPTICAL_CENTER, ("lock", self.view), 0.0, layout, |ui| {
                    self.show_view(ui, intro.logo(logo, LOGO), intro.rest(), is_busy)
                })
            })
        })
        .inner
    }

    fn animate_view(&mut self, ui: &mut Ui<'_>) -> f32 {
        let id = ui.make_id("lock_view");
        let is_settled = self.view == self.next_view;
        let shown = ui.ctx_mut().animate_bool(id, is_settled);

        if !is_settled && shown <= VIEW_GONE {
            self.view = self.next_view;
            ui.ctx().request_repaint();
        }

        shown
    }

    fn show_view(
        &mut self,
        ui: &mut Ui<'_>,
        logo: IntroLogo,
        rest_shown: f32,
        is_busy: bool,
    ) -> Option<LockRequest> {
        const LOGO_GAP: f32 = 18.0;
        const SUBTITLE_GAP: f32 = 6.0;
        const FORM_GAP: f32 = 22.0;

        let (title, subtitle) = match (self.view, self.purpose) {
            (View::Reset, _) => ("Reset vault", None),
            (View::Passwords, Purpose::Unlock) => ("Pulsar is locked", None),
            (View::Passwords, Purpose::NewPassword) => (
                "Create a master password",
                Some("It can't be recovered, so pick something memorable."),
            ),
        };

        ui.add(logo);
        ui.multiply_opacity(rest_shown);
        ui.add_space(LOGO_GAP);

        ui.display(title);
        if let Some(subtitle) = subtitle {
            ui.add_space(SUBTITLE_GAP);
            ui.add(Label::new(subtitle).dim());
        }

        ui.add_space(FORM_GAP);

        match self.view {
            View::Passwords => self.show_passwords(ui, is_busy),
            View::Reset => self.show_reset(ui),
        }
    }

    fn show_passwords(&mut self, ui: &mut Ui<'_>, is_busy: bool) -> Option<LockRequest> {
        const NOTICE_GAP: f32 = 12.0;
        const FORGOT_GAP: f32 = 14.0;

        let shakes = std::mem::take(&mut self.shakes);
        let is_submitted = ui
            .centered_column(FORM_WIDTH, |ui| {
                ui.shaking("passwords", shakes, |ui| {
                    ui.set_spacing(FIELD_GAP);

                    let mut is_submitted = false;
                    for &field in self.fields() {
                        is_submitted |= self.show_field(ui, field, is_busy);
                    }

                    is_submitted
                })
            })
            .inner;

        ui.add_space(NOTICE_GAP);
        self.show_notice(ui);

        if self.purpose == Purpose::Unlock {
            let theme = *ui.theme();
            let forgot = Link::new("Forgot your password?")
                .style(TextStyle::Secondary)
                .colors(theme.text_faint, theme.text_dim);

            ui.add_space(FORGOT_GAP);
            if ui.add(forgot).clicked() {
                self.switch_to(View::Reset);
            }
        }

        if is_submitted { self.submit() } else { None }
    }

    fn fields(&self) -> &'static [Field] {
        match self.purpose {
            Purpose::Unlock => &[Field::Password],
            Purpose::NewPassword => &[Field::Password, Field::Confirmation],
        }
    }

    /// Shows a password field. The last one holds the submit button. Returns whether the user
    /// submitted the form from it.
    fn show_field(&mut self, ui: &mut Ui<'_>, field: Field, is_busy: bool) -> bool {
        const SUBMIT: f32 = 28.0;
        const SUBMIT_MARGIN: f32 = 5.0;
        const SUBMIT_ICON: f32 = 16.0;
        const SUBMIT_RADIUS: f32 = 3.0;
        const REVEAL: f32 = 20.0;
        const REVEAL_GAP: f32 = 8.0;
        const HALF_TURN: f32 = 0.5;

        let is_last = self.fields().last() == Some(&field);
        let is_failed = match self.problem {
            Some(LockProblem::WrongPassword) => true,
            Some(_) => field == Field::Confirmation,
            None => false,
        };

        let (text, hint) = match field {
            Field::Password => (&mut self.password, "Master password"),
            Field::Confirmation => (&mut self.confirmation, "Type it again"),
        };

        let edit = TextEdit::new(text)
            .id_salt(field)
            .hint(hint)
            .password(self.is_masked)
            .height(FIELD_HEIGHT)
            .max_length(PASSWORD_MAX)
            .failed(is_failed)
            .trailing_margin(if is_last { SUBMIT_MARGIN } else { REVEAL_GAP });

        let wants_focus = match self.wanted_focus {
            Some(wanted) => wanted == field,
            None => field == Field::Password && ui.ctx().focused().is_none(),
        };

        if self.is_active && !is_busy && wants_focus {
            let id = edit.id_in(ui);
            ui.ctx_mut().request_focus(id);
            self.wanted_focus = None;
        }

        let trailing = if is_last {
            SUBMIT + REVEAL_GAP + REVEAL
        } else {
            REVEAL
        };

        let accent = ui.style().accent;
        let is_masked = &mut self.is_masked;

        let output = edit.show_with(ui, trailing, |ui| {
            ui.set_spacing(REVEAL_GAP);

            // The arrow points back, so half a turn makes it point ahead.
            let icon = if is_busy {
                IconButton::new(Icon::Update).busy(true)
            } else {
                IconButton::new(Icon::ArrowBack).turned(HALF_TURN)
            };

            let submit = icon
                .fill(accent)
                .size(SUBMIT)
                .icon_size(SUBMIT_ICON)
                .radius(SUBMIT_RADIUS)
                .keeps_focus();

            let is_submitted = is_last && ui.add(submit).clicked();

            ui.add(RevealButton::new(is_masked, REVEAL));
            is_submitted
        });

        if output.response.changed() {
            self.problem = None;
        }

        output.submitted || output.inner
    }

    /// The line under the fields. It keeps its height while it is empty, so nothing jumps.
    fn show_notice(&self, ui: &mut Ui<'_>) {
        let is_typing = ui.ctx().focused().is_some();
        let notice = match self.problem {
            Some(problem) => Some(Notice::alert(problem.message())),
            None if is_typing && ui.input().is_caps_lock_on => {
                Some(Notice::caps_lock("Caps Lock is on"))
            }
            None => None,
        };

        let line = ui.ctx().line_height(TextStyle::Secondary);
        let size = Vec2::new(ui.available_width(), line);
        let layout = Layout::top_down().with_cross_align(Align::Center);

        ui.allocate_ui(size, layout, |ui| {
            if let Some(notice) = notice {
                ui.add(notice.style(TextStyle::Secondary));
            }
        });
    }

    fn submit(&mut self) -> Option<LockRequest> {
        if self.password.is_empty() {
            return None;
        }

        if self.purpose == Purpose::Unlock {
            return Some(LockRequest::Unlock(self.password.clone()));
        }

        if self.password != self.confirmation {
            self.confirmation.zeroize();
            self.problem = Some(LockProblem::PasswordsDiffer);
            self.shakes = true;
            self.wanted_focus = Some(Field::Confirmation);
            return None;
        }

        Some(LockRequest::SetPassword(self.password.clone()))
    }

    fn show_reset(&mut self, ui: &mut Ui<'_>) -> Option<LockRequest> {
        let mut request = None;

        ui.centered_column(FORM_WIDTH, |ui| {
            ui.columns(2, FIELD_GAP, |column, ui| {
                if column == 0 {
                    let cancel = Button::new("Cancel").fill_width().height(FIELD_HEIGHT);
                    if ui.add(cancel).clicked() {
                        self.switch_to(View::Passwords);
                    }
                } else {
                    let delete = ConfirmButton::new("Delete vault")
                        .fill_width()
                        .height(FIELD_HEIGHT);

                    if ui.add(delete).clicked() {
                        request = Some(LockRequest::DeleteVault);
                    }
                }
            });
        });

        if ui.input_mut().consume_key(Key::Escape) {
            self.switch_to(View::Passwords);
        }

        request
    }

    fn switch_to(&mut self, view: View) {
        self.next_view = view;
        self.problem = None;
        self.clear_passwords();
    }

    fn clear_passwords(&mut self) {
        self.password.zeroize();
        self.confirmation.zeroize();
    }
}

/// An empty password with room for the longest one. Growing would leave copies in memory.
fn empty_password() -> Zeroizing<String> {
    Zeroizing::new(String::with_capacity(PASSWORD_MAX))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn typed(purpose: Purpose, password: &str, confirmation: &str) -> LockScreen {
        let mut screen = LockScreen::new(purpose);
        screen.password.push_str(password);
        screen.confirmation.push_str(confirmation);
        screen
    }

    #[test]
    fn an_empty_password_is_not_submitted() {
        assert!(typed(Purpose::Unlock, "", "").submit().is_none());
        assert!(typed(Purpose::NewPassword, "", "").submit().is_none());
    }

    #[test]
    fn a_new_password_has_to_be_typed_twice() {
        let mut screen = typed(Purpose::NewPassword, "orbit", "orbti");

        assert!(screen.submit().is_none());
        assert_eq!(screen.problem, Some(LockProblem::PasswordsDiffer));
        assert_eq!(screen.wanted_focus, Some(Field::Confirmation));
        assert!(screen.confirmation.is_empty());

        screen.confirmation.push_str("orbit");
        assert!(matches!(
            screen.submit(),
            Some(LockRequest::SetPassword(password)) if *password == "orbit"
        ));
    }

    #[test]
    fn no_password_is_left_behind_after_unlocking() {
        let mut screen = typed(Purpose::Unlock, "orbit", "");
        screen.leave();

        assert!(screen.password.is_empty());
        assert!(!screen.is_active());
    }

    #[test]
    fn every_return_gets_its_own_opening() {
        let mut screen = LockScreen::new(Purpose::Unlock);
        let first = screen.returns;

        screen.leave();
        screen.arrive(Purpose::Unlock);

        assert_ne!(screen.returns, first);
    }
}
