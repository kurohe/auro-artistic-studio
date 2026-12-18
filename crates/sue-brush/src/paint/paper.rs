//! The paper option: a textured brush's paper and how it is laid, and the
//! one place that decides where it goes.
//!
//! A paper is laid either on each dab, before the dabs add up, or once on
//! the whole stroke. The brush's `per_dab` setting says which. Every part
//! of the engine that needs the paper asks [`PaperOption`] for the form it
//! wants; none of them repeats the test, so the toggle lives here alone.

use std::sync::Arc;

use crate::texture::{Paper, Texture, TextureSettings};

/// A stroke's paper and how it is laid, or none for a brush without paper.
#[derive(Clone, Debug, Default)]
pub struct PaperOption(Option<(Arc<Paper>, TextureSettings)>);

impl PaperOption {
    /// The option for a stroke's paper, `None` for a brush without one.
    #[must_use]
    pub fn new(paper: Option<(Arc<Paper>, TextureSettings)>) -> Self {
        Self(paper)
    }

    /// The paper laid on each dab, before the dabs add up.
    #[must_use]
    pub fn per_dab(&self) -> Option<Texture<'_>> {
        self.0
            .as_ref()
            .filter(|(_, settings)| settings.per_dab)
            .map(|(paper, settings)| Texture::new(paper, *settings))
    }

    /// The paper laid once on the whole stroke, not by dab.
    #[must_use]
    pub fn whole_stroke(&self) -> Option<Texture<'_>> {
        self.0
            .as_ref()
            .filter(|(_, settings)| !settings.per_dab)
            .map(|(paper, settings)| Texture::new(paper, *settings))
    }

    /// The per-dab paper as an owned copy, for dabs stamped on other threads.
    #[must_use]
    pub fn shared_per_dab(&self) -> Option<(Arc<Paper>, TextureSettings)> {
        self.0
            .as_ref()
            .filter(|(_, settings)| settings.per_dab)
            .cloned()
    }
}
