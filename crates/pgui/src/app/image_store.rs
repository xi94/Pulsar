//! Pictures that load in the background.

use std::borrow::Cow;
use std::cell::RefCell;
use std::collections::HashMap;
use std::error::Error as StdError;
use std::fmt::{self, Debug};
use std::hash::Hash;
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Instant;

use super::playhead::Playhead;
use crate::app::AppContext;
use crate::ui::Context;
use crate::{ImageData, MovingImage, Texture, Waker};

/// Enough to load a page of pictures quickly without taking every core from the rest of the app.
const WORKER_COUNT: usize = 3;

/// Anything that can go wrong in an application's read function.
type ReadError = Box<dyn StdError + Send + Sync>;

/// The result of an application's read function.
pub type ImageResult = Result<ImageSource, ReadError>;

/// A picture for an [`ImageStore`].
#[derive(Debug, Clone)]
pub enum ImageSource {
    /// The bytes of a PNG, JPEG, WebP or GIF file. Only the first picture of a GIF shows.
    Encoded(Cow<'static, [u8]>),

    /// A picture the application decoded or changed itself.
    Decoded(ImageData),

    /// A picture that moves for as long as it is on screen.
    Moving(MovingImage),
}

impl From<&'static [u8]> for ImageSource {
    fn from(bytes: &'static [u8]) -> Self {
        Self::Encoded(bytes.into())
    }
}

impl<const N: usize> From<&'static [u8; N]> for ImageSource {
    fn from(bytes: &'static [u8; N]) -> Self {
        Self::Encoded(bytes.as_slice().into())
    }
}

impl From<Vec<u8>> for ImageSource {
    fn from(bytes: Vec<u8>) -> Self {
        Self::Encoded(bytes.into())
    }
}

impl From<ImageData> for ImageSource {
    fn from(image: ImageData) -> Self {
        Self::Decoded(image)
    }
}

impl From<MovingImage> for ImageSource {
    fn from(image: MovingImage) -> Self {
        Self::Moving(image)
    }
}

/// Pictures by a key of the application's choice, read and decoded on background threads.
///
/// Ask for a picture whenever you want to draw it. The first request starts loading it, and until
/// it is ready [`ImageStore::get`] returns `None`. The window redraws by itself once it is there.
///
/// Pictures that move are played while they are drawn, and wait where they are when they are not.
/// They stand still while the [animations](crate::Style::motion) are switched off.
///
/// ```no_run
/// use pgui::prelude::*;
/// use pgui::ImageStore;
///
/// #[derive(Debug, Clone, PartialEq, Eq, Hash)]
/// enum Picture {
///     Logo,
///     Photo(std::path::PathBuf),
/// }
///
/// struct Gallery {
///     pictures: ImageStore<Picture>,
/// }
///
/// impl Gallery {
///     fn new(app: &AppContext<'_>) -> Self {
///         let pictures = ImageStore::new(app.waker(), |picture| match picture {
///             Picture::Logo => Ok(include_bytes!("../../assets/icons/account.png").into()),
///             Picture::Photo(path) => Ok(std::fs::read(path)?.into()),
///         });
///
///         Self { pictures }
///     }
/// }
///
/// impl App for Gallery {
///     fn ui(&mut self, ui: &mut Ui<'_>, app: &mut AppContext<'_>) {
///         self.pictures.update(ui.ctx(), app);
///
///         if let Some(logo) = self.pictures.get(&Picture::Logo) {
///             ui.image(logo, Vec2::new(64.0, 64.0));
///         }
///     }
/// }
/// ```
pub struct ImageStore<K> {
    images: RefCell<HashMap<K, Slot>>,
    requests: Sender<K>,
    finished: Receiver<(K, Option<Loaded>)>,
    waker: Waker,
}

/// A picture as loaded by a background thread.
enum Loaded {
    Still(ImageData),
    Moving(MovingImage),
}

#[derive(Debug)]
enum Slot {
    Loading,
    Ready(Texture),
    Moving(Player),

    /// Kept so that a broken picture is reported once and not read again on every frame.
    Unusable,
}

/// A moving picture and where it is.
#[derive(Debug)]
struct Player {
    image: MovingImage,
    texture: Texture,
    playhead: Playhead,
}

impl Player {
    /// The texture to draw. Returns whether an update has to follow for the picture to move.
    fn ask(&mut self) -> (Texture, bool) {
        (self.texture, self.playhead.draw())
    }

    /// Shows the frame that is due at `now`, and asks for an update when the next one is.
    fn advance(&mut self, now: Instant, ctx: &Context, app: &mut AppContext<'_>) {
        let before = self.playhead.frame();
        let is_animated = ctx.style().motion.enabled;

        if let Some(wait) = self.playhead.advance(&self.image, now, is_animated) {
            ctx.request_repaint_after(wait);
        }

        let frame = self.playhead.frame();
        if frame != before {
            app.replace_image(self.texture, &self.image.frames()[frame].image);
        }
    }
}

impl<K> Debug for ImageStore<K> {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("ImageStore")
            .field("images", &self.images.borrow().len())
            .finish_non_exhaustive()
    }
}

