//! Just enough SQLite to read and write the database inside a Clip Studio
//! `.clip` file, in plain Rust (no C library, so it builds for every target
//! Sue ships, the browser included).
//!
//! [`read`] walks every table's b-tree (interior and leaf pages, overflow
//! chains, UTF-8 and UTF-16 text) and answers each table with its column
//! names and rows. [`write`] lays tables out as fresh b-trees in a new
//! database: rowid tables only, no indexes, nothing free, which is what a
//! `.clip` needs.
//!
//! [`Database`] opens the same bytes without reading any table: it lists
//! the schema, counts rows, reads one table by name, and with
//! [`Database::lazy_table`] answers rows whose blobs are only places in
//! the file ([`BlobRef`]) until [`Database::blob`] is asked for one, so a
//! large database never needs every blob in memory at once.

use std::collections::HashSet;

#[path = "write_sqlite_pages.rs"]
mod write_sqlite_pages;
pub use write_sqlite_pages::write;

/// One value in a row.
#[derive(Clone, Debug, PartialEq)]
pub enum Value {
    /// SQL NULL.
    Null,
    /// A whole number.
    Integer(i64),
    /// A floating point number.
    Real(f64),
    /// Text.
    Text(String),
    /// Bytes.
    Blob(Vec<u8>),
}

impl Value {
    /// The number, if this is one (reals are cut to whole numbers).
    #[must_use]
    pub fn int(&self) -> Option<i64> {
        match self {
            Self::Integer(value) => Some(*value),
            Self::Real(value) => Some(*value as i64),
            _ => None,
        }
    }

    /// The number as a float, if this is one.
    #[must_use]
    pub fn real(&self) -> Option<f64> {
        match self {
            Self::Integer(value) => Some(*value as f64),
            Self::Real(value) => Some(*value),
            _ => None,
        }
    }

    /// The text, if this is text.
    #[must_use]
    pub fn text(&self) -> Option<&str> {
        match self {
            Self::Text(text) => Some(text),
            _ => None,
        }
    }

    /// The bytes of a blob, or of text.
    #[must_use]
    pub fn bytes(&self) -> Option<&[u8]> {
        match self {
            Self::Blob(bytes) => Some(bytes),
            Self::Text(text) => Some(text.as_bytes()),
            _ => None,
        }
    }
}

/// A table: its name, its columns and its rows (rowid, then one value per
/// column).
#[derive(Clone, Debug, PartialEq)]
pub struct Table {
    /// Its name.
    pub name: String,
    /// Its columns, in order.
    pub columns: Vec<String>,
    /// Its rows, by rowid.
    pub rows: Vec<(i64, Vec<Value>)>,
}

impl Table {
    /// Where `column` is (any case).
    #[must_use]
    pub fn column(&self, column: &str) -> Option<usize> {
        self.columns
            .iter()
            .position(|name| name.eq_ignore_ascii_case(column))
    }
}

/// A table to write: its `CREATE TABLE` statement, its rows (rowid, then a
/// value per column; the `INTEGER PRIMARY KEY` column's value is the
/// rowid, so it is written as NULL), and whether it is `AUTOINCREMENT`
/// (then `sqlite_sequence` remembers its largest rowid).
#[derive(Clone, Debug, PartialEq)]
pub struct NewTable {
    /// Its name, as in `sql`.
    pub name: String,
    /// `CREATE TABLE name(...)`.
    pub sql: String,
    /// Its rows.
    pub rows: Vec<(i64, Vec<Value>)>,
}

// ----- Reading ---------------------------------------------------------------

struct Reader<'a> {
    bytes: &'a [u8],
    page_size: usize,
    usable: usize,
    utf16: Option<bool>,
}

fn be16(bytes: &[u8], at: usize) -> Option<usize> {
    Some(usize::from(u16::from_be_bytes(
        bytes.get(at..at + 2)?.try_into().ok()?,
    )))
}

fn be32(bytes: &[u8], at: usize) -> Option<u32> {
    Some(u32::from_be_bytes(bytes.get(at..at + 4)?.try_into().ok()?))
}

