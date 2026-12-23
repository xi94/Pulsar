//! Which windows wait for the display.

use std::collections::HashSet;

use crate::render::backend::SurfaceId;

/// Has one window at a time wait for the display, however many are drawn.
///
/// All windows are drawn on one thread. If each of them waited for the display's next refresh in
/// turn, two windows would only get half as many frames each.
#[derive(Debug, Default)]
pub(super) struct Pacing {
    /// The windows whose next frame comes after another window has waited already.
    spared: HashSet<SurfaceId>,
}

impl Pacing {
    /// Whether the next frame of `surface` has to wait.
    pub(super) fn has_to_wait(&self, surface: SurfaceId) -> bool {
        !self.spared.contains(&surface)
    }

    /// Notes that a frame of `surface` is on its way, and whether it `waited`. `open` are all
    /// windows there are.
    pub(super) fn presented(
        &mut self,
        surface: SurfaceId,
        waited: bool,
        open: impl IntoIterator<Item = SurfaceId>,
    ) {
        if waited {
            self.spared = open.into_iter().collect();
        }

        self.spared.remove(&surface);
    }

    /// Forgets a window that closes.
    pub(super) fn forget(&mut self, surface: SurfaceId) {
        self.spared.remove(&surface);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const MENU: SurfaceId = SurfaceId(1);
    const OPEN: [SurfaceId; 2] = [SurfaceId::MAIN, MENU];

    /// Presents a frame of each window in `order`, and returns which of them waited.
    fn waits_of(order: &[SurfaceId]) -> Vec<bool> {
        let mut pacing = Pacing::default();

        order
            .iter()
            .map(|&surface| {
                let waits = pacing.has_to_wait(surface);
                pacing.presented(surface, waits, OPEN);
                waits
            })
            .collect()
    }

    #[test]
    fn a_window_on_its_own_waits_every_time() {
        assert_eq!(waits_of(&[MENU; 3]), [true; 3]);
    }

    #[test]
    fn two_windows_wait_once_between_them() {
        let main = SurfaceId::MAIN;

        assert_eq!(
            waits_of(&[main, MENU, main, MENU, main, MENU]),
            [true, false, true, false, true, false]
        );
    }

    #[test]
    fn a_window_that_draws_more_often_still_waits() {
        let main = SurfaceId::MAIN;

        assert_eq!(
            waits_of(&[main, MENU, MENU, main, main]),
            [true, false, true, false, true]
        );
    }
}
