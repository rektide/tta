//! Select an existing desktop window, then request activation through its backend.
//!
//! ```
//! use tta_window::{WindowBackend, unique_match};
//!
//! fn focus<B: WindowBackend>(backend: &mut B, name: &str) -> Result<bool, B::Error> {
//!     let windows = backend.windows()?;
//!     let Some(window) = unique_match(&windows, name) else { return Ok(false) };
//!     backend.activate(&window.handle)?;
//!     Ok(true)
//! }
//! ```
#![forbid(unsafe_code)]

/// One observed toplevel. `active` means the actual active window, not the
/// most recently focused window on an inactive workspace.
#[derive(Debug)]
pub struct Window<H> {
    pub handle: H,
    pub title: String,
    pub app_id: String,
    pub active: bool,
}

pub trait WindowBackend {
    /// Backend-local identity, e.g. an IPC ID or a live Wayland proxy.
    type Handle;
    type Error;

    fn windows(&mut self) -> Result<Vec<Window<Self::Handle>>, Self::Error>;
    /// Request activation on the backend that supplied the handle. A successful
    /// request is not confirmation that keyboard focus changed.
    fn activate(&mut self, handle: &Self::Handle) -> Result<(), Self::Error>;
}

/// Shortest literal matching field wins; exact matches naturally rank first.
/// Ignore the active terminal (its title can be the invocation itself), and
/// never choose arbitrarily between equally good windows.
pub fn unique_match<'a, H>(windows: &'a [Window<H>], selector: &str) -> Option<&'a Window<H>> {
    if selector.is_empty() {
        return None;
    }
    let mut best = None;
    let mut shortest = usize::MAX;
    for window in windows.iter().filter(|w| !w.active) {
        let name = window.title.split_once(" - ").map_or(window.title.as_str(), |(name, _)| name);
        let Some(rank) = [name, &window.title, &window.app_id]
            .into_iter()
            .filter(|field| field.contains(selector))
            .map(|field| field.chars().count())
            .min()
        else {
            continue;
        };
        match rank.cmp(&shortest) {
            std::cmp::Ordering::Less => {
                shortest = rank;
                best = Some(window);
            }
            std::cmp::Ordering::Equal => best = None,
            std::cmp::Ordering::Greater => (),
        }
    }
    best
}
