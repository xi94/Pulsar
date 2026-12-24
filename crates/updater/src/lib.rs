//! Keeps the running program up to date.
//!
//! An [`Updater`] looks for a newer release and, once the user agrees, downloads it, checks who
//! signed it, and puts it in the place of the running program. All of that happens on another
//! thread. The app calls [`Updater::poll`] in every frame and shows the [`Stage`].
//!
//! ```no_run
//! use updater::{Source, Stage, Updater, Version};
//!
//! const RELEASE_KEY: [u8; 32] = [7; 32];
//!
//! let source = Source {
//!     manifest_url: "https://example.com/latest/update.json".to_owned(),
//!     user_agent: "Notes/1.4.0".to_owned(),
//!     key: RELEASE_KEY,
//!     current: Version::new(1, 4, 0),
//!     can_install: true,
//! };
//! let mut updater = Updater::new(source, || println!("there is news"));
//!
//! updater.check();
//! // Later, once there was news:
//! updater.poll();
//! if matches!(updater.stage(), Stage::Available) {
//!     updater.install();
//! }
//! ```
//!
//! The other half is making a release: [`Manifest::sign`] describes a build and signs it, and the
//! `sign-release` program does the same from the command line.

mod error;
mod install;
mod job;
mod release;
mod signing;

use std::path::PathBuf;

use http_client::Client;

pub use error::{Error, Result};
pub use http_client::Progress;
pub use install::{Startup, finish_interrupted_update};
pub use release::{Manifest, Version};
pub use signing::SigningKey;

use job::{Job, News};
use release::Offer;

/// The source of the updates, and the program they are for.
#[derive(Debug, Clone)]
pub struct Source {
    /// The address of the file that describes the newest release.
    pub manifest_url: String,

    /// The user agent for requests to the server, such as `Notes/1.4.0`.
    pub user_agent: String,

    /// The public half of the key that releases are signed with.
    pub key: [u8; 32],

    /// The version that is running.
    pub current: Version,

    /// Whether the program may replace itself. Otherwise the user is told to do it.
    pub can_install: bool,
}

/// The stage of an update.
#[derive(Debug)]
pub enum Stage {
    /// No check has been made yet.
    Idle,

    /// The newest release is being looked up.
    Checking,

    /// The running version is the newest one.
    UpToDate,

    /// The newest release could not be found out.
    CheckFailed(Error),

    /// There is a newer version, ready to be downloaded.
    Available,

    /// There is a newer version, but the user has to install it.
    ManualUpgrade,

    /// The new version is on its way.
    Downloading(Progress),

    /// The download is complete, and its signature is being checked.
    Verifying,

    /// The new version is taking the place of the running one.
    Installing,

    /// The new version is in place, and `program` starts it.
    Installed {
        /// The program to start.
        program: PathBuf,
    },

    /// The update broke off. The running version is still in place.
    Failed(Error),

    /// The user stopped the update.
    Cancelled,
}

impl Stage {
    /// Whether something is going on that ends by itself.
    pub fn is_busy(&self) -> bool {
        matches!(
            self,
            Self::Checking | Self::Downloading(_) | Self::Verifying | Self::Installing
        )
    }

    /// Whether there is a newer version, however far it is.
    pub fn has_update(&self) -> bool {
        !matches!(
            self,
            Self::Idle | Self::Checking | Self::UpToDate | Self::CheckFailed(_)
        )
    }
}

/// Finds and installs updates.
#[derive(Debug)]
pub struct Updater {
    source: Source,
    client: Client,
    wake: job::Wake,
    stage: Stage,
    manifest: Option<Manifest>,
    download: Progress,
    job: Option<Job>,
}

impl Updater {
    /// An updater that calls `wake` from another thread whenever [`poll`](Self::poll) has news.
    pub fn new(source: Source, wake: impl Fn() + Send + Sync + 'static) -> Self {
        let client = Client::new(&source.user_agent);
        Self::with_client(source, client, wake)
    }

    /// An updater that also accepts addresses without encryption, to try updates out with a server
    /// on this computer. A build still has to be signed.
    pub fn for_local_tests(source: Source, wake: impl Fn() + Send + Sync + 'static) -> Self {
        let client = Client::for_local_tests(&source.user_agent);
        Self::with_client(source, client, wake)
    }