impl<K> ImageStore<K>
where
    K: Debug + Clone + Eq + Hash + Send + 'static,
{
    /// A store that gets its pictures from `read`, which runs on a background thread.
    pub fn new(waker: Waker, read: impl Fn(&K) -> ImageResult + Send + Sync + 'static) -> Self {
        let (requests, waiting) = mpsc::channel();
        let (sender, finished) = mpsc::channel();

        let worker = Arc::new(Worker {
            waiting: Mutex::new(waiting),
            read,
        });

        for number in 0..WORKER_COUNT {
            let worker = Arc::clone(&worker);
            let waker = waker.clone();
            let sender = sender.clone();

            let spawned = std::thread::Builder::new()
                .name(format!("pgui-images-{number}"))
                .spawn(move || worker.run(&sender, &waker));

            if let Err(error) = spawned {
                tracing::error!(
                    error = &error as &dyn StdError,
                    "could not start a thread that loads images"
                );
            }
        }

        Self {
            images: RefCell::default(),
            requests,
            finished,
            waker,
        }
    }

    /// The picture, if it has loaded. Asking for one that has not starts loading it.
    pub fn get(&self, key: &K) -> Option<Texture> {
        let mut images = self.images.borrow_mut();

        match images.get_mut(key) {
            Some(Slot::Ready(texture)) => Some(*texture),
            Some(Slot::Moving(player)) => {
                let (texture, needs_update) = player.ask();
                if needs_update {
                    self.waker.wake();
                }

                Some(texture)
            }
            Some(Slot::Loading | Slot::Unusable) => None,
            None => {
                let is_requested = self.requests.send(key.clone()).is_ok();
                let slot = if is_requested {
                    Slot::Loading
                } else {
                    Slot::Unusable
                };

                images.insert(key.clone(), slot);

                None
            }
        }
    }

    /// Hands the pictures that finished loading to the GPU, and moves on those that move. Call it
    /// at the start of every frame.
    pub fn update(&mut self, ctx: &Context, app: &mut AppContext<'_>) {
        self.upload_finished(app);

        let now = Instant::now();
        for slot in self.images.get_mut().values_mut() {
            if let Slot::Moving(player) = slot {
                player.advance(now, ctx, app);
            }
        }
    }

    fn upload_finished(&mut self, app: &mut AppContext<'_>) {
        let images = self.images.get_mut();

        for (key, image) in self.finished.try_iter() {
            // It may have been forgotten while it was loading.
            if !matches!(images.get(&key), Some(Slot::Loading)) {
                continue;
            }

            let slot = image
                .and_then(|image| match image.upload(app) {
                    Ok(slot) => Some(slot),
                    Err(error) => {
                        tracing::warn!(
                            image = ?key,
                            error = &error as &dyn StdError,
                            "could not hand an image to the GPU"
                        );

                        None
                    }
                })
                .unwrap_or(Slot::Unusable);

            images.insert(key, slot);
        }
    }

    /// Drops one picture, so the next request reads it again. For files that changed.
    pub fn forget(&mut self, key: &K, app: &mut AppContext<'_>) {
        match self.images.get_mut().remove(key) {
            Some(Slot::Ready(texture) | Slot::Moving(Player { texture, .. })) => {
                app.free_texture(texture);
            }
            Some(Slot::Loading | Slot::Unusable) | None => {}
        }
    }

    /// Lets every picture that could not be loaded be tried again, such as after a download.
    pub fn retry_failed(&mut self) {
        self.images
            .get_mut()
            .retain(|_, slot| !matches!(slot, Slot::Unusable));
    }

    /// Starts over after the GPU was lost and took every texture with it. Call it from
    /// [`App::on_graphics_restored`](crate::App::on_graphics_restored).
    pub fn reload(&mut self) {
        self.images
            .get_mut()
            .retain(|_, slot| matches!(slot, Slot::Loading));
    }
}

impl Loaded {
    fn upload(self, app: &mut AppContext<'_>) -> crate::Result<Slot> {
        match self {
            Self::Still(image) => Ok(Slot::Ready(app.load_image(&image)?)),
            Self::Moving(image) => Ok(Slot::Moving(Player {
                texture: app.load_image(&image.frames()[0].image)?,
                image,
                playhead: Playhead::new(Instant::now()),
            })),
        }
    }
}

struct Worker<K, F> {
    waiting: Mutex<Receiver<K>>,
    read: F,
}

impl<K, F> Worker<K, F>
where
    K: Debug,
    F: Fn(&K) -> ImageResult,
{
    /// Loads pictures until the store is dropped.
    fn run(&self, finished: &Sender<(K, Option<Loaded>)>, waker: &Waker) {
        while let Some(key) = self.next() {
            let image = self
                .load(&key)
                .inspect_err(|error| {
                    tracing::warn!(image = ?key, error = &**error, "could not load an image");
                })
                .ok();

            if finished.send((key, image)).is_err() {
                return;
            }

            waker.wake();
        }
    }

    fn next(&self) -> Option<K> {
        let waiting = self.waiting.lock().unwrap_or_else(PoisonError::into_inner);
        waiting.recv().ok()
    }

    fn load(&self, key: &K) -> Result<Loaded, ReadError> {
        Ok(match (self.read)(key)? {
            ImageSource::Encoded(bytes) => Loaded::Still(ImageData::decode(&bytes)?),
            ImageSource::Decoded(image) => Loaded::Still(image),
            ImageSource::Moving(image) => Loaded::Moving(image),
        })
    }
}
