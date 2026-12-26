//! # sue-io: the codecs behind `.auropaint` work
//!
//! [`sniff_stream`] tells formats apart by content. PNG and JPEG decode with
//! `zune`, JPEG XL through [`JxlPipeline`], other pictures through the `image`
//! crate, and sound with `symphonia`.
//!
//! [`formats`] puts the picture formats behind the kernel's one
//! `FormatRegistry`: each file opens as one raster layer.

#[path = "sound/decode_and_encode_sound.rs"]
mod audio;
#[path = "brushes/read_brush_files.rs"]
pub mod brushes;
#[path = "ingest/map_unknown_bytes.rs"]
mod bytemap;
#[path = "clip/open_clip_files.rs"]
pub mod clip;
#[path = "handlers/core/build_format_registry.rs"]
mod formats;
#[path = "pictures/code_jpeg_xl.rs"]
mod jxl;
#[path = "documents/write_pdf.rs"]
pub mod pdf;
#[path = "pictures/transform_and_save_pictures.rs"]
pub mod picture_ops;
#[path = "pictures/code_other_pictures.rs"]
mod pictures;
#[path = "photoshop/read_and_write_psd.rs"]
pub mod psd;
#[path = "documents/publish_files.rs"]
pub mod publish;
#[path = "pictures/code_png_and_jpeg.rs"]
mod raster;
#[path = "ingest/sniff_by_content.rs"]
mod sniff;
#[path = "database/read_and_write_sqlite.rs"]
pub mod sqlite;
#[path = "documents/transform_text.rs"]
pub mod text_ops;
#[path = "ingest/cache_tiles.rs"]
mod tile_cache;
#[path = "pictures/decode_animation_frames.rs"]
mod animation_frames;
#[path = "archives/read_and_write_zip.rs"]
pub mod zip;

pub use audio::{
    AudioInfo, DecodedAudio, SampleDepth, SoundOptions, decode_audio, encode_aiff, encode_flac,
    encode_wav, encode_wav_as, probe_audio, transform_sound, write_sound,
};
pub use bytemap::shannon_entropy;
pub use formats::formats;
pub use jxl::{
    DC_PREVIEW_SCALE, DecodedJxl, FourCc, JXL_CODESTREAM_SIGNATURE, JXL_CONTAINER_SIGNATURE,
    JxlError, JxlImageInfo, JxlPipeline, JxlProbe, NativeJxlPipeline, ProgressiveTarget, probe_jxl,
};
pub use pictures::{
    PICTURE_SAVE_TYPES, PictureFormat, decode_picture, encode_apng, encode_as,
    encode_gif_animation, encode_gif_animation_looping, encode_gif_animation_with, encode_picture,
    encode_webp_animation,
};
pub use raster::{
    DecodedRaster, RasterInfo, decode_jpeg, decode_png, encode_jpeg, encode_png, encode_png_rgba,
};
pub use sniff::{
    BinarySignature, ByteMapHint, IngestRoute, IngestTier, NativeFormat, StructuredFormat,
    sniff_stream,
};
pub use tile_cache::{TileCache, TileCacheStats, TileKey};
pub use animation_frames::{MAX_FRAMES, decode_frames};

/// One codec compiled into this build.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CodecInfo {
    /// Format family, e.g. `JPEG XL`.
    pub format: &'static str,
    /// What Sue can do with it.
    pub abilities: &'static str,
    /// The library that does it.
    pub library: &'static str,
}

/// Every codec compiled into this build.
///
/// PLACEHOLDER: the list is not written yet, so Settings shows an empty
/// codec table.
#[must_use]
pub fn builtin_codecs() -> Vec<CodecInfo> {
    Vec::new()
}
