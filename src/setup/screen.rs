//! The pages of the setup window.

use std::path::Path;

use installer::Options;
use pgui::prelude::*;

use super::job::{Job, Task};

const MARGIN: f32 = 36.0;
const FOOTER: f32 = 64.0;

const FIELD_HEIGHT: f32 = 38.0;
const FIELD_BUTTON: f32 = 28.0;
const FIELD_BUTTON_MARGIN: f32 = 5.0;

const OPTIONS_GAP: f32 = 28.0;
const OPTION_GAP: f32 = 8.0;

/// The vertical centre of centred pages. Slightly above the middle looks centred.
const OPTICAL_CENTER: f32 = 0.455;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(super) enum Page {
    /// Install Pulsar, or use it without.
    Choose,

    /// The folder to install to.
    Location,

    Working,
    Done,
    Failed,

    /// The setup of the installed Pulsar.
    Manage,
    ConfirmUninstall,
}

impl Page {
    /// The depth of the page in the setup.
    fn depth(self) -> u32 {
        match self {
            Self::Choose | Self::Manage => 0,
            Self::Location | Self::ConfirmUninstall => 1,
            Self::Working => 2,
            Self::Done | Self::Failed => 3,
        }
    }

    fn has_footer(self) -> bool {
        !matches!(self, Self::Choose | Self::Working)
    }
}

/// The user's request.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Action {
    ChooseInstall,
    ChoosePortable,
    Browse,
    Install,
    OpenFolder,
    SaveOptions,
    AskToUninstall,
    Uninstall,
    OpenPulsar,
    Back,
    Close,
}

/// The data that the pages show and change.
pub(super) struct View<'a> {
    pub(super) page: Page,
    pub(super) logo: Option<Texture>,
    pub(super) installed_in: Option<&'a Path>,

    pub(super) folder: &'a mut String,
    pub(super) folder_problem: &'a mut Option<&'static str>,
    pub(super) options: &'a mut Options,
    pub(super) deletes_data: &'a mut bool,

    pub(super) job: Option<&'a Job>,

    /// The fill of the bar, from 0 to 1.
    pub(super) progress: f32,

    /// Whether the user has to wait.
    pub(super) is_busy: bool,
}

pub(super) fn show(ui: &mut Ui<'_>, mut view: View<'_>) -> Option<Action> {
    let footer = ui.make_id("footer");
    let shown = ui.ctx_mut().animate_bool(footer, view.page.has_footer());

    // The line stays in place while the pages move.
    let above_footer = Margin {
        bottom: FOOTER,
        ..Margin::default()
    };

    ui.overlay(above_footer, Layout::bottom_up(), |ui| {
        ui.multiply_opacity(shown);
        ui.add(Separator::default().spacing(1.0));
    });

    ui.set_inert(view.is_busy);
    let page = view.page;
    Pages::new(page, page.depth()).show(ui, |ui, page| view.show_page(ui, page))
}

/// The button that goes on from a page.
pub(super) fn main_button(page: Page, job: Option<&Job>) -> Option<(&'static str, Action)> {
    let button = match page {
        Page::Location => ("Install", Action::Install),
        Page::Manage if job.is_some() => ("Saving", Action::SaveOptions),
        Page::Manage => ("Done", Action::SaveOptions),
        Page::ConfirmUninstall => ("Uninstall", Action::Uninstall),
        Page::Done if is_uninstall(job) => ("Close", Action::Close),
        Page::Done => ("Open Pulsar", Action::OpenPulsar),
        Page::Failed => ("Back", Action::Back),
        Page::Choose | Page::Working => return None,
    };

    Some(button)
}

fn is_uninstall(job: Option<&Job>) -> bool {
    job.is_some_and(|job| matches!(job.task, Task::Uninstall { .. }))
}