    fn with_client(
        source: Source,
        client: Client,
        wake: impl Fn() + Send + Sync + 'static,
    ) -> Self {
        Self {
            source,
            client,
            wake: job::Wake::new(wake),
            stage: Stage::Idle,
            manifest: None,
            download: Progress::default(),
            job: None,
        }
    }

    /// The stage of the update.
    pub fn stage(&self) -> &Stage {
        &self.stage
    }

    /// The newest release, once a check has found out about it.
    pub fn manifest(&self) -> Option<&Manifest> {
        self.manifest.as_ref()
    }

    /// The progress of the download, final once it has ended.
    pub fn download(&self) -> Progress {
        self.download
    }

    /// Looks for a newer version, unless one was found already.
    pub fn check(&mut self) {
        if self.stage.is_busy() || self.stage.has_update() {
            return;
        }

        self.stage = Stage::Checking;
        match Job::check(&self.client, &self.source, &self.wake) {
            Ok(job) => self.job = Some(job),
            Err(error) => self.stage = Stage::CheckFailed(error),
        }
    }

    /// Downloads and installs the version that was found. Does nothing when there is none.
    pub fn install(&mut self) {
        let is_ready = matches!(
            self.stage,
            Stage::Available | Stage::Failed(_) | Stage::Cancelled
        );

        let Some(manifest) = self.manifest.as_ref().filter(|_| is_ready) else {
            return;
        };

        self.download = Progress::default();
        self.stage = Stage::Downloading(self.download);

        match Job::install(&self.client, &self.source, manifest, &self.wake) {
            Ok(job) => self.job = Some(job),
            Err(error) => self.stage = Stage::Failed(error),
        }
    }

    /// Stops the download. An update that is being installed already is finished instead.
    pub fn cancel(&mut self) {
        let is_stopped = matches!(self.stage, Stage::Downloading(_) | Stage::Verifying)
            && self.job.as_ref().is_some_and(Job::cancel);

        if is_stopped {
            self.job = None;
            self.stage = Stage::Cancelled;
        }
    }

    /// Takes in what has happened since the last call. Returns whether the stage changed.
    pub fn poll(&mut self) -> bool {
        let Some(job) = &self.job else {
            return false;
        };

        let news = job.news();
        let has_news = !news.is_empty();

        for news in news {
            self.take_news(news);
        }

        if !self.stage.is_busy() {
            self.job = None;
        }

        has_news
    }

    fn take_news(&mut self, news: News) {
        self.stage = match news {
            News::Checked(Ok((manifest, offer))) => {
                tracing::info!(version = manifest.version, ?offer, "looked for an update");

                self.manifest = Some(manifest);
                match offer {
                    Offer::UpToDate => Stage::UpToDate,
                    Offer::Available => Stage::Available,
                    Offer::ManualUpgrade => Stage::ManualUpgrade,
                }
            }
            News::Checked(Err(error)) => {
                tracing::warn!(
                    error = &error as &dyn std::error::Error,
                    "could not look for an update"
                );

                Stage::CheckFailed(error)
            }
            News::Received(progress) => {
                self.download = progress;
                Stage::Downloading(progress)
            }
            News::Verifying => {
                // Not every last piece is reported, but by now they have all arrived.
                self.download.received = self.download.total.unwrap_or(self.download.received);
                Stage::Verifying
            }
            News::Installing => Stage::Installing,
            News::Installed(Ok(program)) => {
                tracing::info!("the update is installed");
                Stage::Installed { program }
            }
            News::Installed(Err(error)) => {
                tracing::error!(
                    error = &error as &dyn std::error::Error,
                    "could not install the update"
                );

                Stage::Failed(error)
            }
        };
    }
}

#[cfg(test)]
mod tests {
    use std::io::{BufRead as _, BufReader, Write as _};
    use std::net::TcpListener;
    use std::sync::mpsc;
    use std::thread;
    use std::time::Duration;

    use base64ct::{Base64, Encoding as _};
    use ed25519_dalek::{Signer as _, SigningKey};
    use sha2::{Digest as _, Sha256};

    use super::*;

    const BUILD: &[u8] = b"this is signed, but it is not a program";

