//! Which blend modes a layer offers, which of them shows as picked, and
//! what a pick gives. The modes themselves are the caller's: this crate
//! stands on no Sue crate.

/// A list of blend modes with one of them picked.
#[derive(Debug)]
pub struct BlendChoice<'a, M> {
    /// The modes listed, in menu order.
    pub modes: &'a [M],
    /// The place of the picked one, which a dropdown changes.
    pub chosen: usize,
}

impl<'a, M: Copy + PartialEq> BlendChoice<'a, M> {
    /// `modes` with `current` picked; the first one when there is none or
    /// it is not listed.
    pub fn new(modes: &'a [M], current: Option<M>) -> Self {
        let chosen = current
            .and_then(|current| modes.iter().position(|mode| *mode == current))
            .unwrap_or(0);
        Self { modes, chosen }
    }

    /// A layer's choice: a folder lists `folder_modes`, any other layer
    /// `layer_modes`.
    pub fn for_layer(
        folder: bool,
        layer_modes: &'a [M],
        folder_modes: &'a [M],
        current: Option<M>,
    ) -> Self {
        Self::new(if folder { folder_modes } else { layer_modes }, current)
    }

    /// The mode picked.
    pub fn picked(&self) -> Option<M> {
        self.modes.get(self.chosen).copied()
    }
}
