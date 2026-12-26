//! The `.auro` project file: a zip archive that compresses and houses the
//! documents of a project. Only `.auropaint` documents for now.

use sue_core::Document;
use sue_io::zip::{ZipWriter, read_zip};

use crate::suepaint;

/// The bytes of a `.auro` project holding `documents`, each under its name.
/// Names must differ from each other.
#[must_use]
pub fn write(documents: &[(&str, &Document)]) -> Vec<u8> {
    let mut zip = ZipWriter::new();
    for (name, document) in documents {
        let entry = format!("{name}.{}", suepaint::EXTENSION);
        zip.add(&entry, &suepaint::write(document), false);
    }
    zip.finish()
}

/// Whether `bytes` look like a zip archive, as a `.auro` project is.
#[must_use]
pub fn sniff(bytes: &[u8]) -> bool {
    bytes.starts_with(b"PK\x03\x04")
}

/// The `.auropaint` documents in a `.auro` project, by name, in the order
/// written. Entries of other formats are skipped.
///
/// # Errors
/// If the archive or a document in it is damaged, or it holds no
/// `.auropaint` document.
pub fn read(bytes: &[u8]) -> Result<Vec<(String, Document)>, String> {
    let suffix = format!(".{}", suepaint::EXTENSION);
    let mut documents = Vec::new();
    for (entry, content) in read_zip(bytes)? {
        let Some(name) = entry.strip_suffix(&suffix) else {
            continue;
        };
        let document = suepaint::read(&content).map_err(|error| format!("{entry}: {error}"))?;
        documents.push((name.to_owned(), document));
    }
    if documents.is_empty() {
        return Err("the project holds no .auropaint document".to_owned());
    }
    Ok(documents)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_project_reads_back_its_documents() {
        let first = Document::default();
        let bytes = write(&[("one", &first), ("two", &first)]);
        assert!(sniff(&bytes));
        let read_back = read(&bytes).unwrap();
        assert_eq!(read_back.len(), 2);
        assert_eq!(read_back[1].0, "two");
        assert_eq!(read_back[0].1, first);
        assert!(read(b"not a project").is_err());
    }
}
