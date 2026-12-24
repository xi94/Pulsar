//! The lock screen: choosing the master password, typing it, starting over without it, and what to
//! do when the vault cannot be opened at all.

use pgui::prelude::*;
use zeroize::{Zeroize as _, Zeroizing};

/// Longer passwords than this are cut off, so a pasted document cannot stall the key derivation.
pub(super) const PASSWORD_MAX: usize = 256;

/// The vertical centre of the form. Slightly above the middle looks centred.
const OPTICAL_CENTER: f32 = 0.46;

/// The space beside the longest lines.
const MARGIN: f32 = 24.0;
const LOGO: f32 = 72.0;

const FORM_WIDTH: f32 = 320.0;
const FIELD_HEIGHT: f32 = 38.0;
const FIELD_GAP: f32 = 10.0;

/// The cover arrives before the form does, and leaves after it.
const STAGGER: f32 = 0.55;
const ARRIVING_SCALE: f32 = 0.94;
const LEAVING_SCALE: f32 = 1.06;

const VIEW_GONE: f32 = 0.02;

/// The purpose of a password typed on the lock screen.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Purpose {
    /// Opening the vault.
    Unlock,

    /// Protecting a vault, either a new one or the open one with a new password.
    NewPassword,

    /// None yet. The settings did not load, and the vault cannot be opened without them.
    Rescue(SettingsProblem),
}

/// The reason the settings did not load.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum SettingsProblem {
    Missing,
    Unreadable,
}

/// The user's request.
#[derive(Debug)]
pub(crate) enum LockRequest {
    Unlock(Zeroizing<String>),
    SetPassword(Zeroizing<String>),
    DeleteVault,

    /// Reading the settings once more, after the user put them back.
    TryAgain,

    /// Beginning with an empty vault and keeping the old one in a folder of its own.
    StartFresh,

    OpenDataFolder,
}

/// The reason the last attempt failed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum LockProblem {
    WrongPassword,
    PasswordsDiffer,
    StillMissing,
    StillUnreadable,
    Failed,
}

