//! The files browser, shared by every studio and the Hub: the work Sue
//! remembers (files opened and saved lately, Sue projects, the work kept
//! while not saved) as cards with thumbnails, sorted with the shared
//! labels and favorites, searched, filtered by type and by studio.
//!
//! - [`model`]: what is listed ([`items`], [`shown`]) and the browser's
//!   state ([`ProjectsState`]).
//! - [`thumbs`]: the cards' pictures, made in the background
//!   ([`Thumbs`]), from a `.auro` file's own preview or the studio's
//!   [`Thumbnailer`] ([`crate::SueApplet::thumbnail`]).
//! - [`browser`]: the page itself, the project popup and the Data
//!   Transfers popup, drawn with the start page kit ([`crate::start`]).
//!
//! It came out of Sue Paint's start page, which draws it until the Hub's
//! Files place takes over.

#[path = "browse_files.rs"]
pub mod browser;
#[path = "model_listed_files.rs"]
pub mod model;
#[path = "make_thumbnails.rs"]
pub mod thumbs;

pub use browser::{
    Browse, Event, Spot, browse, feed, filters, project_popup, projects_ui, search,
    transfers_popup, visible,
};
pub use model::{
    ARRANGED, Item, ProjectKey, ProjectsState, Shelf, Studio, Type, View, arrange, forget, items,
    order_text, read_order, shown, texture_key,
};
pub use thumbs::{Thumb, Thumbnailer, Thumbs};
