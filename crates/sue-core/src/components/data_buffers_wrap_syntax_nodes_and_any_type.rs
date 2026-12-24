impl ASTNode {
    /// A node of `kind` covering `span`.
    ///
    /// # Errors
    /// [`CoreError::InvalidBuffer`] if the span is reversed.
    pub fn new(kind: impl Into<String>, span: Range<usize>) -> Result<Self, CoreError> {
        if span.start > span.end {
            return Err(CoreError::InvalidBuffer("AST span start exceeds its end"));
        }
        Ok(Self {
            kind: kind.into(),
            span,
            children: Vec::new(),
        })
    }

    /// Adds child entities.
    #[must_use]
    pub fn with_children(mut self, children: impl IntoIterator<Item = EntityId>) -> Self {
        self.children.extend(children);
        self
    }

    /// The node kind, e.g. `"fn_item"` or `"mesh_instance"`.
    #[must_use]
    pub fn kind(&self) -> &str {
        &self.kind
    }

    /// Byte span in the source text.
    #[must_use]
    pub fn span(&self) -> Range<usize> {
        self.span.clone()
    }

    /// Child entities.
    #[must_use]
    pub fn children(&self) -> &[EntityId] {
        &self.children
    }

    /// Points every child link through `map`.
    pub fn remap_children(&mut self, map: &mut dyn FnMut(EntityId) -> EntityId) {
        for child in &mut self.children {
            *child = map(*child);
        }
    }
}

// ─── ComponentData ──────────────────────────────────────────────────────────

/// One typed buffer component.
#[derive(Clone, Debug, PartialEq)]
pub enum ComponentData {
    /// UTF-8 text.
    StringBuffer(StringBuffer),
    /// Interleaved float audio.
    PCMFloat1D(PCMFloat1D),
    /// Cubic Bézier chain.
    VectorSpline2D(VectorSpline2D),
    /// Pixel tile.
    RasterTile2D(RasterTile2D),
    /// Triangle mesh.
    MeshBuffer3D(MeshBuffer3D),
    /// Clock interval.
    TimeSpan(TimeSpan),
    /// Syntax / scene node.
    ASTNode(ASTNode),
}

impl ComponentData {
    /// The component's kind.
    #[must_use]
    pub const fn kind(&self) -> ComponentKind {
        match self {
            Self::StringBuffer(_) => ComponentKind::StringBuffer,
            Self::PCMFloat1D(_) => ComponentKind::PCMFloat1D,
            Self::VectorSpline2D(_) => ComponentKind::VectorSpline2D,
            Self::RasterTile2D(_) => ComponentKind::RasterTile2D,
            Self::MeshBuffer3D(_) => ComponentKind::MeshBuffer3D,
            Self::TimeSpan(_) => ComponentKind::TimeSpan,
            Self::ASTNode(_) => ComponentKind::ASTNode,
        }
    }

    /// Approximate heap footprint of the payload, in bytes.
    #[must_use]
    pub fn heap_bytes(&self) -> usize {
        match self {
            Self::StringBuffer(text) => text.len(),
            Self::PCMFloat1D(pcm) => size_of_val(pcm.samples()),
            Self::VectorSpline2D(spline) => size_of_val(spline.knots()),
            Self::RasterTile2D(tile) => tile.byte_len(),
            Self::MeshBuffer3D(mesh) => size_of_val(mesh.positions()) + size_of_val(mesh.indices()),
            Self::TimeSpan(_) => 0,
            Self::ASTNode(node) => node.kind.len() + size_of_val(node.children()),
        }
    }

    /// The text payload, if this is a `StringBuffer`.
    #[must_use]
    pub fn as_string_buffer(&self) -> Option<&StringBuffer> {
        match self {
            Self::StringBuffer(text) => Some(text),
            _ => None,
        }
    }

    /// The text payload, mutably.
    pub fn as_string_buffer_mut(&mut self) -> Option<&mut StringBuffer> {
        match self {
            Self::StringBuffer(text) => Some(text),
            _ => None,
        }
    }

    /// The audio payload, if this is a `PCMFloat1D`.
    #[must_use]
    pub fn as_pcm(&self) -> Option<&PCMFloat1D> {
        match self {
            Self::PCMFloat1D(pcm) => Some(pcm),
            _ => None,
        }
    }

