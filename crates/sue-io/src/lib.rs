//! # sue-io: universal sniffer and first-class JPEG XL
//!
//! [`sniff_stream`] routes any byte stream by content alone to one of three
//! tiers: native media decoders, structured AST parsers, or the interactive
//! hex / byte-map fallback. [`ingest_bytes`] turns the routed bytes into an
//! arena entity. [`JxlPipeline`] is the JPEG XL interface; [`NativeJxlPipeline`]
//! decodes with `jxl-oxide`, rebuilds recompressed JPEGs bit for bit, and
//! encodes losslessly with `zune-jpegxl`. PNG and JPEG decode with `zune`,
//! audio (MP3, FLAC, WAV, Ogg Vorbis, AAC) with `symphonia`; [`encode_png`]
//! and [`encode_wav`] write pictures and sound out. [`TileCache`] keeps
//! encoded tiles under a byte budget, and [`byte_map_tile`] turns raw bytes
//! into a zero-copy `Gray8` raster.
//!
//! [`formats`] puts all of it behind the kernel's one `FormatRegistry`:
//! each format imports to entities of a well-known class and exports back,
//! and formats Sue cannot decode yet are kept byte for byte.
//!
//! Specification: `HUMANZ.md` §2.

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
#[path = "ingest/ingest_into_arena.rs"]
mod ingest;
#[path = "pictures/code_jpeg_xl.rs"]
mod jxl;
#[path = "layered/open_as_layers.rs"]
mod layered;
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
#[path = "documents/read_svg.rs"]
pub mod svg;
#[path = "documents/transform_text.rs"]
pub mod text_ops;
#[path = "ingest/cache_tiles.rs"]
mod tile_cache;
#[path = "video/code_movies.rs"]
mod video;
#[path = "archives/read_and_write_zip.rs"]
pub mod zip;

pub use audio::{
    AudioInfo, DecodedAudio, SampleDepth, SoundOptions, decode_audio, encode_aiff, encode_flac,
    encode_wav, encode_wav_as, probe_audio, transform_sound, write_sound,
};
pub use bytemap::{byte_map_tile, shannon_entropy};
pub use formats::formats;
pub use ingest::{
    IngestOptions, IngestView, Ingested, ingest_bytes, is_flat_picture, meta, route_label,
};
pub use jxl::{
    DC_PREVIEW_SCALE, DecodedJxl, FourCc, JXL_CODESTREAM_SIGNATURE, JXL_CONTAINER_SIGNATURE,
    JxlError, JxlImageInfo, JxlPipeline, JxlProbe, NativeJxlPipeline, ProgressiveTarget, probe_jxl,
};
pub use layered::{IMPORT_FINGERPRINT, LayeredFormat};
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
pub use video::{
    MAX_FRAMES, MP4_MOST_BLOCKS, MjpegAvi, MovieError, MovieFormat, MovieQuality, MovieSettings,
    MovieSink, MovieSound, Nv12, PADDED_NOTE, TICKS_PER_SECOND, decode_frames, mp4_index_first,
    rgba_to_nv12, rgba_to_nv12_into,
};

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

/// Every codec built into Sue, for the Packages page.
#[must_use]
pub fn builtin_codecs() -> Vec<CodecInfo> {
    let codec = |format, abilities, library| CodecInfo {
        format,
        abilities,
        library,
    };
    vec![
        codec("JPEG XL", "decode, JPEG reconstruction", "jxl-oxide 0.12"),
        codec("JPEG XL", "lossless encode", "zune-jpegxl 0.5"),
        codec("PNG", "decode, encode", "zune-png 0.5"),
        codec("JPEG", "decode", "zune-jpeg 0.5"),
        codec("MP3, FLAC, WAV, Ogg Vorbis, AAC", "decode", "symphonia 0.5"),
        codec("WAV", "16-bit PCM encode", "built in"),
        codec("Anything else", "hex and byte map", "built in"),
    ]
}
