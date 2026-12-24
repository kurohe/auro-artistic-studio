//! WAV, AIFF and compressed audio. Delete this folder to remove it.

use super::*;

/// Where these handlers stand among the others: lower is asked first.
pub(crate) const ORDER: u8 = 30;

/// Adds these handlers to the registry.
pub(crate) fn register(formats: &mut FormatRegistry, _registry: &mut Option<ComponentRegistry>) {
    formats.register(WavFormat);
    for format in CompressedAudioFormat::all() {
        formats.register(format);
    }
    formats.register(AiffFormat);
}

fn audio_entity(name: &str, decoded: crate::DecodedAudio, format: &str, bytes: usize) -> Entity {
    let info = decoded.info;
    let mut entity = Entity::new(name, decoded.pcm)
        .with_class(class::AUDIO)
        .with_meta(meta::FORMAT, format)
        .with_meta(meta::BYTES, bytes.to_string())
        .with_meta(meta::CODEC, info.codec)
        .with_meta(meta::SAMPLE_RATE, info.sample_rate.to_string())
        .with_meta(meta::CHANNELS, info.channels.to_string());
    for (key, value) in [
        (meta::TITLE, info.title),
        (meta::ARTIST, info.artist),
        (meta::ALBUM, info.album),
    ] {
        if let Some(value) = value {
            entity = entity.with_meta(key, value);
        }
    }
    entity
}

fn decode_track(bytes: &[u8], name: &str, format: &str, hint: &str) -> Result<Bundle, FormatError> {
    let (decoded, _) = decode_audio(bytes.to_vec(), Some(hint))
        .map_err(|(message, _)| FormatError::new(message))?;
    Ok(Bundle::single(audio_entity(
        name,
        decoded,
        format,
        bytes.len(),
    )))
}

/// Writes the sound of the first of `ids` as a file of `extension`, with
/// the sample size of the `bits` option (16 or 24).
fn encode_track(
    arena: &Arena,
    ids: &[EntityId],
    options: &Properties,
    extension: &str,
) -> Result<Vec<u8>, FormatError> {
    let id = ids
        .first()
        .ok_or_else(|| FormatError::new("nothing to export"))?;
    let pcm = arena
        .get_by_id(*id)?
        .component(ComponentKind::PCMFloat1D)
        .and_then(|component| component.as_pcm())
        .ok_or_else(|| FormatError::new("only audio exports to this format"))?;
    let bits = options.f64("bits").unwrap_or(16.0);
    let depth = if bits >= 24.0 {
        SampleDepth::Int24
    } else {
        SampleDepth::Int16
    };
    write_sound(pcm, extension, depth).map_err(FormatError::new)
}

/// The `bits` option of the sound formats that write 16 or 24 bits.
fn bits_option() -> Vec<PropertyDef> {
    vec![PropertyDef::new("bits", "Bits", 16).range(16.0, 24.0)]
}

/// WAV audio.
#[derive(Clone, Copy, Debug, Default)]
pub struct WavFormat;

impl FormatHandler for WavFormat {
    fn info(&self) -> FormatInfo {
        FormatInfo {
            id: "wav",
            name: "WAV audio",
            extensions: &["wav", "wave"],
            mime: "audio/wav",
            category: "Audio",
        }
    }

    fn sniff(&self, head: &[u8]) -> bool {
        native(head) == Some(NativeFormat::Wav)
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
        decode_track(bytes, name, "WAV", "wav")
    }

    fn can_export(&self, entity: &Entity) -> bool {
        entity.component(ComponentKind::PCMFloat1D).is_some()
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
        let pcm = arena
            .get_by_id(*id)?
            .component(ComponentKind::PCMFloat1D)
            .and_then(|component| component.as_pcm())
            .ok_or_else(|| FormatError::new("only audio exports to WAV"))?;
        Ok(encode_wav(pcm))
    }
}

/// Compressed audio Sue decodes (MP3, FLAC, Ogg Vorbis, AAC in M4A).
#[derive(Clone, Copy, Debug)]
pub struct CompressedAudioFormat {
    info: FormatInfo,
    native: NativeFormat,
}

impl CompressedAudioFormat {
    /// Every compressed audio format.
    #[must_use]
    pub fn all() -> [Self; 4] {
        let make = |id, name, extensions, mime, native| Self {
            info: FormatInfo {
                id,
                name,
                extensions,
                mime,
                category: "Audio",
            },
            native,
        };
        [
            make(
                "mp3",
                "MP3 audio",
                &["mp3"],
                "audio/mpeg",
                NativeFormat::Mp3,
            ),
            make(
                "flac",
                "FLAC audio",
                &["flac"],
                "audio/flac",
                NativeFormat::Flac,
            ),
            make(
                "ogg",
                "Ogg Vorbis audio",
                &["ogg", "oga"],
                "audio/ogg",
                NativeFormat::Ogg,
            ),
            make(
                "m4a",
                "AAC audio",
                &["m4a", "aac"],
                "audio/mp4",
                NativeFormat::M4a,
            ),
        ]
    }
}

impl FormatHandler for CompressedAudioFormat {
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
        decode_track(bytes, name, self.native.name(), self.info.extensions[0])
    }

    /// Of the compressed formats Sue writes FLAC, which loses nothing.
    fn can_export(&self, entity: &Entity) -> bool {
        self.native == NativeFormat::Flac && entity.component(ComponentKind::PCMFloat1D).is_some()
    }

    fn export(
        &self,
        arena: &Arena,
        ids: &[EntityId],
        options: &Properties,
    ) -> Result<Vec<u8>, FormatError> {
        if self.native != NativeFormat::Flac {
            return Err(FormatError::new(format!(
                "{} files cannot be written yet",
                self.info.name
            )));
        }
        encode_track(arena, ids, options, "flac")
    }

    fn options(&self) -> Vec<PropertyDef> {
        if self.native == NativeFormat::Flac {
            bits_option()
        } else {
            Vec::new()
        }
    }
}

/// AIFF audio.
#[derive(Clone, Copy, Debug, Default)]
pub struct AiffFormat;

impl FormatHandler for AiffFormat {
    fn info(&self) -> FormatInfo {
        FormatInfo {
            id: "aiff",
            name: "AIFF audio",
            extensions: &["aiff", "aif"],
            mime: "audio/aiff",
            category: "Audio",
        }
    }

    fn sniff(&self, head: &[u8]) -> bool {
        head.len() >= 12 && head.starts_with(b"FORM") && matches!(&head[8..12], b"AIFF" | b"AIFC")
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
        decode_track(bytes, name, "AIFF", "aiff")
    }

    fn can_export(&self, entity: &Entity) -> bool {
        entity.component(ComponentKind::PCMFloat1D).is_some()
    }

    fn export(
        &self,
        arena: &Arena,
        ids: &[EntityId],
        options: &Properties,
    ) -> Result<Vec<u8>, FormatError> {
        encode_track(arena, ids, options, "aiff")
    }

    fn options(&self) -> Vec<PropertyDef> {
        bits_option()
    }
}
