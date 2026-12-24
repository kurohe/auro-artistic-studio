impl<'k> PixelWriter<'k> {
    /// A store of nothing but this save's tiles.
    pub(crate) fn new(options: &PixelOptions) -> Self {
        Self {
            header: StoreHeader {
                tile_size: options.tile_size.clamp(1, MAX_TILE_SIZE),
                hash_kind: HASH_SHA256,
                key_width: options.key_width.clamp(KEY_WIDTH, MAX_KEY_WIDTH as u8),
            },
            level: options.level.clamp(1, 10),
            hasher: sha256_key,
            keys: HashMap::new(),
            pending: Vec::new(),
            kept: Vec::new(),
            old: HashMap::new(),
            memo: None,
            next: SaveCache::default(),
            stats: SaveStats::default(),
            used: false,
            scratch: Vec::new(),
            other: Vec::new(),
        }
    }

    /// A store of this save's tiles that takes the blobs of `old` (the
    /// store this save replaces) as they are, already encoded, for every
    /// tile whose pixels one of them holds; `memo` says how the save that
    /// wrote `old` wrote each tile. Nothing of `old` is written that no
    /// tile uses. Tile size and key width stay `old`'s when they are
    /// this build's, so the keys stay valid; otherwise `old` is not used.
    pub(crate) fn reusing(
        old: &PixelReader<'k>,
        memo: Option<&'k SaveCache>,
        options: &PixelOptions,
    ) -> Self {
        let mut writer = Self::new(options);
        if old.header.tile_size == writer.header.tile_size
            && old.header.key_width == writer.header.key_width
            && old.header.hash_kind == HASH_SHA256
        {
            writer.old = old.blobs.clone();
            writer.memo = memo;
        }
        writer
    }

    /// A store that writes back every blob of `old` as it was, because
    /// something this build cannot read may point at any of them (Rule 3).
    /// Tile size and key width stay the old file's, so its keys stay
    /// valid; new tiles that equal an old blob share it.
    pub(crate) fn keeping(
        old: &PixelReader<'k>,
        memo: Option<&'k SaveCache>,
        options: &PixelOptions,
    ) -> Self {
        let mut writer = Self::new(options);
        writer.header = StoreHeader {
            tile_size: old.header.tile_size,
            hash_kind: if old.header.hash_kind == HASH_SHA256 {
                HASH_SHA256
            } else {
                HASH_NONE
            },
            key_width: old.header.key_width,
        };
        for key in &old.order {
            let blob = old.blobs[key];
            writer.keys.insert(*key, Source::Kept(blob));
            writer.kept.push(blob.record);
        }
        writer.memo = memo;
        writer
    }

    /// Uses `hasher` for keys, so a test can force two tiles onto one key.
    #[cfg(test)]
    pub(crate) fn with_hasher(mut self, hasher: Hasher) -> Self {
        self.hasher = hasher;
        self
    }

    /// Writes `raster` by reference: its size, its format with [`TILED`],
    /// and its tiles.
    pub(crate) fn write_raster(&mut self, raster: &RasterTile2D, out: &mut Writer) {
        self.used = true;
        out.u32(raster.width());
        out.u32(raster.height());
        out.u8(TILED | raster.format().code());
        let bpp = raster.format().bytes_per_pixel();
        let width = usize::from(self.header.key_width);
        // Revisions follow this build's tile grid; a store of another tile
        // size cannot use them.
        let revisions = (self.header.tile_size == TILE_SIZE).then(|| raster.tile_revisions());
        for (index, rect) in
            tiles(raster.width(), raster.height(), self.header.tile_size).enumerate()
        {
            self.stats.tiles += 1;
            let memo = revisions
                .and_then(|revisions| revisions.get(index))
                .map(|revision| Memo {
                    revision: *revision,
                    format: raster.format().code(),
                    x: rect.x,
                    y: rect.y,
                    width: rect.width,
                    height: rect.height,
                });
            let code = match memo.and_then(|memo| self.remembered(&memo)) {
                Some(code) => {
                    self.stats.remembered += 1;
                    code
                }
                None => {
                    let mut tile = std::mem::take(&mut self.scratch);
                    tile_bytes(raster, rect, &mut tile);
                    let code = match classify(&tile, bpp) {
                        Class::Empty => TileCode::Empty,
                        Class::Solid => TileCode::Solid(tile[..bpp].to_vec()),
                        Class::Blob => TileCode::Blob(self.key_for(raster, rect, &tile)),
                    };
                    self.scratch = tile;
                    code
                }
            };
            match &code {
                TileCode::Empty => out.u8(TILE_EMPTY),
                TileCode::Solid(pixel) => {
                    out.u8(TILE_SOLID);
                    out.raw(pixel);
                }
                TileCode::Blob(key) => {
                    out.u8(TILE_BLOB);
                    out.raw(&key[..width]);
                }
            }
            if let Some(memo) = memo {
                self.next.tiles.insert(memo, code);
            }
        }
    }

    /// How the last save wrote the tile `memo`, if that still holds here:
    /// an empty or solid tile always, a blob when its key is free in this
    /// save and its blob is at hand (kept, or in the old store, which it
    /// then joins). `None` sends the tile the long way: read and hashed.
    fn remembered(&mut self, memo: &Memo) -> Option<TileCode> {
        let code = self.memo?.tiles.get(memo)?;
        let TileCode::Blob(key) = code else {
            return Some(code.clone());
        };
        match self.keys.get(key) {
            // Already named in this save: by this very tile elsewhere, or by
            // others pixels after a collision; the long way tells which.
            Some(Source::New(_)) => None,
            Some(Source::Kept(_)) => Some(code.clone()),
            None => {
                let blob = *self.old.get(key)?;
                self.copy(*key, blob);
                Some(code.clone())
            }
        }
    }

    /// Takes the old blob `blob` into this save under `key`.
    fn copy(&mut self, key: Key, blob: BlobView<'k>) {
        self.keys.insert(key, Source::New(self.pending.len()));
        self.pending.push(Pending {
            key,
            blob: Blob::Copy(blob),
        });
        self.stats.copied += 1;
    }

    /// `true` if `blob` holds the pixels `tile` of a `format` tile of
    /// `rect`'s size.
    fn blob_holds(blob: &BlobView<'_>, format: PixelFormat, rect: Rect, tile: &[u8]) -> bool {
        blob.format == format.code()
            && blob.width == rect.width
            && blob.height == rect.height
            && matches!(
                decode_blob(blob, format),
                Ok(Decoded::Pixels(pixels)) if pixels == tile
            )
    }

    /// The key of a tile: its hash, salted again until the key is free or
    /// names the very same pixels.
    fn key_for(&mut self, raster: &RasterTile2D, rect: Rect, tile: &[u8]) -> Key {
        self.stats.hashed += 1;
        let format = raster.format();
        let mut description = vec![format.code()];
        description.extend_from_slice(&rect.width.to_le_bytes());
        description.extend_from_slice(&rect.height.to_le_bytes());
        let width = usize::from(self.header.key_width);
        for salt in 0.. {
            let mut key = (self.hasher)(salt, &description, tile);
            key[width..].fill(0);
            let same = match self.keys.get(&key) {
                None => {
                    // The store this save replaces may hold these pixels
                    // already encoded; any other blob under the key is not
                    // written, so the key is free for these pixels anyway.
                    match self.old.get(&key) {
                        Some(blob) if Self::blob_holds(blob, format, rect, tile) => {
                            let blob = *blob;
                            self.copy(key, blob);
                        }
                        _ => {
                            self.keys.insert(key, Source::New(self.pending.len()));
                            self.pending.push(Pending {
                                key,
                                blob: Blob::Encode {
                                    raster: raster.clone(),
                                    rect,
                                },
                            });
                            self.stats.encoded += 1;
                        }
                    }
                    return key;
                }
                Some(Source::New(index)) => match &self.pending[*index].blob {
                    Blob::Encode {
                        raster: earlier,
                        rect: place,
                    } => {
                        earlier.format() == format
                            && place.width == rect.width
                            && place.height == rect.height
                            && {
                                tile_bytes(earlier, *place, &mut self.other);
                                self.other == tile
                            }
                    }
                    Blob::Copy(blob) => Self::blob_holds(blob, format, rect, tile),
                },
                Some(Source::Kept(blob)) => Self::blob_holds(blob, format, rect, tile),
            };
            if same {
                return key;
            }
        }
        unreachable!("a salt that frees the key is found long before u64 runs out")
    }

    /// The `PIXL` payload, or `None` when no raster was written by
    /// reference and no old blob is kept.
    #[cfg(test)]
    pub(crate) fn finish(self) -> Option<Vec<u8>> {
        self.finish_saving().0
    }

    /// As [`Self::finish`], with how this save wrote each tile (for the
    /// next save) and what it did.
    pub(crate) fn finish_saving(self) -> (Option<Vec<u8>>, SaveCache, SaveStats) {
        if !self.used && self.kept.is_empty() {
            return (None, SaveCache::default(), self.stats);
        }
        let level = self.level;
        let encoded = parallel_map(&self.pending, |pending| match &pending.blob {
            Blob::Encode { raster, rect } => {
                let mut tile = Vec::new();
                tile_bytes(raster, *rect, &mut tile);
                Some(encode_tile(
                    &tile,
                    raster.format(),
                    rect.width as usize,
                    level,
                ))
            }
            Blob::Copy(_) => None,
        });
        let width = usize::from(self.header.key_width);
        let mut out = Writer::new();
        out.varint(u64::from(self.header.tile_size));
        out.u8(self.header.hash_kind);
        out.u8(self.header.key_width);
        out.len(self.kept.len() + self.pending.len());
        for record in &self.kept {
            out.raw(record);
        }
        for (pending, encoded) in self.pending.iter().zip(encoded) {
            match (&pending.blob, encoded) {
                (Blob::Encode { raster, rect }, Some((codec, data))) => {
                    out.raw(&pending.key[..width]);
                    out.u8(codec);
                    out.u8(raster.format().code());
                    out.varint(u64::from(rect.width));
                    out.varint(u64::from(rect.height));
                    out.bytes(&data);
                }
                (Blob::Copy(blob), _) => out.raw(blob.record),
                (Blob::Encode { .. }, None) => unreachable!("every tile to encode was encoded"),
            }
        }
        (Some(out.into_bytes()), self.next, self.stats)
    }
}

