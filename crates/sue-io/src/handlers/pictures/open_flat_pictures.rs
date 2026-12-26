//! Flat pictures: JPEG XL, PNG, JPEG, ICO, PPM, and (open only) BMP, GIF,
//! TIFF and WebP. Delete this folder to remove it.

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
    formats.register(PictureFileFormat::bmp());
    formats.register(PictureFileFormat::gif());
    formats.register(PictureFileFormat::tiff());
    formats.register(PictureFileFormat::webp());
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
        Ok(picture_bundle(name, decoded.tile))
    }

    fn can_export(&self, layer: &Layer) -> bool {
        pixels(layer).is_some()
    }

    fn export(
        &self,
        document: &Document,
        ids: &[EntityId],
        _options: &Properties,
    ) -> Result<Vec<u8>, FormatError> {
        encode_png(raster_of(document, ids)?).map_err(FormatError::new)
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
        Ok(picture_bundle(name, decoded.tile))
    }

    fn can_export(&self, layer: &Layer) -> bool {
        has_8bit_raster(layer)
    }

    fn export(
        &self,
        document: &Document,
        ids: &[EntityId],
        options: &Properties,
    ) -> Result<Vec<u8>, FormatError> {
        let quality = options.f64("quality").unwrap_or(90.0).clamp(1.0, 100.0) as u8;
        encode_jpeg(raster_of(document, ids)?, quality).map_err(FormatError::new)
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
        Ok(picture_bundle(name, decoded.tile))
    }

    fn can_export(&self, layer: &Layer) -> bool {
        has_8bit_raster(layer)
    }

    fn export(
        &self,
        document: &Document,
        ids: &[EntityId],
        options: &Properties,
    ) -> Result<Vec<u8>, FormatError> {
        let effort = options.f64("effort").unwrap_or(4.0).clamp(1.0, 9.0) as u8;
        NativeJxlPipeline
            .encode_layers(&[raster_of(document, ids)?], effort)
            .map_err(|error| FormatError::new(error.to_string()))
    }

    fn options(&self) -> Vec<PropertyDef> {
        vec![PropertyDef::new("effort", "Effort", 4).range(1.0, 9.0)]
    }
}

/// Pictures the shared picture codec reads into pixels. It also writes
/// Windows icons and Netpbm pixmaps.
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

impl PictureFileFormat {
    fn open_only(
        id: &'static str,
        name: &'static str,
        extensions: &'static [&'static str],
        mime: &'static str,
        format: PictureFormat,
    ) -> Self {
        Self {
            info: FormatInfo {
                id,
                name,
                extensions,
                mime,
                category: "Image",
            },
            format,
        }
    }

    /// Windows bitmaps.
    #[must_use]
    pub fn bmp() -> Self {
        Self::open_only("bmp", "BMP image", &["bmp", "dib"], "image/bmp", PictureFormat::Bmp)
    }

    /// GIF pictures (the first frame).
    #[must_use]
    pub fn gif() -> Self {
        Self::open_only("gif", "GIF image", &["gif"], "image/gif", PictureFormat::Gif)
    }

    /// TIFF pictures.
    #[must_use]
    pub fn tiff() -> Self {
        Self::open_only("tiff", "TIFF image", &["tif", "tiff"], "image/tiff", PictureFormat::Tiff)
    }

    /// WebP pictures.
    #[must_use]
    pub fn webp() -> Self {
        Self::open_only("webp", "WebP image", &["webp"], "image/webp", PictureFormat::WebP)
    }

    fn writes(&self) -> bool {
        matches!(self.format, PictureFormat::Ico | PictureFormat::Pnm)
    }
}

impl FormatHandler for PictureFileFormat {
    fn info(&self) -> FormatInfo {
        self.info
    }

    /// A pixmap starts with two characters of plain text, so only its file
    /// extension tells. The others are known by their first bytes.
    fn sniff(&self, head: &[u8]) -> bool {
        let wanted = match self.format {
            PictureFormat::Bmp => NativeFormat::Bmp,
            PictureFormat::Gif => NativeFormat::Gif,
            PictureFormat::Ico => NativeFormat::Ico,
            PictureFormat::Tiff => NativeFormat::Tiff,
            PictureFormat::WebP => NativeFormat::WebP,
            _ => return false,
        };
        native(head) == Some(wanted)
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
        Ok(picture_bundle(name, tile))
    }

    fn can_export(&self, layer: &Layer) -> bool {
        self.writes() && has_8bit_raster(layer)
    }

    fn export(
        &self,
        document: &Document,
        ids: &[EntityId],
        _options: &Properties,
    ) -> Result<Vec<u8>, FormatError> {
        if !self.writes() {
            return Err(FormatError::new(format!(
                "{} files cannot be written yet",
                self.info.name
            )));
        }
        let options = PictureOptions::default();
        let extension = self.format.extension();
        let fitted = transform_picture(raster_of(document, ids)?, &options, extension)
            .map_err(FormatError::new)?;
        write_picture(&fitted, extension, &options).map_err(FormatError::new)
    }
}
