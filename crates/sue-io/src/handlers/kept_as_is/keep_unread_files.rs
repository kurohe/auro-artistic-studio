//! Files Sue cannot decode yet, kept byte for byte. Delete this folder to remove it.

use super::*;

/// Where these handlers stand among the others: lower is asked first.
pub(crate) const ORDER: u8 = 250;

/// Adds these handlers to the registry.
pub(crate) fn register(formats: &mut FormatRegistry, _registry: &mut Option<ComponentRegistry>) {
    for format in KeptFormat::all() {
        formats.register(format);
    }
}

/// A format Sue recognizes but cannot decode yet: the bytes are kept as
/// [`Encoded`] on an entity of the right class and export unchanged.
#[derive(Clone, Copy, Debug)]
pub struct KeptFormat {
    info: FormatInfo,
    native: NativeFormat,
    class: &'static str,
}

impl KeptFormat {
    /// Every kept format.
    #[must_use]
    pub fn all() -> Vec<Self> {
        let make = |id, name, extensions, mime, category, native, class| Self {
            info: FormatInfo {
                id,
                name,
                extensions,
                mime,
                category,
            },
            native,
            class,
        };
        vec![
            make(
                "mp4",
                "MPEG-4 video",
                &["mp4", "m4v"],
                "video/mp4",
                "Video",
                NativeFormat::Mp4,
                class::VIDEO,
            ),
            make(
                "mov",
                "QuickTime movie",
                &["mov"],
                "video/quicktime",
                "Video",
                NativeFormat::QuickTime,
                class::VIDEO,
            ),
            make(
                "mkv",
                "Matroska or WebM video",
                &["mkv", "webm"],
                "video/x-matroska",
                "Video",
                NativeFormat::Matroska,
                class::VIDEO,
            ),
            make(
                "avi",
                "AVI video",
                &["avi"],
                "video/x-msvideo",
                "Video",
                NativeFormat::Avi,
                class::VIDEO,
            ),
            make(
                "pdf",
                "PDF document",
                &["pdf"],
                "application/pdf",
                "Document",
                NativeFormat::Pdf,
                class::PUBLICATION,
            ),
            make(
                "midi",
                "MIDI song",
                &["mid", "midi"],
                "audio/midi",
                "Audio",
                NativeFormat::Midi,
                "sue.melody",
            ),
            make(
                "gif",
                "GIF image",
                &["gif"],
                "image/gif",
                "Image",
                NativeFormat::Gif,
                class::IMAGE,
            ),
            make(
                "webp",
                "WebP image",
                &["webp"],
                "image/webp",
                "Image",
                NativeFormat::WebP,
                class::IMAGE,
            ),
            make(
                "tiff",
                "TIFF image",
                &["tif", "tiff"],
                "image/tiff",
                "Image",
                NativeFormat::Tiff,
                class::IMAGE,
            ),
            make(
                "bmp",
                "BMP image",
                &["bmp"],
                "image/bmp",
                "Image",
                NativeFormat::Bmp,
                class::IMAGE,
            ),
            make(
                "avif",
                "AVIF image",
                &["avif"],
                "image/avif",
                "Image",
                NativeFormat::Avif,
                class::IMAGE,
            ),
            make(
                "heif",
                "HEIF image",
                &["heic", "heif"],
                "image/heif",
                "Image",
                NativeFormat::Heif,
                class::IMAGE,
            ),
            make(
                "glb",
                "glTF binary model",
                &["glb"],
                "model/gltf-binary",
                "3D",
                NativeFormat::Glb,
                class::MODEL,
            ),
            make(
                "font",
                "Font",
                &["ttf", "otf", "woff", "woff2"],
                "font/ttf",
                "Font",
                NativeFormat::Font,
                "sue.font",
            ),
        ]
    }
}

impl FormatHandler for KeptFormat {
    fn info(&self) -> FormatInfo {
        self.info
    }

    fn sniff(&self, head: &[u8]) -> bool {
        native(head) == Some(self.native)
    }

    fn can_import(&self) -> bool {
        true
    }

    fn import(
        &self,
        bytes: &[u8],
        name: &str,
        _options: &Properties,
    ) -> Result<Bundle, FormatError> {
        Ok(Bundle::single(
            Entity::empty(name, self.class)
                .with_ext(Encoded::new(self.info.id, bytes.to_vec()))
                .with_meta(meta::FORMAT, self.info.name)
                .with_meta(meta::BYTES, bytes.len().to_string()),
        ))
    }

    fn can_export(&self, entity: &Entity) -> bool {
        entity
            .ext::<Encoded>()
            .is_some_and(|encoded| encoded.format == self.info.id)
    }

    fn export(
        &self,
        arena: &Arena,
        ids: &[EntityId],
        _options: &Properties,
    ) -> Result<Vec<u8>, FormatError> {
        let id = ids
            .first()
            .ok_or_else(|| FormatError::new("nothing to export"))?;
        let entity = arena.get_by_id(*id)?;
        entity
            .ext::<Encoded>()
            .filter(|encoded| encoded.format == self.info.id)
            .map(|encoded| encoded.bytes.to_vec())
            .ok_or_else(|| {
                FormatError::new(format!("{} has no {} data", entity.name(), self.info.name))
            })
    }
}
