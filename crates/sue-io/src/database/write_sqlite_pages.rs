//! PARTDOC

use super::*;

impl Pages {
    /// A table leaf cell for `rowid` and `payload`, its overflow written to
    /// new pages.
    pub(super) fn leaf_cell(&mut self, rowid: i64, payload: &[u8]) -> Vec<u8> {
        let usable = PAGE;
        let size = payload.len();
        let mut cell = Vec::new();
        put_varint(&mut cell, size as u64);
        put_varint(&mut cell, rowid as u64);
        let max_local = usable - 35;
        if size <= max_local {
            cell.extend_from_slice(payload);
            return cell;
        }
        let min_local = (usable - 12) * 32 / 255 - 23;
        let k = min_local + (size - min_local) % (usable - 4);
        let local = if k <= max_local { k } else { min_local };
        cell.extend_from_slice(&payload[..local]);
        let chunks: Vec<&[u8]> = payload[local..].chunks(usable - 4).collect();
        let numbers: Vec<u32> = chunks.iter().map(|_| self.alloc()).collect();
        for (i, chunk) in chunks.iter().enumerate() {
            let next = numbers.get(i + 1).copied().unwrap_or(0);
            let page = &mut self.pages[numbers[i] as usize - 1];
            page[..4].copy_from_slice(&next.to_be_bytes());
            page[4..4 + chunk.len()].copy_from_slice(chunk);
        }
        cell.extend_from_slice(&numbers[0].to_be_bytes());
        cell
    }

    /// Writes a b-tree page: `kind` 0x0d (leaf) or 0x05 (interior, with
    /// `right`), its `cells` in order.
    pub(super) fn write_page(&mut self, number: u32, kind: u8, cells: &[Vec<u8>], right: Option<u32>) {
        let header = if number == 1 { 100 } else { 0 };
        let page = &mut self.pages[number as usize - 1];
        let mut end = PAGE;
        let pointers = header + if right.is_some() { 12 } else { 8 };
        for (i, cell) in cells.iter().enumerate() {
            end -= cell.len();
            page[end..end + cell.len()].copy_from_slice(cell);
            let at = pointers + 2 * i;
            page[at..at + 2].copy_from_slice(&u16::try_from(end).unwrap_or(0).to_be_bytes());
        }
        page[header] = kind;
        page[header + 1..header + 3].copy_from_slice(&[0, 0]);
        let count = u16::try_from(cells.len()).unwrap_or(u16::MAX);
        page[header + 3..header + 5].copy_from_slice(&count.to_be_bytes());
        let start = if end == 65_536 { 0 } else { end };
        page[header + 5..header + 7]
            .copy_from_slice(&u16::try_from(start).unwrap_or(0).to_be_bytes());
        page[header + 7] = 0;
        if let Some(right) = right {
            page[header + 8..header + 12].copy_from_slice(&right.to_be_bytes());
        }
    }

    /// Lays out a table b-tree of `cells` (each with its rowid, in rowid
    /// order). `root` is the page the root must be (1 for the schema).
    /// Answers the root page.
    pub(super) fn table_tree(&mut self, cells: Vec<(i64, Vec<u8>)>, root: Option<u32>) -> u32 {
        // Leaves: as many cells as fit in each.
        let mut level: Vec<(i64, u32)> = Vec::new();
        let groups = group(&cells, 8, root == Some(1));
        if groups.len() == 1 {
            let number = root.unwrap_or_else(|| self.alloc());
            let cells: Vec<Vec<u8>> = groups[0].iter().map(|i| cells[*i].1.clone()).collect();
            self.write_page(number, 0x0d, &cells, None);
            return number;
        }
        for indices in &groups {
            let number = self.alloc();
            let page_cells: Vec<Vec<u8>> = indices.iter().map(|i| cells[*i].1.clone()).collect();
            self.write_page(number, 0x0d, &page_cells, None);
            let last = *indices.last().unwrap_or(&0);
            level.push((cells[last].0, number));
        }
        // Interior levels until one page holds them all.
        loop {
            let entries: Vec<(i64, Vec<u8>)> = level
                .iter()
                .map(|(key, child)| {
                    let mut cell = child.to_be_bytes().to_vec();
                    put_varint(&mut cell, *key as u64);
                    (*key, cell)
                })
                .collect();
            // Each page's last entry is its right pointer, not a cell.
            let groups = group_interior(&entries, root == Some(1));
            let mut next = Vec::new();
            let single = groups.len() == 1;
            for indices in &groups {
                let number = if single {
                    root.unwrap_or_else(|| self.alloc())
                } else {
                    self.alloc()
                };
                let (last, rest) = indices.split_last().unwrap_or((&0, &[]));
                let page_cells: Vec<Vec<u8>> = rest.iter().map(|i| entries[*i].1.clone()).collect();
                self.write_page(number, 0x05, &page_cells, Some(level[*last].1));
                next.push((level[*last].0, number));
            }
            if single {
                return next[0].1;
            }
            level = next;
        }
    }

}

/// Splits `cells` into pages of leaf cells, each holding as many as fit.
/// When `first` (the root is page 1) and they all fit page 1, one group.
/// When they do not fit page 1, never one group: page 1 then holds the
/// interior root, and the leaves are pages of their own.
pub(super) fn group(cells: &[(i64, Vec<u8>)], header: usize, first: bool) -> Vec<Vec<usize>> {
    let mut groups = group_leaves(cells, header, first);
    let total: usize = cells.iter().map(|(_, cell)| cell.len() + 2).sum();
    if first && groups.len() == 1 && cells.len() > 1 && total > PAGE - 100 - header {
        // They fit a page, but not page 1 after its file header.
        let half = cells.len() / 2;
        groups = vec![(0..half).collect(), (half..cells.len()).collect()];
    }
    groups
}