/// A varint at `at`: its value and length.
fn varint(bytes: &[u8], at: usize) -> Option<(u64, usize)> {
    let mut value = 0_u64;
    for i in 0..9 {
        let byte = *bytes.get(at + i)?;
        if i == 8 {
            return Some(((value << 8) | u64::from(byte), 9));
        }
        value = (value << 7) | u64::from(byte & 0x7f);
        if byte & 0x80 == 0 {
            return Some((value, i + 1));
        }
    }
    None
}

impl Reader<'_> {
    fn page(&self, number: u32) -> Result<&[u8], String> {
        let start = (number as usize)
            .checked_sub(1)
            .ok_or("page 0 does not exist")?
            * self.page_size;
        self.bytes
            .get(start..start + self.page_size)
            .ok_or_else(|| format!("page {number} is past the end of the database"))
    }

    /// The payload of a cell whose payload is `size` bytes starting at
    /// `at` in `page`, following its overflow pages. `max_local` and
    /// `min_local` are the page kind's limits.
    fn payload(&self, page: &[u8], at: usize, size: usize, index: bool) -> Result<Vec<u8>, String> {
        let usable = self.usable;
        let max_local = if index {
            (usable - 12) * 64 / 255 - 23
        } else {
            usable - 35
        };
        if size <= max_local {
            return page
                .get(at..at + size)
                .map(<[u8]>::to_vec)
                .ok_or_else(|| "a cell runs past its page".to_owned());
        }
        let min_local = (usable - 12) * 32 / 255 - 23;
        let k = min_local + (size - min_local) % (usable - 4);
        let local = if k <= max_local { k } else { min_local };
        let mut out = page
            .get(at..at + local)
            .ok_or("a cell runs past its page")?
            .to_vec();
        let mut next = be32(page, at + local).ok_or("a cell runs past its page")?;
        let mut seen = HashSet::new();
        while out.len() < size {
            if next == 0 || !seen.insert(next) {
                return Err("an overflow chain is broken".to_owned());
            }
            let overflow = self.page(next)?;
            next = be32(overflow, 0).ok_or("an overflow page is short")?;
            let take = (size - out.len()).min(usable - 4);
            out.extend_from_slice(
                overflow
                    .get(4..4 + take)
                    .ok_or("an overflow page is short")?,
            );
        }
        Ok(out)
    }

    /// How many bytes of a table cell's `size` byte payload sit in the
    /// leaf page itself; the rest is in its overflow pages.
    fn local(&self, size: usize) -> usize {
        let usable = self.usable;
        let max_local = usable - 35;
        if size <= max_local {
            return size;
        }
        let min_local = (usable - 12) * 32 / 255 - 23;
        let k = min_local + (size - min_local) % (usable - 4);
        if k <= max_local { k } else { min_local }
    }

    /// `len` bytes from byte `start` of a table cell's payload, copying
    /// nothing else: overflow pages before `start` are only stepped over.
    fn range(&self, cell: Cell, start: usize, len: usize) -> Result<Vec<u8>, String> {
        let end = start
            .checked_add(len)
            .filter(|end| *end <= cell.size)
            .ok_or("a value runs past its record")?;
        let page = self.page(cell.page)?;
        let local = self.local(cell.size);
        let mut out = Vec::with_capacity(len);
        if start < local {
            let from = cell.at + start;
            let to = cell.at + end.min(local);
            out.extend_from_slice(page.get(from..to).ok_or("a cell runs past its page")?);
        }
        if end <= local {
            return Ok(out);
        }
        let step = self.usable - 4;
        let mut next = be32(page, cell.at + local).ok_or("a cell runs past its page")?;
        let mut at = local;
        let mut seen = HashSet::new();
        while at < end {
            if next == 0 || !seen.insert(next) {
                return Err("an overflow chain is broken".to_owned());
            }
            let overflow = self.page(next)?;
            next = be32(overflow, 0).ok_or("an overflow page is short")?;
            let from = start.max(at);
            let to = end.min(at + step);
            if from < to {
                out.extend_from_slice(
                    overflow
                        .get(4 + from - at..4 + to - at)
                        .ok_or("an overflow page is short")?,
                );
            }
            at += step;
        }
        Ok(out)
    }

    /// Every (rowid, record) of the table b-tree at `root`.
    fn table_rows(&self, root: u32) -> Result<Vec<(i64, Vec<u8>)>, String> {
        let mut rows = Vec::new();
        self.table_cells(root, &mut |rowid, cell, page| {
            rows.push((rowid, self.payload(page, cell.at, cell.size, false)?));
            Ok(())
        })?;
        Ok(rows)
    }

    /// Calls `visit` with every cell of the table b-tree at `root`, in
    /// rowid order: its rowid, where its payload is, and its leaf page.
    fn table_cells(&self, root: u32, visit: &mut Visit<'_>) -> Result<(), String> {
        let mut pending = vec![root];
        let mut seen = HashSet::new();
        while let Some(number) = pending.pop() {
            if !seen.insert(number) {
                return Err("a b-tree page is used twice".to_owned());
            }
            let page = self.page(number)?;
            let header = if number == 1 { 100 } else { 0 };
            let kind = *page.get(header).ok_or("a page is empty")?;
            let cells = be16(page, header + 3).ok_or("a page header is short")?;
            match kind {
                0x0d => {
                    for i in 0..cells {
                        let at = be16(page, header + 8 + 2 * i).ok_or("a cell pointer is short")?;
                        let (size, a) = varint(page, at).ok_or("a cell is short")?;
                        let (rowid, b) = varint(page, at + a).ok_or("a cell is short")?;
                        let size = usize::try_from(size).map_err(|_| "a cell is too big")?;
                        let cell = Cell {
                            page: number,
                            at: at + a + b,
                            size,
                        };
                        visit(rowid as i64, cell, page)?;
                    }
                }
                0x05 => {
                    // Children are pushed right to left so they pop in order.
                    let right = be32(page, header + 8).ok_or("a page header is short")?;
                    pending.push(right);
                    for i in (0..cells).rev() {
                        let at =
                            be16(page, header + 12 + 2 * i).ok_or("a cell pointer is short")?;
                        pending.push(be32(page, at).ok_or("a cell is short")?);
                    }
                }
                other => return Err(format!("page {number} is not a table page ({other:#x})")),
            }
        }
        Ok(())
    }

    /// The value of serial type `kind` whose bytes are `raw` (as long as
    /// [`serial_len`] says).
    fn value(&self, kind: u64, raw: &[u8]) -> Value {
        match kind {
            0 => Value::Null,
            1..=6 => {
                let mut value = i64::from(raw.first().copied().unwrap_or(0) as i8);
                for byte in raw.iter().skip(1) {
                    value = (value << 8) | i64::from(*byte);
                }
                Value::Integer(value)
            }
            7 => {
                let mut bits = [0_u8; 8];
                bits.copy_from_slice(&raw[..8]);
                Value::Real(f64::from_bits(u64::from_be_bytes(bits)))
            }
            8 => Value::Integer(0),
            9 => Value::Integer(1),
            n if n % 2 == 0 => Value::Blob(raw.to_vec()),
            _ => Value::Text(self.text(raw)),
        }
    }

    fn text(&self, bytes: &[u8]) -> String {
        match self.utf16 {
            None => String::from_utf8_lossy(bytes).into_owned(),
            Some(big) => {
                let units: Vec<u16> = bytes
                    .as_chunks::<2>()
                    .0
                    .iter()
                    .map(|pair| {
                        if big {
                            u16::from_be_bytes([pair[0], pair[1]])
                        } else {
                            u16::from_le_bytes([pair[0], pair[1]])
                        }
                    })
                    .collect();
                String::from_utf16_lossy(&units)
            }
        }
    }

    /// The values of a record.
    fn record(&self, bytes: &[u8]) -> Result<Vec<Value>, String> {
        let (header_size, mut at) = varint(bytes, 0).ok_or("a record is short")?;
        let header_size = usize::try_from(header_size).map_err(|_| "a record is broken")?;
        let mut types = Vec::new();
        while at < header_size {
            let (kind, len) = varint(bytes, at).ok_or("a record header is short")?;
            types.push(kind);
            at += len;
        }
        let mut body = header_size;
        let mut values = Vec::with_capacity(types.len());
        for kind in types {
            let len = serial_len(kind)?;
            let raw = body
                .checked_add(len)
                .and_then(|end| bytes.get(body..end))
                .ok_or("a record is short")?;
            values.push(self.value(kind, raw));
            body += len;
        }
        Ok(values)
    }
}

