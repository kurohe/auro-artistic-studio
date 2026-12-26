//! File formats and bundles. Every importer turns bytes into a [`Bundle`]
//! of layers and every exporter turns layers back into bytes, through one
//! [`FormatRegistry`].

use std::fmt;

use crate::codec::CodecError;
use crate::{
    CoreError, Document, EntityId, Layer, Properties, PropertyDef, ReversibleTransaction, TxnError,
};

/// Layers outside any document.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Bundle {
    /// The layers, bottom first.
    pub layers: Vec<Layer>,
}

/// Puts a bundle on top of a document as one undo step.
#[derive(Debug)]
pub struct InsertBundle {
    label: String,
    pending: Vec<Layer>,
    ids: Vec<EntityId>,
}

impl InsertBundle {
    /// Inserts `bundle`.
    pub fn new(label: impl Into<String>, bundle: Bundle) -> Self {
        Self {
            label: label.into(),
            ids: bundle.layers.iter().map(|layer| layer.id).collect(),
            pending: bundle.layers,
        }
    }

    /// The ids of the inserted layers.
    #[must_use]
    pub fn ids(&self) -> &[EntityId] {
        &self.ids
    }
}

impl ReversibleTransaction<Document> for InsertBundle {
    fn label(&self) -> String {
        self.label.clone()
    }

    fn apply(&mut self, document: &mut Document) -> Result<(), TxnError> {
        if let Some(id) = self.ids.iter().find(|id| document.layer(**id).is_some()) {
            return Err(CoreError::DuplicateId(*id).into());
        }
        document.layers.append(&mut self.pending);
        Ok(())
    }

    fn revert(&mut self, document: &mut Document) -> Result<(), TxnError> {
        for id in &self.ids {
            self.pending
                .push(document.remove(*id).ok_or(CoreError::UnknownId(*id))?);
        }
        Ok(())
    }
}

/// Why a file could not be read or written.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FormatError {
    /// A message for the user.
    pub message: String,
}

impl FormatError {
    /// An error with `message`.
    pub fn new(message: impl Into<String>) -> Self {
        Self {
            message: message.into(),
        }
    }
}

impl fmt::Display for FormatError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.message)
    }
}

impl std::error::Error for FormatError {}

impl From<CodecError> for FormatError {
    fn from(error: CodecError) -> Self {
        Self::new(error.to_string())
    }
}

impl From<CoreError> for FormatError {
    fn from(error: CoreError) -> Self {
        Self::new(error.to_string())
    }
}

/// What a format is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FormatInfo {
    /// Unique id, e.g. `png`; export presets target `export.<id>`.
    pub id: &'static str,
    /// Name for the UI, e.g. `PNG image`.
    pub name: &'static str,
    /// File extensions, lowercase, without the dot.
    pub extensions: &'static [&'static str],
    /// MIME type.
    pub mime: &'static str,
    /// Group for pickers, e.g. `Image`.
    pub category: &'static str,
}

/// Reads and writes one file format.
pub trait FormatHandler: Send + Sync {
    /// What it is.
    fn info(&self) -> FormatInfo;

    /// `true` if `head` (the first bytes of a file) looks like this format.
    fn sniff(&self, _head: &[u8]) -> bool {
        false
    }

    /// `true` if it can read files.
    fn can_import(&self) -> bool {
        false
    }

    /// Reads a file named `name`.
    ///
    /// # Errors
    /// Why the bytes could not be read.
    fn import(
        &self,
        _bytes: &[u8],
        _name: &str,
        _options: &Properties,
    ) -> Result<Bundle, FormatError> {
        Err(FormatError::new(format!(
            "{} files cannot be opened yet",
            self.info().name
        )))
    }

    /// `true` if it can write `layer`.
    fn can_export(&self, _layer: &Layer) -> bool {
        false
    }

    /// Writes the layers `ids`.
    ///
    /// # Errors
    /// Why the layers could not be written.
    fn export(
        &self,
        _document: &Document,
        _ids: &[EntityId],
        _options: &Properties,
    ) -> Result<Vec<u8>, FormatError> {
        Err(FormatError::new(format!(
            "{} files cannot be written yet",
            self.info().name
        )))
    }

    /// Import and export options (quality, sample rate, page size), so
    /// presets and dialogs work for every format alike.
    fn options(&self) -> Vec<PropertyDef> {
        Vec::new()
    }
}

/// Every format this build reads or writes.
#[derive(Default)]
pub struct FormatRegistry {
    handlers: Vec<Box<dyn FormatHandler>>,
}

impl fmt::Debug for FormatRegistry {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_list()
            .entries(self.handlers.iter().map(|handler| handler.info().id))
            .finish()
    }
}

fn extension_of(name: &str) -> Option<String> {
    let file = name.rsplit(['/', '\\']).next().unwrap_or(name);
    let (_, extension) = file.rsplit_once('.')?;
    Some(extension.to_ascii_lowercase())
}

impl FormatRegistry {
    /// An empty registry.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Registers a handler, replacing one with the same id.
    pub fn register(&mut self, handler: impl FormatHandler + 'static) {
        let id = handler.info().id;
        self.handlers.retain(|old| old.info().id != id);
        self.handlers.push(Box::new(handler));
    }

    /// The handler with `id`.
    #[must_use]
    pub fn get(&self, id: &str) -> Option<&dyn FormatHandler> {
        self.iter().find(|handler| handler.info().id == id)
    }

    /// Every handler, in registration order.
    pub fn iter(&self) -> impl Iterator<Item = &dyn FormatHandler> {
        self.handlers.iter().map(AsRef::as_ref)
    }

    /// The first handler for the extension of `name`.
    #[must_use]
    pub fn for_name(&self, name: &str) -> Option<&dyn FormatHandler> {
        let extension = extension_of(name)?;
        self.iter()
            .find(|handler| handler.info().extensions.contains(&extension.as_str()))
    }

    /// The handler that should read `bytes` named `name`: content first
    /// (magic bytes), then the extension.
    #[must_use]
    pub fn importer_for(&self, bytes: &[u8], name: &str) -> Option<&dyn FormatHandler> {
        let head = &bytes[..bytes.len().min(4096)];
        self.iter()
            .filter(|handler| handler.can_import())
            .find(|handler| handler.sniff(head))
            .or_else(|| self.for_name(name).filter(|handler| handler.can_import()))
    }

    /// Reads `bytes` named `name` with the right handler.
    ///
    /// # Errors
    /// No handler, or the handler's own error.
    pub fn import(
        &self,
        bytes: &[u8],
        name: &str,
        options: &Properties,
    ) -> Result<Bundle, FormatError> {
        self.importer_for(bytes, name)
            .ok_or_else(|| FormatError::new(format!("Auro Artistic Studio cannot open {name} yet")))?
            .import(bytes, name, options)
    }

}
