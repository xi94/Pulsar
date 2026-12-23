//! The work on an update, on a thread of its own.

use std::fmt;
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicU8, Ordering};
use std::sync::mpsc::{self, Receiver, Sender};
use std::thread;
use std::time::Duration;

use http_client::{Cancel, Client, Progress};

use crate::error::{Error, Result};
use crate::release::{Manifest, Offer};
use crate::{Source, install};

const MANIFEST_LIMIT: usize = 64 * 1024;
const BUILD_LIMIT: usize = 64 * 1024 * 1024;

/// Long enough for the largest build over a slow connection.
const DOWNLOAD_PATIENCE: Duration = Duration::from_mins(30);

/// Something that happened to an update.
#[derive(Debug)]
pub(crate) enum News {
    Checked(Result<(Manifest, Offer)>),
    Received(Progress),
    Verifying,
    Installing,
    Installed(Result<PathBuf>),
}

/// Tells the app that there is news.
#[derive(Clone)]
pub(crate) struct Wake(Arc<dyn Fn() + Send + Sync>);

impl Wake {
    pub(crate) fn new(wake: impl Fn() + Send + Sync + 'static) -> Self {
        Self(Arc::new(wake))
    }
}

impl fmt::Debug for Wake {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("Wake")
    }
}

/// Settles whether an update is cancelled or installed. Whichever comes first rules out the other.
#[derive(Debug, Clone, Default)]
struct Decision(Arc<AtomicU8>);

impl Decision {
    const OPEN: u8 = 0;
    const CANCELLED: u8 = 1;
    const INSTALLING: u8 = 2;

    fn cancel(&self) -> bool {
        self.decide(Self::CANCELLED)
    }

    fn install(&self) -> bool {
        self.decide(Self::INSTALLING)
    }

    fn decide(&self, choice: u8) -> bool {
        self.0
            .compare_exchange(Self::OPEN, choice, Ordering::AcqRel, Ordering::Acquire)
            .is_ok()
    }
}

/// Work that is going on. Dropping it cancels a download.
#[derive(Debug)]
pub(crate) struct Job {
    news: Receiver<News>,
    download: Cancel,
    decision: Decision,
}

/// What the thread tells the app through.
struct Reporter {
    news: Sender<News>,
    wake: Wake,
}

impl Reporter {
    fn tell(&self, news: News) {
        // Nobody listens anymore once the update was cancelled or the app has closed.
        if self.news.send(news).is_ok() {
            (self.wake.0)();
        }
    }
}

impl Job {
    pub(crate) fn check(client: &Client, source: &Source, wake: &Wake) -> Result<Self> {
        let client = client.clone();
        let source = source.clone();

        Self::start(wake, move |reporter, _, _| {
            reporter.tell(News::Checked(find_release(&client, &source)));
        })
    }

    pub(crate) fn install(
        client: &Client,
        source: &Source,
        manifest: &Manifest,
        wake: &Wake,
    ) -> Result<Self> {
        let client = client.clone();
        let source = source.clone();
        let manifest = manifest.clone();

        Self::start(wake, move |reporter, cancel, decision| {
            match download(&client, &source, &manifest, reporter, cancel) {
                Ok(build) => {
                    // From here on it is too late to cancel.
                    if decision.install() {
                        reporter.tell(News::Installing);
                        let installed = install::install(&build, source.current);
                        reporter.tell(News::Installed(installed));
                    }
                }
                Err(error) => reporter.tell(News::Installed(Err(error))),
            }
        })
    }

    fn start(
        wake: &Wake,
        work: impl FnOnce(&Reporter, &Cancel, &Decision) + Send + 'static,
    ) -> Result<Self> {
        let (sender, news) = mpsc::channel();
        let job = Self {
            news,
            download: Cancel::new(),
            decision: Decision::default(),
        };

        let reporter = Reporter {
            news: sender,
            wake: wake.clone(),
        };

        let download = job.download.clone();
        let decision = job.decision.clone();
        thread::Builder::new()
            .name("updater".to_owned())
            .spawn(move || work(&reporter, &download, &decision))
            .map_err(Error::Thread)?;

        Ok(job)
    }

    /// Stops the work. Returns whether it was still possible.
    pub(crate) fn cancel(&self) -> bool {
        self.download.cancel();
        self.decision.cancel()
    }

    /// Takes everything that has happened.
    pub(crate) fn news(&self) -> Vec<News> {
        self.news.try_iter().collect()
    }
}

impl Drop for Job {
    fn drop(&mut self) {
        self.cancel();
    }
}

fn find_release(client: &Client, source: &Source) -> Result<(Manifest, Offer)> {
    let answer = client
        .get(&source.manifest_url)
        .limit(MANIFEST_LIMIT)
        .send()?;

    let manifest = Manifest::parse(&answer)?;
    let offer = manifest.offer(source.current, source.can_install)?;

    Ok((manifest, offer))
}

fn download(
    client: &Client,
    source: &Source,
    manifest: &Manifest,
    reporter: &Reporter,
    cancel: &Cancel,
) -> Result<Vec<u8>> {
    let build = client
        .get(&manifest.url)
        .limit(BUILD_LIMIT)
        .patience(DOWNLOAD_PATIENCE)
        .download(cancel, |progress| reporter.tell(News::Received(progress)))?;

    reporter.tell(News::Verifying);
    manifest.verify(&build, &source.key)?;

    Ok(build)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_update_is_either_cancelled_or_installed() {
        let cancelled = Decision::default();
        assert!(cancelled.cancel());
        assert!(!cancelled.install());

        let installed = Decision::default();
        assert!(installed.install());
        assert!(!installed.cancel());
    }
}