/// [`group`] before page 1's file header is thought of.
pub(super) fn group_leaves(cells: &[(i64, Vec<u8>)], header: usize, first: bool) -> Vec<Vec<usize>> {
    let total: usize = cells.iter().map(|(_, cell)| cell.len() + 2).sum();
    let room_first = PAGE - 100 - header;
    if total <= if first { room_first } else { PAGE - header } {
        return vec![(0..cells.len()).collect()];
    }
    let mut groups = vec![Vec::new()];
    let mut used = 0;
    for (i, (_, cell)) in cells.iter().enumerate() {
        let need = cell.len() + 2;
        if used + need > PAGE - header && !groups.last().is_some_and(Vec::is_empty) {
            groups.push(Vec::new());
            used = 0;
        }
        if let Some(group) = groups.last_mut() {
            group.push(i);
        }
        used += need;
    }
    groups
}

/// Splits interior entries into pages; each page's last entry becomes its
/// right pointer, so it takes no room.
pub(super) fn group_interior(entries: &[(i64, Vec<u8>)], first: bool) -> Vec<Vec<usize>> {
    let total: usize = entries.iter().map(|(_, cell)| cell.len() + 2).sum();
    let room = if first { PAGE - 100 - 12 } else { PAGE - 12 };
    if total <= room {
        return vec![(0..entries.len()).collect()];
    }
    let mut groups = vec![Vec::new()];
    let mut used = 0;
    for (i, (_, cell)) in entries.iter().enumerate() {
        let need = cell.len() + 2;
        if used + need > PAGE - 12 && groups.last().is_some_and(|group| group.len() >= 2) {
            groups.push(Vec::new());
            used = 0;
        }
        if let Some(group) = groups.last_mut() {
            group.push(i);
        }
        used += need;
    }
    // A last page with one entry has no cells; give it one from before.
    if groups.len() > 1 && groups.last().is_some_and(|group| group.len() < 2) {
        let before = groups.len() - 2;
        let moved = groups[before].pop();
        if let Some(moved) = moved
            && let Some(group) = groups.last_mut()
        {
            group.insert(0, moved);
        }
    }
    groups
}

/// A new SQLite database holding `tables` (and `sqlite_sequence` for those
/// whose SQL says `AUTOINCREMENT`), as SQLite 3 writes it: 4096 byte pages,
/// UTF-8, schema format 4.
#[must_use]
pub fn write(tables: &[NewTable]) -> Vec<u8> {
    let mut pages = Pages { pages: Vec::new() };
    pages.alloc();
    let mut schema: Vec<Vec<Value>> = Vec::new();
    let mut sequence = Vec::new();
    for table in tables {
        let mut rows: Vec<&(i64, Vec<Value>)> = table.rows.iter().collect();
        rows.sort_by_key(|(rowid, _)| *rowid);
        let cells: Vec<(i64, Vec<u8>)> = rows
            .iter()
            .map(|(rowid, values)| (*rowid, pages.leaf_cell(*rowid, &encode_record(values))))
            .collect();
        let root = pages.table_tree(cells, None);
        schema.push(vec![
            Value::Text("table".to_owned()),
            Value::Text(table.name.clone()),
            Value::Text(table.name.clone()),
            Value::Integer(i64::from(root)),
            Value::Text(table.sql.clone()),
        ]);
        if table.sql.to_ascii_uppercase().contains("AUTOINCREMENT") {
            let max = rows.last().map_or(0, |(rowid, _)| *rowid);
            sequence.push(vec![Value::Text(table.name.clone()), Value::Integer(max)]);
        }
    }
    if !sequence.is_empty() {
        let cells: Vec<(i64, Vec<u8>)> = sequence
            .iter()
            .zip(1_i64..)
            .map(|(values, rowid)| (rowid, pages.leaf_cell(rowid, &encode_record(values))))
            .collect();
        let root = pages.table_tree(cells, None);
        schema.push(vec![
            Value::Text("table".to_owned()),
            Value::Text("sqlite_sequence".to_owned()),
            Value::Text("sqlite_sequence".to_owned()),
            Value::Integer(i64::from(root)),
            Value::Text("CREATE TABLE sqlite_sequence(name,seq)".to_owned()),
        ]);
    }
    let cells: Vec<(i64, Vec<u8>)> = schema
        .iter()
        .zip(1_i64..)
        .map(|(values, rowid)| (rowid, pages.leaf_cell(rowid, &encode_record(values))))
        .collect();
    pages.table_tree(cells, Some(1));
    let count = u32::try_from(pages.pages.len()).unwrap_or(u32::MAX);
    let header = &mut pages.pages[0];
    header[..16].copy_from_slice(b"SQLite format 3\0");
    header[16..18].copy_from_slice(&u16::try_from(PAGE).unwrap_or(0).to_be_bytes());
    header[18] = 1;
    header[19] = 1;
    header[20] = 0;
    header[21] = 64;
    header[22] = 32;
    header[23] = 32;
    header[24..28].copy_from_slice(&1_u32.to_be_bytes());
    header[28..32].copy_from_slice(&count.to_be_bytes());
    header[40..44].copy_from_slice(&1_u32.to_be_bytes());
    header[44..48].copy_from_slice(&4_u32.to_be_bytes());
    header[56..60].copy_from_slice(&1_u32.to_be_bytes());
    header[92..96].copy_from_slice(&1_u32.to_be_bytes());
    header[96..100].copy_from_slice(&3_046_000_u32.to_be_bytes());
    pages.pages.concat()
}