impl View<'_> {
    fn show_page(&mut self, ui: &mut Ui<'_>, page: Page) -> Option<Action> {
        let footer = page.has_footer().then(|| ui.cut(Side::Bottom, FOOTER));

        let margin = Margin::symmetric(MARGIN, 0.0);
        let layout = Layout::top_down().with_spacing(0.0);
        let clicked = ui.overlay(margin, layout, |ui| match page {
            Page::Choose => self.show_choices(ui),
            Page::Location => self.show_location(ui),
            Page::Manage => self.show_installation(ui),
            Page::ConfirmUninstall => {
                self.show_uninstall(ui);
                None
            }
            Page::Working | Page::Done | Page::Failed => {
                self.show_status(ui, page);
                None
            }
        });

        let pressed = footer.and_then(|area| self.show_footer(ui, area, page));
        pressed.or(clicked)
    }

    fn show_footer(&self, ui: &mut Ui<'_>, area: Rect, page: Page) -> Option<Action> {
        const BUTTON_HEIGHT: f32 = 34.0;
        const BUTTON_MIN_WIDTH: f32 = 96.0;
        const BUTTON_PADDING: f32 = 20.0;

        let margin = Margin::symmetric(MARGIN, (FOOTER - BUTTON_HEIGHT) * 0.5);
        let area = margin.shrink(area);

        let button = |label: &str, kind: ButtonKind| {
            Button::new(label)
                .kind(kind)
                .height(BUTTON_HEIGHT)
                .padding(BUTTON_PADDING)
                .min_width(BUTTON_MIN_WIDTH)
        };

        let mut action = None;

        let secondary = match page {
            Page::Location | Page::ConfirmUninstall => {
                Some((button("Back", ButtonKind::Ghost), Action::Back))
            }
            Page::Manage => Some((
                button("Uninstall", ButtonKind::Danger),
                Action::AskToUninstall,
            )),
            _ => None,
        };

        if let Some((button, wanted)) = secondary {
            ui.scope_at(area, Layout::left_to_right(), |ui| {
                if ui.add(button.id_salt("secondary")).clicked() {
                    action = Some(wanted);
                }
            });
        }

        if let Some((label, wanted)) = main_button(page, self.job) {
            let kind = if page == Page::ConfirmUninstall {
                ButtonKind::DangerArmed
            } else {
                ButtonKind::Primary
            };

            ui.scope_at(area, Layout::right_to_left(), |ui| {
                if ui.add(button(label, kind).id_salt("main")).clicked() {
                    action = Some(wanted);
                }
            });
        }

        action
    }

    // ---- Pages ----------------------------------------------------------------------------------

    fn show_choices(&self, ui: &mut Ui<'_>) -> Option<Action> {
        const HEADER_GAP: f32 = 30.0;
        const CHOICE_GAP: f32 = 10.0;

        let layout = Layout::top_down().with_spacing(0.0);
        ui.block_centered_at(OPTICAL_CENTER, "choices", 0.0, layout, |ui| {
            let mut action = None;

            ui.rising_in(0, |ui| self.show_header(ui));
            ui.add_space(HEADER_GAP);

            ui.rising_in(1, |ui| {
                let install = ChoiceRow::new(Icon::Download, "Install")
                    .note("Adds shortcuts and an uninstaller");

                if ui.add(install).clicked() {
                    action = Some(Action::ChooseInstall);
                }
            });

            ui.add_space(CHOICE_GAP);

            ui.rising_in(2, |ui| {
                let portable =
                    ChoiceRow::new(Icon::File, "Portable").note("Nothing is added to your system");

                if ui.add(portable).clicked() {
                    action = Some(Action::ChoosePortable);
                }
            });

            action
        })
    }

    fn show_location(&mut self, ui: &mut Ui<'_>) -> Option<Action> {
        const FIELD_GAP: f32 = 12.0;
        const MAX_PATH: usize = 1024;

        let mut action = None;
        show_title(ui, "Install", "Where should Pulsar go?");
        ui.add_space(FIELD_GAP);

        ui.rising_in(1, |ui| {
            let field = TextEdit::new(self.folder)
                .id_salt("folder")
                .height(FIELD_HEIGHT)
                .max_length(MAX_PATH)
                .failed(self.folder_problem.is_some())
                .trailing_margin(FIELD_BUTTON_MARGIN);

            let field = field.show_with(ui, FIELD_BUTTON, |ui| {
                ui.add(folder_button(Icon::Folder)).clicked()
            });

            if field.response.changed() {
                *self.folder_problem = None;
            }

            if field.submitted {
                action = Some(Action::Install);
            }

            if field.inner {
                action = Some(Action::Browse);
            }
        });

        // The line has its room whether there is a problem or not, so nothing moves.
        let line = Vec2::new(ui.available_width(), OPTIONS_GAP);
        let problem = self.folder_problem.unwrap_or_default();
        ui.allocate_ui(line, Layout::left_to_right(), |ui| {
            let error = ui.theme().error;
            ui.add(Label::new(problem).style(TextStyle::Secondary).color(error));
        });

        self.show_options(ui);
        action
    }

    fn show_installation(&mut self, ui: &mut Ui<'_>) -> Option<Action> {
        const TOP_GAP: f32 = 20.0;
        const HEADER_GAP: f32 = 16.0;
        const CAPTION_GAP: f32 = 4.0;

        const RADIUS: f32 = 8.0;
        const EDGE: f32 = 0.12;
        const PADDING: f32 = 12.0;

        let mut action = None;
        ui.add_space(TOP_GAP);
        ui.rising_in(0, |ui| self.show_header(ui));
        ui.add_space(HEADER_GAP);

        if let Some(folder) = self.installed_in {
            ui.rising_in(1, |ui| {
                ui.add(
                    Label::new("Installed in")
                        .style(TextStyle::Secondary)
                        .faint(),
                );

                ui.add_space(CAPTION_GAP);

                let size = Vec2::new(ui.available_width(), FIELD_HEIGHT);
                let margin = Margin {
                    left: PADDING,
                    right: FIELD_BUTTON_MARGIN,
                    ..Margin::default()
                };

                let field = Frame::none()
                    .fill(FrameFill::Solid(ui.theme().field, EDGE))
                    .radius(RADIUS)
                    .size(size)
                    .margin(margin)
                    .layout(Layout::right_to_left().with_spacing(FIELD_BUTTON_MARGIN));

                field.show(ui, |ui| {
                    if ui.add(folder_button(Icon::FolderOpen)).clicked() {
                        action = Some(Action::OpenFolder);
                    }

                    let path = Label::new(folder.display().to_string()).dim();
                    ui.add(path.width(ui.available_width()));
                });
            });
        }

        ui.add_space(OPTIONS_GAP);
        self.show_options(ui);
        action
    }

    fn show_uninstall(&mut self, ui: &mut Ui<'_>) {
        const TEXT_GAP: f32 = 14.0;
        const LINE_GAP: f32 = 4.0;

        show_title(ui, "Uninstall", "Uninstall Pulsar?");
        ui.add_space(TEXT_GAP);

        ui.rising_in(1, |ui| {
            let removed = Label::new("Pulsar and its shortcuts will be removed.");
            ui.add(removed.style(TextStyle::Secondary).dim());
        });

        ui.add_space(LINE_GAP);

        let fate = if *self.deletes_data {
            "Your accounts and settings will be deleted too."
        } else {
            "Your accounts and settings stay on this PC."
        };

        let id = ui.make_id("deletes_data");
        let danger = ui.ctx_mut().animate_bool(id, *self.deletes_data);
        let theme = *ui.theme();

        ui.rising_in(2, |ui| {
            let color = theme.text_dim.mix(theme.error, danger);
            ui.add(Label::new(fate).style(TextStyle::Secondary).color(color));
        });

        ui.add_space(OPTIONS_GAP);

        ui.rising_in(3, |ui| {
            let label = "Also delete my accounts and settings";
            ui.add(Checkbox::new(self.deletes_data, label).fill(theme.error));
        });
    }

    /// The page while something is being done, and after it.
    fn show_status(&self, ui: &mut Ui<'_>, page: Page) {
        const LOGO: f32 = 52.0;
        const LOGO_GAP: f32 = 18.0;
        const TEXT_GAP: f32 = 12.0;
        const REMOVED_OPACITY: f32 = 0.5;

        const BAR_WIDTH: f32 = 240.0;
        const BAR_HEIGHT: f32 = 6.0;
        const MAX_LINES: usize = 3;

        let is_removed = page == Page::Done && is_uninstall(self.job);
        let layout = Layout::top_down()
            .with_cross_align(Align::Center)
            .with_spacing(0.0);

        ui.block_centered_at(OPTICAL_CENTER, "status", 0.0, layout, |ui| {
            ui.rising_in(0, |ui| {
                if is_removed {
                    ui.multiply_opacity(REMOVED_OPACITY);
                }

                if let Some(logo) = self.logo {
                    let logo = Image::new(logo, Vec2::new(LOGO, LOGO));
                    ui.add(logo.failed(page == Page::Failed));
                }
            });

            ui.add_space(LOGO_GAP);

            ui.rising_in(1, |ui| ui.heading(self.status_title(page)));
            ui.add_space(TEXT_GAP);

            ui.rising_in(2, |ui| {
                if page != Page::Working {
                    let detail = Label::new(self.status_detail(page))
                        .style(TextStyle::Secondary)
                        .dim()
                        .wrap()
                        .max_lines(MAX_LINES)
                        .align(Align::Center);

                    ui.add(detail);
                    return;
                }

                ui.centered_column(BAR_WIDTH, |ui| {
                    ui.add(ProgressBar::new(self.progress).height(BAR_HEIGHT));
                });

                ui.add_space(TEXT_GAP);

                let step = self.job.map_or("", Job::step_label);
                ui.add(Label::new(step).style(TextStyle::Secondary).faint());
            });
        });
    }

    fn status_title(&self, page: Page) -> &'static str {
        match (page, is_uninstall(self.job)) {
            (Page::Working, false) => "Installing Pulsar",
            (Page::Working, true) => "Uninstalling Pulsar",
            (Page::Done, false) => "Pulsar is installed",
            (Page::Done, true) => "Pulsar was uninstalled",
            (_, false) => "Pulsar couldn't be installed",
            (_, true) => "Pulsar couldn't be uninstalled",
        }
    }

    fn status_detail(&self, page: Page) -> &str {
        if page == Page::Failed {
            let result = self.job.and_then(Job::result);
            return match result {
                Some(Err(error)) => error.advice(),
                _ => "",
            };
        }

        match (is_uninstall(self.job), *self.deletes_data) {
            (true, true) => "Your accounts and settings were deleted too.",
            (true, false) => "Your accounts and settings are still on this PC.",
            (false, _) if self.options.start_menu_shortcut => "Find it in the Start menu.",
            (false, _) if self.options.desktop_shortcut => "Find it on your desktop.",
            (false, _) => "It's ready in the folder you picked.",
        }
    }

    // ---- Parts ----------------------------------------------------------------------------------

    /// The logo and the name of the app.
    fn show_header(&self, ui: &mut Ui<'_>) {
        const LOGO: f32 = 56.0;
        const GAP: f32 = 16.0;

        ui.row(LOGO, |ui| {
            ui.set_spacing(GAP);

            if let Some(logo) = self.logo {
                ui.add(Image::new(logo, Vec2::new(LOGO, LOGO)));
            }

            ui.display("Pulsar");
        });
    }

    fn show_options(&mut self, ui: &mut Ui<'_>) {
        /// The parts above the options come first.
        const FIRST_ORDER: u32 = 2;

        let options = [
            (&mut self.options.desktop_shortcut, "Desktop shortcut"),
            (&mut self.options.start_menu_shortcut, "Start menu shortcut"),
            (&mut self.options.starts_with_system, "Start with Windows"),
        ];

        for (order, (value, label)) in (FIRST_ORDER..).zip(options) {
            ui.rising_in(order, |ui| ui.add(Checkbox::new(value, label)));
            ui.add_space(OPTION_GAP);
        }
    }
}

/// The heading of a page, under a small line that says what this is about.
fn show_title(ui: &mut Ui<'_>, caption: &str, title: &str) {
    const TOP_GAP: f32 = 16.0;
    const CAPTION_GAP: f32 = 2.0;

    ui.add_space(TOP_GAP);
    ui.rising_in(0, |ui| {
        ui.add(Label::new(caption).style(TextStyle::Secondary).faint());
        ui.add_space(CAPTION_GAP);
        ui.heading(title);
    });
}

#[track_caller]
fn folder_button(icon: Icon) -> IconButton {
    IconButton::new(icon)
        .kind(ButtonKind::Neutral)
        .size(FIELD_BUTTON)
}