impl LockProblem {
    const fn message(self) -> &'static str {
        match self {
            Self::WrongPassword => "That password isn't right",
            Self::PasswordsDiffer => "The passwords don't match",
            Self::StillMissing => "The file is still missing",
            Self::StillUnreadable => "The file still can't be read",
            Self::Failed => "Something went wrong. Try again",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
enum View {
    /// The main purpose of the screen.
    Main,

    /// Deleting the vault after forgetting its password.
    Reset,

    /// Leaving a vault behind that cannot be opened.
    StartFresh,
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

    /// The number of times it has come back. Each time starts with its own opening.
    returns: u32,
}

impl LockScreen {
    pub(crate) fn new(purpose: Purpose) -> Self {
        Self {
            purpose,
            is_active: true,
            view: View::Main,
            next_view: View::Main,
            password: Zeroizing::default(),
            confirmation: Zeroizing::default(),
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

    /// Tells the user that the settings still do not load.
    pub(crate) fn fail_rescue(&mut self, problem: SettingsProblem) {
        self.purpose = Purpose::Rescue(problem);
        self.next_view = View::Main;

        self.fail(match problem {
            SettingsProblem::Missing => LockProblem::StillMissing,
            SettingsProblem::Unreadable => LockProblem::StillUnreadable,
        });
    }

    /// Whether the window belongs to the lock screen.
    pub(crate) fn is_active(&self) -> bool {
        self.is_active
    }

    /// The covered share of the window, from 0 to 1.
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

                ui.block_centered_at(OPTICAL_CENTER, ("lock", self.view), MARGIN, layout, |ui| {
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

        let (title, subtitle): (_, &[&str]) = match (self.view, self.purpose) {
            (View::Reset, _) => ("Reset vault", &[]),
            (View::StartFresh, _) => (
                "Start fresh",
                &[
                    "You begin with an empty vault and default settings.",
                    "The old files are kept in a folder called old-vault.",
                ],
            ),
            (View::Main, Purpose::Unlock) => ("Pulsar is locked", &[]),
            (View::Main, Purpose::NewPassword) => (
                "Create a master password",
                &["It can't be recovered, so pick something memorable."],
            ),
            (View::Main, Purpose::Rescue(SettingsProblem::Missing)) => (
                "Your settings file is missing",
                &[
                    "Your vault can't be opened without settings.json.",
                    "Put the file back and try again.",
                ],
            ),
            (View::Main, Purpose::Rescue(SettingsProblem::Unreadable)) => (
                "Your settings file can't be read",
                &[
                    "Your vault can't be opened without settings.json.",
                    "Replace it with a working copy and try again.",
                ],
            ),
        };

        ui.add(logo);
        ui.multiply_opacity(rest_shown);
        ui.add_space(LOGO_GAP);

        ui.add(
            Label::new(title)
                .style(TextStyle::Display)
                .wrap()
                .align(Align::Center),
        );

        if !subtitle.is_empty() {
            ui.add_space(SUBTITLE_GAP);
        }

        for line in subtitle {
            ui.add(Label::new(*line).dim().wrap().align(Align::Center));
        }

        ui.add_space(FORM_GAP);

        match (self.view, self.purpose) {
            (View::Reset, _) => {
                let delete = ConfirmButton::new("Delete vault")
                    .fill_width()
                    .height(FIELD_HEIGHT);

                self.show_question(ui, &delete)
                    .then_some(LockRequest::DeleteVault)
            }
            (View::StartFresh, _) => {
                let start = Button::primary("Start fresh")
                    .fill_width()
                    .height(FIELD_HEIGHT);

                self.show_question(ui, &start)
                    .then_some(LockRequest::StartFresh)
            }
            (View::Main, Purpose::Rescue(_)) => self.show_rescue(ui),
            (View::Main, _) => self.show_passwords(ui, is_busy),
        }
    }

    fn show_passwords(&mut self, ui: &mut Ui<'_>, is_busy: bool) -> Option<LockRequest> {
        let shakes = std::mem::take(&mut self.shakes);
        let is_submitted = ui
            .centered_column(form_width(ui), |ui| {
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

        self.show_notice(ui);

        if self.purpose == Purpose::Unlock && show_link(ui, "Forgot your password?") {
            self.switch_to(View::Reset);
        }

        if is_submitted { self.submit() } else { None }
    }

    /// Shows what can be done while the settings do not load.
    fn show_rescue(&mut self, ui: &mut Ui<'_>) -> Option<LockRequest> {
        let mut request = None;
        let shakes = std::mem::take(&mut self.shakes);

        ui.centered_column(form_width(ui), |ui| {
            ui.shaking("rescue", shakes, |ui| {
                ui.columns(2, FIELD_GAP, |column, ui| {
                    if column == 0 {
                        let start_fresh = Button::neutral("Start fresh…")
                            .fill_width()
                            .height(FIELD_HEIGHT);

                        if ui.add(start_fresh).clicked() {
                            self.switch_to(View::StartFresh);
                        }
                    } else {
                        let try_again = Button::primary("Try again")
                            .fill_width()
                            .height(FIELD_HEIGHT);

                        if ui.add(try_again).clicked() {
                            request = Some(LockRequest::TryAgain);
                        }
                    }
                });
            });
        });

        self.show_notice(ui);

        if show_link(ui, "Open the data folder") {
            request = Some(LockRequest::OpenDataFolder);
        }

        request
    }

    fn fields(&self) -> &'static [Field] {
        match self.purpose {
            Purpose::Unlock => &[Field::Password],
            Purpose::NewPassword => &[Field::Password, Field::Confirmation],
            Purpose::Rescue(_) => &[],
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

    /// The line under the form. It keeps its height while it is empty, so nothing jumps.
    fn show_notice(&self, ui: &mut Ui<'_>) {
        const GAP: f32 = 12.0;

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

        ui.add_space(GAP);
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

    /// Asks once more before something big, with `answer` as the button that goes on with it.
    /// Returns whether it was clicked.
    fn show_question<W: Widget + Clone>(&mut self, ui: &mut Ui<'_>, answer: &W) -> bool {
        let mut is_confirmed = false;

        ui.centered_column(form_width(ui), |ui| {
            ui.columns(2, FIELD_GAP, |column, ui| {
                if column == 0 {
                    let cancel = Button::neutral("Cancel").fill_width().height(FIELD_HEIGHT);
                    if ui.add(cancel).clicked() {
                        self.switch_to(View::Main);
                    }
                } else {
                    is_confirmed = ui.add(answer.clone()).clicked();
                }
            });
        });

        self.show_notice(ui);

        if ui.input_mut().consume_key(Key::Escape) {
            self.switch_to(View::Main);
        }

        is_confirmed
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

/// The width of the form, which holds the same words in larger text.
fn form_width(ui: &Ui<'_>) -> f32 {
    FORM_WIDTH * ui.ctx().text_scale()
}

/// Shows a quiet link under the form. Returns whether it was clicked.
fn show_link(ui: &mut Ui<'_>, text: &'static str) -> bool {
    const GAP: f32 = 14.0;

    let theme = *ui.theme();
    let link = Link::new(text)
        .style(TextStyle::Secondary)
        .colors(theme.text_faint, theme.text_dim);

    ui.add_space(GAP);
    ui.add(link).clicked()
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
    fn a_failed_rescue_says_what_is_wrong_now() {
        let mut screen = LockScreen::new(Purpose::Rescue(SettingsProblem::Missing));
        screen.switch_to(View::StartFresh);
        screen.fail_rescue(SettingsProblem::Unreadable);

        assert_eq!(screen.purpose, Purpose::Rescue(SettingsProblem::Unreadable));
        assert_eq!(screen.problem, Some(LockProblem::StillUnreadable));
        assert_eq!(screen.next_view, View::Main);
        assert!(screen.is_active());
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