    /// A server on this computer with a release on it, and an updater that asks it.
    struct Release {
        updater: Updater,
        news: mpsc::Receiver<()>,
    }

    impl Release {
        fn new(version: &str, build: &'static [u8], signed: &[u8]) -> Self {
            let listener = TcpListener::bind("127.0.0.1:0").expect("a free port");
            let address = format!("http://{}", listener.local_addr().expect("it is bound"));

            let signer = SigningKey::from_bytes(&[1; 32]);
            let signature = signer.sign(&Sha256::digest(signed)).to_bytes();
            let digest = base16ct::lower::encode_string(&Sha256::digest(signed));
            let manifest = format!(
                r#"{{"version": "{version}", "url": "{address}/build", "sha256": "{digest}",
                    "signature": "{}", "notes": "Fixes"}}"#,
                Base64::encode_string(&signature)
            );

            thread::spawn(move || serve(&listener, manifest.as_bytes(), build));

            let (sender, news) = mpsc::channel();
            let source = Source {
                manifest_url: format!("{address}/update.json"),
                user_agent: "tests".to_owned(),
                key: signer.verifying_key().to_bytes(),
                current: Version::new(1, 0, 0),
                can_install: true,
            };

            let updater = Updater::for_local_tests(source, move || {
                let _ = sender.send(());
            });

            Self { updater, news }
        }

        /// Waits until nothing is going on anymore.
        fn settle(&mut self) -> &Stage {
            while self.updater.stage().is_busy() {
                self.news
                    .recv_timeout(Duration::from_secs(10))
                    .expect("news in time");

                self.updater.poll();
            }

            self.updater.stage()
        }
    }

    fn serve(listener: &TcpListener, manifest: &[u8], build: &[u8]) {
        for stream in listener.incoming() {
            let mut stream = stream.expect("a request");
            let mut lines = BufReader::new(stream.try_clone().expect("the same stream")).lines();
            let request = lines.next().and_then(Result::ok).unwrap_or_default();
            while lines
                .next()
                .is_some_and(|line| line.is_ok_and(|line| !line.is_empty()))
            {}

            let body = if request.contains("/build") {
                build
            } else {
                manifest
            };

            let head = format!(
                "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                body.len()
            );

            let _ = stream.write_all(&[head.as_bytes(), body].concat());
        }
    }

    #[test]
    fn a_newer_version_is_found_and_an_older_one_is_not() {
        let mut newer = Release::new("1.1.0", BUILD, BUILD);
        newer.updater.check();
        assert!(matches!(newer.settle(), Stage::Available));
        let notes = newer.updater.manifest().map(|manifest| &*manifest.notes);
        assert_eq!(notes, Some("Fixes"));

        let mut older = Release::new("0.9.0", BUILD, BUILD);
        older.updater.check();
        assert!(matches!(older.settle(), Stage::UpToDate));
    }

    #[test]
    fn a_build_that_is_not_the_signed_one_is_not_installed() {
        let mut release = Release::new("1.1.0", b"something else", BUILD);
        release.updater.check();
        release.settle();
        release.updater.install();

        assert!(matches!(
            release.settle(),
            Stage::Failed(Error::HashMismatch | Error::SignatureRejected(_))
        ));
    }

    #[test]
    fn a_signed_file_that_is_not_a_program_is_not_installed() {
        let mut release = Release::new("1.1.0", BUILD, BUILD);
        release.updater.check();
        release.settle();
        release.updater.install();

        assert!(matches!(
            release.settle(),
            Stage::Failed(Error::NotAProgram)
        ));
    }

    #[test]
    fn nothing_is_installed_before_a_check() {
        let mut release = Release::new("1.1.0", BUILD, BUILD);
        release.updater.install();

        assert!(matches!(release.updater.stage(), Stage::Idle));
    }

    #[test]
    fn a_cancelled_download_can_be_started_again() {
        let mut release = Release::new("1.1.0", BUILD, BUILD);
        release.updater.check();
        release.settle();

        release.updater.install();
        release.updater.cancel();
        assert!(matches!(release.updater.stage(), Stage::Cancelled));

        release.updater.install();
        assert!(release.updater.stage().is_busy());
    }
}
