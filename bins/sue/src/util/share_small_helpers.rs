//! Small helpers shared by the applets and the runtime.

use std::path::Path;

pub use sue_wm::packages::human_bytes;



/// The last component of `path`, for display.
pub fn file_name(path: &Path) -> String {
    path.file_name().map_or_else(
        || path.display().to_string(),
        |name| name.to_string_lossy().into_owned(),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sizes_are_human_readable() {
        assert_eq!(human_bytes(96), "96 B");
        assert_eq!(human_bytes(1536), "1.5 KiB");
        assert_eq!(human_bytes(5 * 1024 * 1024), "5.0 MiB");
    }

    #[test]
    fn file_names_are_the_last_component() {
        let path = std::path::Path::new("pictures").join("photo.png");
        assert_eq!(file_name(&path), "photo.png");
    }
}
