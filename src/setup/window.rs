//! The setup window: which page is open, and what its buttons do.

use std::cell::RefCell;
use std::path::PathBuf;
use std::process::Command as Process;
use std::rc::Rc;
use std::time::{Duration, Instant};

use installer::{Installation, Installer, Options, PendingRemoval};
use pgui::prelude::*;
use pgui::{
    Backdrop, Claim, FilePicker, ImageData, OpenFilePicker, PickedFile, RendererSettings,
    SingleInstance,
};

use super::job::{self, Job, Task};
use super::screen::{self, Action, Page, View};
use crate::settings::Settings;
use crate::{APP_ICON, art, identity, style};

const WINDOW_SIZE: Vec2 = Vec2::new(480.0, 380.0);
const TITLE_BAR: f32 = 40.0;

/// The rate at which the bar follows the work, and the time it stays full before the next page.
const PROGRESS_RATE: f32 = 10.0;
const PROGRESS_FULL: f32 = 0.995;
const FULL_HOLD: Duration = Duration::from_millis(250);

/// The purpose of the window.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Purpose {
    /// Pulsar was started for the first time, and asks if it should be installed.
    FirstRun,

    /// The user wants to change how Pulsar is installed.
    Manage,

    Uninstall,
}

/// The next action once the window is closed.
#[derive(Debug, Default)]
pub(crate) struct Ending {
    /// Whether the user wants to use Pulsar without installing it.
    pub(crate) starts_portable: bool,

    /// The rest of an uninstall, which has to wait until the program has ended.
    pub(crate) removal: Option<PendingRemoval>,
}

/// Shows the window until the user is done with it. `data` is Pulsar's data folder.
///
/// # Errors
///
/// Fails when the window cannot be opened.
pub(crate) fn run(purpose: Purpose, settings: &Settings, data: PathBuf) -> pgui::Result<Ending> {
    let instance = match SingleInstance::claim(identity::of_setup()) {
        Claim::First(instance) => instance,
        Claim::Taken(running) => {
            running.show();
            return Ok(Ending::default());
        }
    };

    // The page has to be easy to read, whatever the user chose as Pulsar's background.
    let style = Style {
        backdrop: Backdrop::default(),
        ..style::of(settings)
    };

    let options = AppOptions::new("Pulsar setup")
        .with_fixed_size(WINDOW_SIZE.x, WINDOW_SIZE.y)
        .with_icon(APP_ICON)
        .with_theme(settings.current_theme())
        .with_style(style)
        .with_renderer(RendererSettings {
            preferred_api: settings.renderer,
            ..RendererSettings::default()
        })
        .with_instance(instance);

    let ending = Rc::new(RefCell::new(Ending::default()));
    let window_ending = Rc::clone(&ending);
    pgui::run(options, move |app| {
        SetupWindow::new(app, purpose, data, window_ending)
    })?;

    Ok(ending.take())
}

struct SetupWindow {
    purpose: Purpose,
    data: PathBuf,
    ending: Rc<RefCell<Ending>>,

    installer: Installer,
    installation: Option<Installation>,

    page: Page,

    /// The folder to install to, as it is typed.
    folder: String,
    folder_problem: Option<&'static str>,
    picker: Option<OpenFilePicker>,

    options: Options,
    deletes_data: bool,

    job: Option<Job>,
    progress: f32,

    /// When the bar was full.
    full_since: Option<Instant>,

    logo: Option<Texture>,
}

impl SetupWindow {
    fn new(
        app: &mut AppContext<'_>,
        purpose: Purpose,
        data: PathBuf,
        ending: Rc<RefCell<Ending>>,
    ) -> Self {
        let installer = super::installer();
        let installation = installer.find();

        let page = match (&installation, purpose) {
            (Some(_), Purpose::Manage) => Page::Manage,
            (Some(_), Purpose::Uninstall) => Page::ConfirmUninstall,
            _ => Page::Choose,
        };

        let options = match page {
            Page::Choose => Options::default(),
            _ => installer.options(),
        };

        let folder = match &installation {
            Some(installation) => Some(installation.folder.clone()),
            None => installer.default_folder().ok(),
        };

        let folder = folder.unwrap_or_default().display().to_string();

        Self {
            purpose,
            data,
            ending,
            installer,
            installation,
            page,
            folder,
            folder_problem: None,
            picker: None,
            options,
            deletes_data: false,
            job: None,
            progress: 0.0,
            full_since: None,
            logo: load_logo(app),
        }
    }

    // ---- Work -----------------------------------------------------------------------------------

