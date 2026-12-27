//! The world drawn from its feed, by the CPU alone and the same everywhere: into video on a server, onto a canvas
//! in a browser. `timeline` is the feed laid end to end, `ground` the land painted from its seed and what grows
//! and burns on it, `scene` everything at one moment, `weather` the sky over it, `hear` what is heard from where the
//! camera is, `hud` the words for video.

pub mod frame;
pub mod ground;
pub mod hear;
#[cfg(feature = "text")]
pub mod hud;
pub mod omens;
pub mod scene;
pub mod sites;
#[cfg(feature = "text")]
pub mod text;
pub mod timeline;
pub mod weather;

pub use frame::{Frame, Picture};
pub use scene::{Art, Scene, View};
pub use timeline::Timeline;