/// Where a table cell's payload is: its leaf page, the payload's first
/// byte in that page, and the payload's whole size.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Cell {
    page: u32,
    at: usize,
    size: usize,
}

/// What [`Reader::table_cells`] calls with each cell: its rowid, where its
/// payload is, and its leaf page.
type Visit<'v> = dyn FnMut(i64, Cell, &[u8]) -> Result<(), String> + 'v;

/// How many bytes a value of serial type `kind` takes in a record.
fn serial_len(kind: u64) -> Result<usize, String> {
    Ok(match kind {
        0 | 8 | 9 => 0,
        1 => 1,
        2 => 2,
        3 => 3,
        4 => 4,
        5 => 6,
        6 | 7 => 8,
        10 | 11 => return Err("a record uses a reserved type".to_owned()),
        n => usize::try_from((n - 12) / 2).map_err(|_| "a record is broken")?,
    })
}

/// One row of the database's schema table: a table, an index, a view or
/// a trigger.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SchemaEntry {
    /// `table`, `index`, `view` or `trigger`.
    pub kind: String,
    /// Its name.
    pub name: String,
    /// The table it belongs to (its own name for a table).
    pub table: String,
    /// The page its b-tree starts on (0 when it has none).
    pub root: i64,
    /// The statement that made it (empty for an automatic index).
    pub sql: String,
}

