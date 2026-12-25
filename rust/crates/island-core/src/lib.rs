//! What the world, its pictures and its viewers all share: the land, which has no end and is the same on every
//! machine from its seed; the kinds of animals; and the feed a server sends for viewers to draw.

pub mod feed;
pub mod kinds;
pub mod land;
pub mod mark;
pub mod names;
pub mod noise;
pub mod rng;
pub mod site;

pub use glam::Vec2;
pub use kinds::Kind;
pub use land::{Ground, Hex, Land, Sector, CELL, HEX, HEX_INNER, SECTOR, SECTOR_CELLS};
pub use mark::Mark;
pub use rng::Rng;
pub use site::Sort;