    fn start(&mut self, task: Task, app: &AppContext<'_>) {
        self.progress = 0.0;
        self.full_since = None;
        self.job = Some(Job::start(&self.installer, task, app.waker()));
    }

    /// Goes on once the work is finished and the user has seen the bar fill up.
    fn follow_job(&mut self, ctx: &mut Context, app: &mut AppContext<'_>) {
        let Some(job) = &mut self.job else {
            return;
        };

        job.poll();
        let result = job.result();

        if self.page == Page::Manage {
            if result.is_some() {
                app.exit();
            }

            return;
        }

        if self.page != Page::Working {
            return;
        }

        self.progress = ctx.animate_at(Id::new("setup_progress"), job.fraction(), PROGRESS_RATE);

        match result {
            None => {}
            Some(Err(_)) => self.page = Page::Failed,
            Some(Ok(done)) => {
                self.ending.borrow_mut().removal.clone_from(&done.removal);

                if self.progress >= PROGRESS_FULL {
                    self.finish_when_seen(ctx);
                }
            }
        }
    }

    fn finish_when_seen(&mut self, ctx: &Context) {
        let full_for = self.full_since.get_or_insert_with(Instant::now).elapsed();

        match FULL_HOLD.checked_sub(full_for) {
            Some(rest) if !rest.is_zero() => ctx.request_repaint_after(rest),
            _ => self.page = Page::Done,
        }
    }

    // ---- Buttons --------------------------------------------------------------------------------

    fn run(&mut self, action: Action, ctx: &mut Context, app: &mut AppContext<'_>) {
        match action {
            Action::ChooseInstall => self.page = Page::Location,
            Action::ChoosePortable => self.choose_portable(app),
            Action::Browse => self.browse(app),
            Action::Install => self.install(ctx, app),
            Action::OpenFolder => self.open_folder(),
            Action::SaveOptions => self.save_options(app),
            Action::AskToUninstall => self.page = Page::ConfirmUninstall,
            Action::Uninstall => self.uninstall(ctx, app),
            Action::OpenPulsar => self.open_pulsar(app),
            Action::Back => self.go_back(),
            Action::Close => app.exit(),
        }

        ctx.request_repaint();
    }

    fn choose_portable(&self, app: &mut AppContext<'_>) {
        if self.purpose == Purpose::FirstRun {
            if let Err(error) = self.installer.mark_setup_complete() {
                tracing::warn!(
                    error = &error as &dyn std::error::Error,
                    "the setup will be offered again"
                );
            }

            self.ending.borrow_mut().starts_portable = true;
        }

        app.exit();
    }

    fn browse(&mut self, app: &AppContext<'_>) {
        let picker = FilePicker::new("Choose where to install Pulsar")
            .folder()
            .start_in(self.folder.trim());

        self.picker = Some(picker.open(app));
    }

    fn take_picked_folder(&mut self) {
        match self.picker.as_ref().map(OpenFilePicker::poll) {
            None | Some(PickedFile::Waiting) => return,
            Some(PickedFile::Cancelled) => {}
            Some(PickedFile::Chosen(folder)) => {
                self.folder = self.installer.folder_inside(&folder).display().to_string();
                self.folder_problem = None;
            }
        }

        self.picker = None;
    }

    fn install(&mut self, ctx: &mut Context, app: &AppContext<'_>) {
        let folder = PathBuf::from(self.folder.trim());

        self.folder_problem = if folder.as_os_str().is_empty() {
            Some("Choose a folder for Pulsar.")
        } else if !folder.is_absolute() {
            Some("Use a full path, like C:\\Apps\\Pulsar.")
        } else {
            None
        };

        if self.folder_problem.is_some() {
            return;
        }

        self.go_to_work(ctx);
        let options = self.options;
        self.start(Task::Install { folder, options }, app);
    }

    fn uninstall(&mut self, ctx: &mut Context, app: &AppContext<'_>) {
        let Some(installation) = self.installation.clone() else {
            return;
        };

        self.go_to_work(ctx);
        let data = self.deletes_data.then(|| self.data.clone());
        self.start(Task::Uninstall { installation, data }, app);
    }

    fn go_to_work(&mut self, ctx: &mut Context) {
        ctx.forget_animation(Id::new("setup_progress"));
        ctx.animate_in(Id::new("setup_progress"), false);
        self.page = Page::Working;
    }

