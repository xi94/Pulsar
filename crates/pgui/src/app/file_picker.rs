//! The system's dialog for opening a file or a folder.

use std::path::PathBuf;
use std::pin::Pin;
use std::sync::mpsc::{self, Receiver, TryRecvError};
use std::thread;

use crate::app::AppContext;

/// The system's dialog for choosing a file to open.
///
/// It runs next to the application, which keeps drawing and asks the [`OpenFilePicker`] for the
/// answer once per frame.
///
/// ```no_run
/// use pgui::prelude::*;
/// use pgui::{FilePicker, OpenFilePicker, PickedFile};
///
/// #[derive(Default)]
/// struct Viewer {
///     picker: Option<OpenFilePicker>,
/// }
///
/// impl App for Viewer {
///     fn ui(&mut self, ui: &mut Ui<'_>, app: &mut AppContext<'_>) {
///         if ui.button("Open…").clicked() && self.picker.is_none() {
///             let picker = FilePicker::new("Open a picture").filter("Pictures", &["png", "jpg"]);
///             self.picker = Some(picker.open(app));
///         }
///
///         let answer = self.picker.as_ref().map(OpenFilePicker::poll);
///         match answer {
///             Some(PickedFile::Waiting) | None => {}
///             Some(PickedFile::Chosen(path)) => {
///                 println!("{}", path.display());
///                 self.picker = None;
///             }
///             Some(PickedFile::Cancelled) => self.picker = None,
///         }
///     }
/// }
/// ```
#[derive(Debug, Clone)]
#[must_use = "show it with `.open(app)`"]
pub struct FilePicker {
    title: String,
    folder: Option<PathBuf>,
    filters: Vec<(String, Vec<String>)>,
    picks_folder: bool,
}

/// A [`FilePicker`] that is on screen.
#[derive(Debug)]
pub struct OpenFilePicker {
    answer: Receiver<Option<PathBuf>>,
}

/// What came of an [`OpenFilePicker`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PickedFile {
    /// The dialog is still open.
    Waiting,

    Chosen(PathBuf),

    /// The dialog was closed without a choice, or the system could not show it.
    Cancelled,
}

impl FilePicker {
    pub fn new(title: impl Into<String>) -> Self {
        Self {
            title: title.into(),
            folder: None,
            filters: Vec::new(),
            picks_folder: false,
        }
    }

    /// Asks for a folder instead of a file.
    pub fn folder(mut self) -> Self {
        self.picks_folder = true;
        self
    }

    /// Starts in `folder` instead of the last one that was used.
    pub fn start_in(mut self, folder: impl Into<PathBuf>) -> Self {
        self.folder = Some(folder.into());
        self
    }

    /// Offers only files that end in one of `extensions`, which are written without the dot.
    pub fn filter(mut self, name: impl Into<String>, extensions: &[&str]) -> Self {
        let extensions = extensions.iter().map(ToString::to_string).collect();
        self.filters.push((name.into(), extensions));
        self
    }

    /// Shows the dialog over the application's window.
    pub fn open(self, app: &AppContext<'_>) -> OpenFilePicker {
        let mut dialog = rfd::AsyncFileDialog::new()
            .set_title(self.title)
            .set_parent(app.window().native());

        if let Some(folder) = self.folder {
            dialog = dialog.set_directory(folder);
        }

        for (name, extensions) in &self.filters {
            dialog = dialog.add_filter(name, extensions);
        }

        // macOS only shows dialogs that were created on the main thread. Waiting for the answer can
        // happen anywhere.
        let picked: Pin<Box<dyn Future<Output = Option<rfd::FileHandle>> + Send>> =
            if self.picks_folder {
                Box::pin(dialog.pick_folder())
            } else {
                Box::pin(dialog.pick_file())
            };

        let (sender, answer) = mpsc::channel();
        let waker = app.waker();

        let waiting = thread::Builder::new()
            .name("pgui-file-picker".to_owned())
            .spawn(move || {
                let file = pollster::block_on(picked);

                // The application may have dropped the picker in the meantime.
                let _ = sender.send(file.map(|file| file.path().to_owned()));
                waker.wake();
            });

        if let Err(error) = waiting {
            tracing::error!(
                error = &error as &dyn std::error::Error,
                "could not wait for the file dialog"
            );
        }

        OpenFilePicker { answer }
    }
}

impl OpenFilePicker {
    /// The answer, if there is one yet. Drop the picker after anything but
    /// [`PickedFile::Waiting`].
    pub fn poll(&self) -> PickedFile {
        match self.answer.try_recv() {
            Ok(Some(path)) => PickedFile::Chosen(path),
            Err(TryRecvError::Empty) => PickedFile::Waiting,
            Ok(None) | Err(TryRecvError::Disconnected) => PickedFile::Cancelled,
        }
    }
}
