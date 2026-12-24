//! Picture books (comics, manga, picture e-books) as PDF or fixed-layout
//! EPUB, and the small XML reader and writer they and the icon packs share.

#[path = "publish_pictures.rs"]
mod pictures;
#[path = "write_xml.rs"]
pub mod xml;

pub use pictures::{PictureBook, picture_epub, picture_pdf};