/// A blob still in the database: where it is and how long. Read it with
/// [`Database::blob`] or a part of it with [`Database::blob_range`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BlobRef {
    cell: Cell,
    start: usize,
    len: usize,
}

impl BlobRef {
    /// Its length in bytes.
    #[must_use]
    pub fn len(&self) -> usize {
        self.len
    }

    /// `true` when it holds no bytes.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.len == 0
    }
}

/// One value of a row read lazily: as [`Value`], but a blob is only a
/// [`BlobRef`].
#[derive(Clone, Debug, PartialEq)]
pub enum LazyValue {
    /// SQL NULL.
    Null,
    /// A whole number.
    Integer(i64),
    /// A floating point number.
    Real(f64),
    /// Text.
    Text(String),
    /// Bytes, not read yet.
    Blob(BlobRef),
}

impl LazyValue {
    /// The number, if this is one (reals are cut to whole numbers).
    #[must_use]
    pub fn int(&self) -> Option<i64> {
        match self {
            Self::Integer(value) => Some(*value),
            Self::Real(value) => Some(*value as i64),
            _ => None,
        }
    }

    /// The text, if this is text.
    #[must_use]
    pub fn text(&self) -> Option<&str> {
        match self {
            Self::Text(text) => Some(text),
            _ => None,
        }
    }

    /// The blob's place, if this is a blob.
    #[must_use]
    pub fn blob(&self) -> Option<BlobRef> {
        match self {
            Self::Blob(blob) => Some(*blob),
            _ => None,
        }
    }
}

/// A table read lazily: as [`Table`], with its blobs left in the database.
#[derive(Clone, Debug, PartialEq)]
pub struct LazyTable {
    /// Its name.
    pub name: String,
    /// Its columns, in order.
    pub columns: Vec<String>,
    /// Its rows, by rowid.
    pub rows: Vec<(i64, Vec<LazyValue>)>,
}

impl LazyTable {
    /// Where `column` is (any case).
    #[must_use]
    pub fn column(&self, column: &str) -> Option<usize> {
        self.columns
            .iter()
            .position(|name| name.eq_ignore_ascii_case(column))
    }
}

/// An SQLite database opened but not read: its schema is known, and each
/// table is read only when asked for.
pub struct Database<'a> {
    reader: Reader<'a>,
    schema: Vec<SchemaEntry>,
}