    /// The raster payload, if this is a `RasterTile2D`.
    #[must_use]
    pub fn as_raster(&self) -> Option<&RasterTile2D> {
        match self {
            Self::RasterTile2D(tile) => Some(tile),
            _ => None,
        }
    }

}

fn invalid(input: &Reader<'_>, error: &CoreError) -> CodecError {
    input.error(error.to_string())
}

impl ComponentData {
    /// Writes the payload. The seven built-in encodings are frozen: new data
    /// types are extension components, never new built-in kinds.
    pub fn encode(&self, out: &mut Writer) {
        match self {
            Self::StringBuffer(text) => out.str(text.as_str()),
            Self::PCMFloat1D(pcm) => {
                out.u32(pcm.sample_rate);
                out.varint(u64::from(pcm.channels));
                out.f32s(&pcm.samples);
            }
            Self::VectorSpline2D(spline) => {
                out.bool(spline.closed);
                out.f32s(spline.knots.as_flattened());
            }
            Self::RasterTile2D(tile) => {
                out.u32(tile.width);
                out.u32(tile.height);
                out.u8(tile.format.code());
                match &tile.pixels {
                    PixelStorage::U8(bytes) => out.bytes(bytes),
                    PixelStorage::F32(samples) => out.f32s(samples),
                }
            }
            Self::MeshBuffer3D(mesh) => {
                out.f32s(mesh.positions.as_flattened());
                out.len(mesh.indices.len());
                mesh.indices.iter().for_each(|index| out.u32(*index));
            }
            Self::TimeSpan(span) => {
                out.varint_signed(span.start);
                out.varint_signed(span.duration);
            }
            Self::ASTNode(node) => {
                out.str(&node.kind);
                out.varint(node.span.start as u64);
                out.varint(node.span.end as u64);
                out.len(node.children.len());
                node.children
                    .iter()
                    .for_each(|child| out.raw(&child.to_bytes()));
            }
        }
    }

    /// As [`Self::encode`], but a raster goes by reference into the pixel
    /// store of the file being written, when there is one.
    pub(crate) fn encode_with(&self, out: &mut Writer, pixels: Option<&mut PixelWriter<'_>>) {
        match (self, pixels) {
            (Self::RasterTile2D(tile), Some(pixels)) => pixels.write_raster(tile, out),
            _ => self.encode(out),
        }
    }

    /// As [`Self::decode_if_known`], reading a raster written by reference
    /// from `pixels`, the store of the file being read. Without a store, a
    /// raster by reference is one this build cannot read, kept as bytes.
    ///
    /// # Errors
    /// If the bytes are malformed, or a tile is missing or damaged.
    pub(crate) fn decode_if_known_with(
        kind: ComponentKind,
        input: &mut Reader<'_>,
        pixels: Option<&PixelReader<'_>>,
    ) -> Result<Option<Self>, CodecError> {
        if kind == ComponentKind::RasterTile2D
            && let Some(pixels) = pixels
        {
            let mut peek = input.clone();
            let tiled = peek
                .raw(8)
                .and_then(|_| peek.u8())
                .is_ok_and(|code| code & TILED != 0);
            if tiled {
                let mut body = input.clone();
                return Ok(match pixels.read_raster(&mut body)? {
                    Some(tile) => {
                        *input = body;
                        Some(Self::RasterTile2D(tile))
                    }
                    None => None,
                });
            }
        }
        Self::decode_if_known(kind, input)
    }

    /// As [`Self::decode`], but a payload this build cannot read because a
    /// newer Sue wrote it gives `None` and leaves `input` where it was, so
    /// the caller can keep the bytes and write them back (Rule 3). Today
    /// that is a raster whose pixel format code is not one of
    /// [`PixelFormat`]'s.
    ///
    /// # Errors
    /// If the bytes are malformed or break an invariant.
    pub fn decode_if_known(
        kind: ComponentKind,
        input: &mut Reader<'_>,
    ) -> Result<Option<Self>, CodecError> {
        if kind == ComponentKind::RasterTile2D {
            // Width, height, then the format code.
            let mut peek = input.clone();
            let code = peek.raw(8).and_then(|_| peek.u8());
            if code.is_ok_and(|code| PixelFormat::from_code(code).is_none()) {
                return Ok(None);
            }
        }
        Self::decode(kind, input).map(Some)
    }

