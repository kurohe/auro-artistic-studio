//! # sue-model: the shared data models
//!
//! The kernel ([`sue_core`]) stores entities, relations and buffers. This
//! crate defines the data shapes that many features share, as extension
//! components any feature can read and write:
//!
//! | Model | Shared by |
//! | --- | --- |
//! | [`TextMarks`] | word processing, notes, markdown, novels, LaTeX, layout |
//! | [`manuscript`] | novels, scripts, theses, manuals, e-books, outlines |
//! | [`changes`] | tracked changes in any text: who inserted and deleted what |
//! | [`comments`] | comments and replies on any text |
//! | [`contents`] | tables of contents in any text, made from its headings |
//! | [`Table`] | spreadsheets, databases, CSV, schedules, bills of materials |
//! | [`Animation`] / [`Curve`] | motion graphics, 2D and 3D animation, automation, grading |
//! | [`Sequence`] / [`Notes`] | video editing, DAWs, slideshows, subtitles, singing synthesis |
//! | [`NodeGraph`] / [`NodeRegistry`] | compositing, shaders, audio patches, procedural geometry, game logic |
//! | [`Geometry`] / [`Transform`] | 3D, CAD, BIM, vector art, rigging, game levels |
//! | [`PageLayout`] | desktop publishing, books, slides, PDF pages, drawing sheets |
//! | [`picture`] / [`BlendMode`] | painting, photo editing, compositing, textures, thumbnails |
//! | [`brush`] / [`BrushPreset`] | every studio that paints: brushes, brush sets, stored strokes |
//! | [`Encoded`] | any file Sue cannot decode yet, kept byte for byte |
//! | [`Foreign`] | what a foreign format holds that Sue does not map, kept for the way back |
//!
//! Features that need something new add their own component type the same
//! way (see `HUMANZ.md` §8), and register it with [`register`].

mod blend;
pub mod brush;
pub mod changes;
pub mod comments;
pub mod contents;
mod curve;
mod encoded;
pub mod foreign;
mod geometry;
mod graph;
mod layout;
pub mod manuscript;
pub mod picture;
mod sequence;
mod table;
mod text;

pub use blend::BlendMode;
pub use brush::BrushPreset;
pub use curve::{Animation, Curve, Interpolation, Key, Response};
pub use encoded::Encoded;
pub use foreign::Foreign;
pub use geometry::{AttributeData, Domain, Geometry, Prim, PrimKind, Transform};
pub use graph::{GraphEdit, GraphOp, Link, Node, NodeGraph, NodeKey, NodeRegistry, NodeType, Port};
pub use layout::{
    FIELDS, Frame, PAGE_SIZES, Page, PageFields, PageLayout, Rect, Running, RunningPiece,
    page_size, points, running_pieces,
};
pub use sequence::{Clip, Marker, Note, Notes, Sequence, SequenceEdit, Track, Transition};
pub use table::{
    Axis, Cell, Column, HEADER_ROWS, Reshape, SetCell, TEXT_TABLE, Table, WIDTHS, column_name,
    column_shares, parse_a1, text_table,
};
pub use text::{
    CharFormat, LINE_BREAK, Mark, OBJECT, PARAGRAPH_KINDS, TextMarks, char_format,
    ensure_final_newline, is_paragraph_kind, kind as mark_kind, marks_by_paragraph, paragraph_at,
    paragraphs, points_of, rgb_of, runs, word_count,
};

use sue_core::ComponentRegistry;

/// Well-known entity classes, so features agree on what an entity is.
pub mod class {
    /// A folder or collection of entities (children by `sue.child`).
    pub const FOLDER: &str = "sue.folder";
    /// A rich text document (`StringBuffer` plus [`crate::TextMarks`]).
    pub const DOCUMENT: &str = "sue.document";
    /// A plain note.
    pub const NOTE: &str = "sue.note";
    /// Source code.
    pub const CODE: &str = "sue.code";
    /// A spreadsheet or database ([`crate::Table`]).
    pub const SHEET: &str = "sue.sheet";
    /// A raster image, or a layered picture (see [`crate::picture`]).
    pub const IMAGE: &str = "sue.image";
    /// A raster layer of a picture.
    pub const LAYER: &str = "sue.layer";
    /// A paper layer: one color under a picture's other layers.
    pub const PAPER: &str = "sue.layer.paper";
    /// Audio.
    pub const AUDIO: &str = "sue.audio";
    /// Video (a linked source decoded on demand).
    pub const VIDEO: &str = "sue.video";
    /// A 3D model or CAD part ([`crate::Geometry`]).
    pub const MODEL: &str = "sue.model";
    /// A scene: placed children with [`crate::Transform`]s.
    pub const SCENE: &str = "sue.scene";
    /// A laid-out publication ([`crate::PageLayout`]).
    pub const PUBLICATION: &str = "sue.publication";
    /// A slideshow ([`crate::PageLayout`] with slide-sized pages).
    pub const SLIDES: &str = "sue.slides";
    /// A long piece of writing: a binder of folders and documents (see
    /// [`crate::manuscript`]).
    pub const MANUSCRIPT: &str = "sue.manuscript";
    /// A brush ([`crate::BrushPreset`]); a brush set is a folder of them.
    pub const BRUSH: &str = "sue.brush";
}

/// Registers every model component type.
pub fn register(registry: &mut ComponentRegistry) {
    registry
        .register::<TextMarks>()
        .register::<Table>()
        .register::<Animation>()
        .register::<Sequence>()
        .register::<Notes>()
        .register::<NodeGraph>()
        .register::<Geometry>()
        .register::<Transform>()
        .register::<PageLayout>()
        .register::<Encoded>();
    registry.register::<BrushPreset>();
    registry.register::<Foreign>();
}

/// A registry with every model component type.
#[must_use]
pub fn registry() -> ComponentRegistry {
    let mut registry = ComponentRegistry::new();
    register(&mut registry);
    registry
}

#[cfg(test)]
mod tests {
    use super::*;
    use sue_core::{Arena, CHILD, Entity, Relation, StringBuffer, SueFile, Time, Value};

}