impl<'a> Database<'a> {
    /// Opens the database in `bytes` and reads its schema.
    ///
    /// # Errors
    /// When `bytes` is not an SQLite database or its schema is broken.
    pub fn open(bytes: &'a [u8]) -> Result<Self, String> {
        if bytes.len() < 100 || &bytes[..16] != b"SQLite format 3\0" {
            return Err("not an SQLite database".to_owned());
        }
        let page_size = match be16(bytes, 16).unwrap_or(0) {
            1 => 65_536,
            size if size >= 512 && size.is_power_of_two() => size,
            size => return Err(format!("an SQLite page size of {size} is not valid")),
        };
        let reserved = usize::from(bytes[20]);
        let usable = page_size
            .checked_sub(reserved)
            .filter(|usable| *usable >= 480)
            .ok_or("the SQLite header is broken")?;
        let utf16 = match be32(bytes, 56).unwrap_or(1) {
            2 => Some(false),
            3 => Some(true),
            _ => None,
        };
        let reader = Reader {
            bytes,
            page_size,
            usable,
            utf16,
        };
        let mut schema = Vec::new();
        for (_, record) in reader.table_rows(1)? {
            let row = reader.record(&record)?;
            let text = |index: usize| {
                row.get(index)
                    .and_then(Value::text)
                    .unwrap_or_default()
                    .to_owned()
            };
            schema.push(SchemaEntry {
                kind: text(0),
                name: text(1),
                table: text(2),
                root: row.get(3).and_then(Value::int).unwrap_or(0),
                sql: text(4),
            });
        }
        Ok(Self { reader, schema })
    }

    /// The size of a page in bytes.
    #[must_use]
    pub fn page_size(&self) -> usize {
        self.reader.page_size
    }

    /// Every row of the schema, in the order the database lists them.
    #[must_use]
    pub fn schema(&self) -> &[SchemaEntry] {
        &self.schema
    }

    /// The root page of the table `name`, when the schema has it.
    fn root(&self, name: &str) -> Option<(&SchemaEntry, u32)> {
        self.schema
            .iter()
            .filter(|entry| entry.kind == "table" && entry.name == name)
            .find_map(|entry| {
                let root = u32::try_from(entry.root).ok().filter(|root| *root != 0)?;
                Some((entry, root))
            })
    }

    /// The table `name` with all its values, or `None` when there is none.
    ///
    /// # Errors
    /// When a page of the table is broken.
    pub fn table(&self, name: &str) -> Result<Option<Table>, String> {
        let Some((entry, root)) = self.root(name) else {
            return Ok(None);
        };
        self.table_at(entry, root).map(Some)
    }

    fn table_at(&self, entry: &SchemaEntry, root: u32) -> Result<Table, String> {
        let (columns, key) = columns_of(&entry.sql);
        let mut rows = Vec::new();
        for (rowid, record) in self.reader.table_rows(root)? {
            let mut values = self.reader.record(&record)?;
            values.resize(columns.len().max(values.len()), Value::Null);
            if let Some(key) = key
                && values.get(key) == Some(&Value::Null)
            {
                values[key] = Value::Integer(rowid);
            }
            rows.push((rowid, values));
        }
        Ok(Table {
            name: entry.name.clone(),
            columns,
            rows,
        })
    }

    /// The bytes of `blob`.
    ///
    /// # Errors
    /// When the pages the blob lies on are broken.
    pub fn blob(&self, blob: &BlobRef) -> Result<Vec<u8>, String> {
        self.reader.range(blob.cell, blob.start, blob.len)
    }
}

/// The column names of a `CREATE TABLE` statement, and which one (if any)
/// is the `INTEGER PRIMARY KEY` that stands for the rowid.
fn columns_of(sql: &str) -> (Vec<String>, Option<usize>) {
    let Some(open) = sql.find('(') else {
        return (Vec::new(), None);
    };
    let close = sql.rfind(')').unwrap_or(sql.len());
    let inner = &sql[open + 1..close.max(open + 1)];
    let mut parts = Vec::new();
    let (mut depth, mut start) = (0_i32, 0);
    for (i, ch) in inner.char_indices() {
        match ch {
            '(' => depth += 1,
            ')' => depth -= 1,
            ',' if depth == 0 => {
                parts.push(&inner[start..i]);
                start = i + 1;
            }
            _ => {}
        }
    }
    parts.push(&inner[start..]);
    let mut columns = Vec::new();
    let mut key = None;
    for part in parts {
        let part = part.trim();
        let upper = part.to_ascii_uppercase();
        if ["PRIMARY ", "UNIQUE", "CHECK", "FOREIGN ", "CONSTRAINT "]
            .iter()
            .any(|word| upper.starts_with(word))
        {
            continue;
        }
        let name: String = if let Some(quote @ ('"' | '`' | '[' | '\'')) = part.chars().next() {
            let end = if quote == '[' { ']' } else { quote };
            part[1..].split(end).next().unwrap_or_default().to_owned()
        } else {
            part.split_whitespace()
                .next()
                .unwrap_or_default()
                .to_owned()
        };
        if name.is_empty() {
            continue;
        }
        let words: Vec<&str> = upper.split_whitespace().collect();
        if words.get(1) == Some(&"INTEGER") && upper.contains("PRIMARY KEY") {
            key = Some(columns.len());
        }
        columns.push(name);
    }
    (columns, key)
}