    /// Reads a payload of `kind` written by [`Self::encode`], checking every
    /// invariant the constructors check.
    ///
    /// # Errors
    /// If the bytes are malformed or break an invariant.
    pub fn decode(kind: ComponentKind, input: &mut Reader<'_>) -> Result<Self, CodecError> {
        let usize_of = |input: &mut Reader<'_>| -> Result<usize, CodecError> {
            let value = input.varint()?;
            usize::try_from(value).map_err(|_| input.error("offset overflows"))
        };
        Ok(match kind {
            ComponentKind::StringBuffer => Self::StringBuffer(StringBuffer::from(input.str()?)),
            ComponentKind::PCMFloat1D => {
                let rate = input.u32()?;
                let channels =
                    u16::try_from(input.varint()?).map_err(|_| input.error("too many channels"))?;
                let samples = input.f32s()?;
                let pcm = PCMFloat1D::new(rate, channels, samples);
                Self::PCMFloat1D(pcm.map_err(|error| invalid(input, &error))?)
            }
            ComponentKind::VectorSpline2D => {
                let closed = input.bool()?;
                let flat = input.f32s()?;
                if flat.len() % 2 != 0 {
                    return Err(input.error("odd spline coordinate count"));
                }
                let knots = flat.as_chunks::<2>().0.to_vec();
                let spline = VectorSpline2D::new(knots, closed);
                Self::VectorSpline2D(spline.map_err(|error| invalid(input, &error))?)
            }
            ComponentKind::RasterTile2D => {
                let (width, height) = (input.u32()?, input.u32()?);
                let code = input.u8()?;
                let tile = match PixelFormat::from_code(code) {
                    Some(format @ (PixelFormat::Gray8 | PixelFormat::Rgba8)) => {
                        RasterTile2D::from_bytes(width, height, format, input.bytes()?.to_vec())
                    }
                    Some(PixelFormat::RgbaF32) => {
                        RasterTile2D::from_f32(width, height, input.f32s()?)
                    }
                    // `decode_if_known` keeps such a raster as it is.
                    None => return Err(input.error(format!("unknown pixel format {code}"))),
                };
                Self::RasterTile2D(tile.map_err(|error| invalid(input, &error))?)
            }
            ComponentKind::MeshBuffer3D => {
                let flat = input.f32s()?;
                if flat.len() % 3 != 0 {
                    return Err(input.error("mesh coordinate count is not a multiple of three"));
                }
                let positions = flat.as_chunks::<3>().0.to_vec();
                let count = input.len(4)?;
                let indices = (0..count).map(|_| input.u32()).collect::<Result<_, _>>()?;
                let mesh = MeshBuffer3D::new(positions, indices);
                Self::MeshBuffer3D(mesh.map_err(|error| invalid(input, &error))?)
            }
            ComponentKind::TimeSpan => {
                let (start, duration) = (input.varint_signed()?, input.varint_signed()?);
                let span = TimeSpan::new(start, duration);
                Self::TimeSpan(span.map_err(|error| invalid(input, &error))?)
            }
            ComponentKind::ASTNode => {
                let kind = input.str()?;
                let (start, end) = (usize_of(input)?, usize_of(input)?);
                let count = input.len(16)?;
                let mut children = Vec::with_capacity(count);
                for _ in 0..count {
                    let mut bytes = [0; 16];
                    bytes.copy_from_slice(input.raw(16)?);
                    children.push(EntityId::from_bytes(bytes));
                }
                let node =
                    ASTNode::new(kind, start..end).map_err(|error| invalid(input, &error))?;
                Self::ASTNode(node.with_children(children))
            }
        })
    }
}

macro_rules! component_from {
    ($($variant:ident),* $(,)?) => {
        $(
            impl From<$variant> for ComponentData {
                fn from(value: $variant) -> Self {
                    Self::$variant(value)
                }
            }
        )*
    };
}

component_from!(
    StringBuffer,
    PCMFloat1D,
    VectorSpline2D,
    RasterTile2D,
    MeshBuffer3D,
    TimeSpan,
    ASTNode,
);
