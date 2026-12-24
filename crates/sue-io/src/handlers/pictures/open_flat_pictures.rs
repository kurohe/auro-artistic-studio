//! JPEG XL, PNG, JPEG, ICO and PPM pictures. Delete this folder to remove it.

use super::*;

/// Where these handlers stand among the others: lower is asked first.
pub(crate) const ORDER: u8 = 20;

/// Adds these handlers to the registry.
pub(crate) fn register(formats: &mut FormatRegistry, _registry: &mut Option<ComponentRegistry>) {
    formats.register(JxlFormat);
    formats.register(PngFormat);
    formats.register(JpegFormat);
    formats.register(PictureFileFormat::ico());
    formats.register(PictureFileFormat::ppm());
}

/// PNG pictures.
#[derive(Clone, Copy, Debug, Default)]
pub struct PngFormat;

impl FormatHandler for PngFormat {
    fn info(&self) -> FormatInfo {
        FormatInfo {
            id: "png",
            name: "PNG image",
            extensions: &["png"],
            mime: "image/png",
            category: "Image",
        }
    }

    fn sniff(&self, head: &[u8]) -> bool {
        native(head) == Some(NativeFormat::Png)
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
        let decoded = decode_png(bytes).map_err(FormatError::new)?;
        Ok(Bundle::single(image_entity(
            name,
            decoded.tile,
            "PNG",
            bytes.len(),
        )))
    }

    fn can_export(&self, entity: &Entity) -> bool {
        entity.component(ComponentKind::RasterTile2D).is_some()
    }

    fn export(
        &self,
        arena: &Arena,
        ids: &[EntityId],
        _options: &Properties,
    ) -> Result<Vec<u8>, FormatError> {
        encode_png(raster_of(arena, ids)?).map_err(FormatError::new)
    }
}

/// JPEG pictures.
#[derive(Clone, Copy, Debug, Default)]
pub struct JpegFormat;

impl FormatHandler for JpegFormat {
    fn info(&self) -> FormatInfo {
        FormatInfo {
            id: "jpeg",
            name: "JPEG image",
            extensions: &["jpg", "jpeg", "jfif"],
            mime: "image/jpeg",
            category: "Image",
        }
    }

    fn sniff(&self, head: &[u8]) -> bool {
        native(head) == Some(NativeFormat::Jpeg)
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
        let decoded = decode_jpeg(bytes).map_err(FormatError::new)?;
        Ok(Bundle::single(image_entity(
            name,
            decoded.tile,
            "JPEG",
            bytes.len(),
        )))
    }

    fn can_export(&self, entity: &Entity) -> bool {
        has_8bit_raster(entity)
    }

    fn export(
        &self,
        arena: &Arena,
        ids: &[EntityId],
        options: &Properties,
    ) -> Result<Vec<u8>, FormatError> {
        let quality = options.f64("quality").unwrap_or(90.0).clamp(1.0, 100.0) as u8;
        encode_jpeg(raster_of(arena, ids)?, quality).map_err(FormatError::new)
    }

    fn options(&self) -> Vec<PropertyDef> {
        vec![PropertyDef::new("quality", "Quality", 90).range(1.0, 100.0)]
    }
}

/// JPEG XL pictures, Sue's own image format.
#[derive(Clone, Copy, Debug, Default)]
pub struct JxlFormat;

impl FormatHandler for JxlFormat {
    fn info(&self) -> FormatInfo {
        FormatInfo {
            id: "jxl",
            name: "JPEG XL image",
            extensions: &["jxl"],
            mime: "image/jxl",
            category: "Image",
        }
    }

    fn sniff(&self, head: &[u8]) -> bool {
        matches!(native(head), Some(NativeFormat::JpegXl { .. }))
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
        let decoded = NativeJxlPipeline
            .decode(bytes, ProgressiveTarget::Full)
            .map_err(|error| FormatError::new(error.to_string()))?;
        Ok(Bundle::single(image_entity(
            name,
            decoded.tile,
            "JPEG XL",
            bytes.len(),
        )))
    }

    fn can_export(&self, entity: &Entity) -> bool {
        has_8bit_raster(entity)
    }

    fn export(
        &self,
        arena: &Arena,
        ids: &[EntityId],
        options: &Properties,
    ) -> Result<Vec<u8>, FormatError> {
        let effort = options.f64("effort").unwrap_or(4.0).clamp(1.0, 9.0) as u8;
        NativeJxlPipeline
            .encode_layers(&[raster_of(arena, ids)?], effort)
            .map_err(|error| FormatError::new(error.to_string()))
    }

    fn options(&self) -> Vec<PropertyDef> {
        vec![PropertyDef::new("effort", "Effort", 4).range(1.0, 9.0)]
    }
}

/// Pictures the shared picture codec reads into pixels and writes from
/// them: Windows icons and Netpbm pixmaps.
#[derive(Clone, Copy, Debug)]
pub struct PictureFileFormat {
    info: FormatInfo,
    format: PictureFormat,
}

impl PictureFileFormat {
    /// Windows icons. A picture larger than 256 pixels is fitted into
    /// that size when it is written.
    #[must_use]
    pub fn ico() -> Self {
        Self {
            info: FormatInfo {
                id: "ico",
                name: "ICO image",
                extensions: &["ico"],
                mime: "image/vnd.microsoft.icon",
                category: "Image",
            },
            format: PictureFormat::Ico,
        }
    }

    /// Netpbm pixmaps. They hold no transparency, so a picture is laid
    /// over white when it is written.
    #[must_use]
    pub fn ppm() -> Self {
        Self {
            info: FormatInfo {
                id: "ppm",
                name: "PPM image",
                extensions: &["ppm", "pgm", "pbm", "pnm", "pam"],
                mime: "image/x-portable-pixmap",
                category: "Image",
            },
            format: PictureFormat::Pnm,
        }
    }
}

impl FormatHandler for PictureFileFormat {
    fn info(&self) -> FormatInfo {
        self.info
    }

    /// Icons are known by their first bytes. A pixmap starts with two
    /// characters of plain text, so only its file extension tells.
    fn sniff(&self, head: &[u8]) -> bool {
        self.format == PictureFormat::Ico && native(head) == Some(NativeFormat::Ico)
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
        let tile = decode_picture(bytes, Some(self.format)).map_err(FormatError::new)?;
        Ok(Bundle::single(image_entity(
            name,
            tile,
            self.format.name(),
            bytes.len(),
        )))
    }

    fn can_export(&self, entity: &Entity) -> bool {
        has_8bit_raster(entity)
    }

    fn export(
        &self,
        arena: &Arena,
        ids: &[EntityId],
        _options: &Properties,
    ) -> Result<Vec<u8>, FormatError> {
        let options = PictureOptions::default();
        let extension = self.format.extension();
        let fitted = transform_picture(raster_of(arena, ids)?, &options, extension)
            .map_err(FormatError::new)?;
        write_picture(&fitted, extension, &options).map_err(FormatError::new)
    }
}