/// Every table of the SQLite database in `bytes`, `sqlite_sequence`
/// included, in the order the schema lists them.
///
/// # Errors
/// When `bytes` is not an SQLite database or a page of it is broken.
pub fn read(bytes: &[u8]) -> Result<Vec<Table>, String> {
    let database = Database::open(bytes)?;
    let mut tables = Vec::new();
    for entry in database.schema() {
        if entry.kind != "table" {
            continue;
        }
        let Ok(root) = u32::try_from(entry.root) else {
            continue;
        };
        if root == 0 {
            continue;
        }
        tables.push(database.table_at(entry, root)?);
    }
    Ok(tables)
}

// ----- Writing ---------------------------------------------------------------

/// The page size the writer uses.
const PAGE: usize = 4096;

fn put_varint(out: &mut Vec<u8>, value: u64) {
    if value > 0x00ff_ffff_ffff_ffff {
        let mut bytes = [0_u8; 9];
        bytes[8] = (value & 0xff) as u8;
        let mut rest = value >> 8;
        for i in (0..8).rev() {
            bytes[i] = (rest & 0x7f) as u8 | 0x80;
            rest >>= 7;
        }
        out.extend_from_slice(&bytes);
        return;
    }
    let mut groups = Vec::new();
    let mut rest = value;
    loop {
        groups.push((rest & 0x7f) as u8);
        rest >>= 7;
        if rest == 0 {
            break;
        }
    }
    for (i, group) in groups.iter().enumerate().rev() {
        out.push(if i == 0 { *group } else { group | 0x80 });
    }
}

fn varint_len(value: u64) -> usize {
    let mut out = Vec::new();
    put_varint(&mut out, value);
    out.len()
}

/// A record of `values`.
fn encode_record(values: &[Value]) -> Vec<u8> {
    let mut types = Vec::new();
    let mut body = Vec::new();
    for value in values {
        let kind: u64 = match value {
            Value::Null => 0,
            Value::Integer(0) => 8,
            Value::Integer(1) => 9,
            Value::Integer(n) => {
                let n = *n;
                let (kind, len) = if (-128..128).contains(&n) {
                    (1, 1)
                } else if (-32_768..32_768).contains(&n) {
                    (2, 2)
                } else if (-8_388_608..8_388_608).contains(&n) {
                    (3, 3)
                } else if (-2_147_483_648..2_147_483_648).contains(&n) {
                    (4, 4)
                } else if (-140_737_488_355_328..140_737_488_355_328).contains(&n) {
                    (5, 6)
                } else {
                    (6, 8)
                };
                body.extend_from_slice(&n.to_be_bytes()[8 - len..]);
                kind
            }
            Value::Real(x) => {
                body.extend_from_slice(&x.to_bits().to_be_bytes());
                7
            }
            Value::Text(text) => {
                body.extend_from_slice(text.as_bytes());
                text.len() as u64 * 2 + 13
            }
            Value::Blob(bytes) => {
                body.extend_from_slice(bytes);
                bytes.len() as u64 * 2 + 12
            }
        };
        types.push(kind);
    }
    let types_len: usize = types.iter().map(|kind| varint_len(*kind)).sum();
    let mut header_len = types_len + 1;
    while varint_len(header_len as u64) + types_len != header_len {
        header_len = varint_len(header_len as u64) + types_len;
    }
    let mut out = Vec::with_capacity(header_len + body.len());
    put_varint(&mut out, header_len as u64);
    for kind in types {
        put_varint(&mut out, kind);
    }
    out.extend_from_slice(&body);
    out
}

/// The database being laid out: its pages, page 1 first.
struct Pages {
    pages: Vec<Vec<u8>>,
}

impl Pages {
    fn alloc(&mut self) -> u32 {
        self.pages.push(vec![0; PAGE]);
        u32::try_from(self.pages.len()).unwrap_or(u32::MAX)
    }
}

#[cfg(test)]
#[path = "test_sqlite.rs"]
mod tests;