/// The `PIXL` payload `next` without the blobs `previous` already holds
/// under the same key with the same bytes: what an autosave journal
/// record adds ([`crate::journal`]). `None` if either payload is not a
/// store this build reads, or their tile size or key width differ.
#[must_use]
pub fn store_delta(previous: &[u8], next: &[u8]) -> Option<Vec<u8>> {
    let previous = PixelReader::parse(previous).ok()?;
    let next = PixelReader::parse(next).ok()?;
    if previous.header.tile_size != next.header.tile_size
        || previous.header.key_width != next.header.key_width
    {
        return None;
    }
    let fresh: Vec<&[u8]> = next
        .order
        .iter()
        .map(|key| next.blobs[key].record)
        .filter(|record| {
            let key = key_of(&record[..usize::from(next.header.key_width)]);
            previous
                .blobs
                .get(&key)
                .is_none_or(|old| old.record != *record)
        })
        .collect();
    Some(store_payload(next.header, &fresh))
}

/// The `PIXL` payload of `base` with the blobs of `delta` added; a blob of
/// `delta` replaces one of `base` under the same key. `None` as for
/// [`store_delta`].
#[must_use]
pub fn store_merge(base: &[u8], delta: &[u8]) -> Option<Vec<u8>> {
    let base = PixelReader::parse(base).ok()?;
    let delta = PixelReader::parse(delta).ok()?;
    if base.header.tile_size != delta.header.tile_size
        || base.header.key_width != delta.header.key_width
    {
        return None;
    }
    let mut records: Vec<&[u8]> = base
        .order
        .iter()
        .filter(|key| !delta.blobs.contains_key(*key))
        .map(|key| base.blobs[key].record)
        .collect();
    records.extend(delta.order.iter().map(|key| delta.blobs[key].record));
    Some(store_payload(delta.header, &records))
}

/// A `PIXL` payload of `header` and the blob `records`.
fn store_payload(header: StoreHeader, records: &[&[u8]]) -> Vec<u8> {
    let mut out = Writer::new();
    out.varint(u64::from(header.tile_size));
    out.u8(header.hash_kind);
    out.u8(header.key_width);
    out.len(records.len());
    for record in records {
        out.raw(record);
    }
    out.into_bytes()
}
