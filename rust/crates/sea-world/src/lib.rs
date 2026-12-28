//! The sea: creatures of many cells in real three-dimensional water, some led by players and all living by the same
//! rules. A creature's genes are a program of growth, and its shape is its physics: every cell pushes, drags, lifts or
//! weighs where it sits, and that alone says how the whole swims. Children take the genes with small changes and
//! now and then a leap, and who lives decides which are passed on.
//!
//! `Sea::step` moves everything an eighth of a second on; `wire` packs what the pages draw. The way a body sways is a
//! rule both sides know, so a page needs only its rhythm; the springs that make it soft are the page's own.

pub mod body;
pub mod chem;
pub mod deck;
pub mod deed;
pub mod doom;
pub mod draft;
pub mod evolve;
pub mod form;
pub mod heights;
pub mod kin;
pub mod lab;
pub mod land;
pub mod life;
pub mod mind;
pub mod people;
pub mod power;
pub mod rise;
pub mod sea;
pub mod shore;
pub mod silt;
pub mod skins;
pub mod space;
pub mod stars;
pub mod swim;
pub mod wire;

pub use body::{Edit, Genes, Kind, Place};
pub use sea::{Ask, Player, Sea};
pub use space::V;