    /// Closes the window once the shortcuts are how the user wants them.
    fn save_options(&mut self, app: &mut AppContext<'_>) {
        let is_unchanged = self.options == self.installer.options();

        match self.installation.clone() {
            Some(installation) if !is_unchanged => {
                let options = self.options;
                let task = Task::Change {
                    installation,
                    options,
                };

                self.start(task, app);
            }
            _ => app.exit(),
        }
    }

    fn open_folder(&self) {
        if let Some(installation) = &self.installation
            && let Err(error) = open::that_detached(&installation.folder)
        {
            tracing::warn!(%error, "could not open the folder");
        }
    }

    /// Starts the installed Pulsar. The one that runs, if any, would only come to the front.
    fn open_pulsar(&self, app: &mut AppContext<'_>) {
        let installed = match self.job.as_ref().and_then(Job::result) {
            Some(Ok(done)) => done.installed.as_ref(),
            _ => None,
        };

        if let Some(program) = installed {
            if !job::close_pulsar(None) {
                return;
            }

            if let Err(error) = Process::new(program).spawn() {
                tracing::error!(%error, "could not start the installed version");
            }
        }

        app.exit();
    }

    fn go_back(&mut self) {
        self.page = match self.page {
            Page::Location => Page::Choose,
            Page::ConfirmUninstall => Page::Manage,
            Page::Failed => {
                self.installation = self.installer.find();
                let was_uninstalling = self
                    .job
                    .as_ref()
                    .is_some_and(|job| matches!(job.task, Task::Uninstall { .. }));

                if was_uninstalling && self.installation.is_some() {
                    Page::Manage
                } else {
                    Page::Location
                }
            }
            page => page,
        };
    }

    /// Escape goes back where there is a way back, and closes the window elsewhere.
    fn escape_action(&self) -> Option<Action> {
        match self.page {
            Page::Location | Page::ConfirmUninstall | Page::Failed => Some(Action::Back),
            Page::Manage => Some(Action::Close),
            Page::Choose if self.purpose != Purpose::FirstRun => Some(Action::Close),
            _ => None,
        }
    }

    /// Enter only does what can be undone, so it never uninstalls.
    fn enter_action(&self) -> Option<Action> {
        match self.page {
            Page::Location | Page::Done | Page::Failed => {
                screen::main_button(self.page, self.job.as_ref()).map(|(_, action)| action)
            }
            _ => None,
        }
    }

    fn key_action(&self, ui: &mut Ui<'_>) -> Option<Action> {
        if self.is_busy() {
            return None;
        }

        // The text field reports Enter itself, and Escape leaves it first.
        if ui.ctx().focused().is_some() {
            if ui.input_mut().consume_key(Key::Escape) {
                ui.ctx_mut().clear_focus();
            }

            return None;
        }

        if ui.input_mut().consume_key(Key::Enter) {
            self.enter_action()
        } else if ui.input_mut().consume_key(Key::Escape) {
            self.escape_action()
        } else {
            None
        }
    }

    /// Whether the user has to wait for something, such as the folder dialog.
    fn is_busy(&self) -> bool {
        let is_saving = self.page == Page::Manage && self.job.is_some();
        is_saving || self.page == Page::Working || self.picker.is_some()
    }
}

impl App for SetupWindow {
    fn update(&mut self, ctx: &mut Context, app: &mut AppContext<'_>) {
        self.take_picked_folder();
        self.follow_job(ctx, app);
    }

    fn ui(&mut self, ui: &mut Ui<'_>, app: &mut AppContext<'_>) {
        let title_bar = ui.cut(Side::Top, TITLE_BAR);
        ui.window_drag_area(title_bar);

        let pressed = self.key_action(ui);
        let is_busy = self.is_busy();

        let clicked = screen::show(
            ui,
            View {
                page: self.page,
                logo: self.logo,
                installed_in: self.installation.as_ref().map(|it| it.folder.as_path()),
                folder: &mut self.folder,
                folder_problem: &mut self.folder_problem,
                options: &mut self.options,
                deletes_data: &mut self.deletes_data,
                job: self.job.as_ref(),
                progress: self.progress,
                is_busy,
            },
        );

        ui.scope_at(title_bar, Layout::right_to_left(), |ui| {
            ui.add(WindowControls::default().without_maximize());
        });

        if let Some(action) = pressed.or(clicked) {
            self.run(action, ui.ctx_mut(), app);
        }
    }
}

fn load_logo(app: &mut AppContext<'_>) -> Option<Texture> {
    ImageData::decode(art::LOGO)
        .and_then(|logo| app.load_image(&logo))
        .inspect_err(|error| {
            let error: &dyn std::error::Error = error;
            tracing::warn!(error, "the logo could not be shown");
        })
        .ok()
}
