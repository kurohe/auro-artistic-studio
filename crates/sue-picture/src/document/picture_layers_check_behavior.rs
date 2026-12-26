use super::*;
use sue_core::UndoStack;

fn names(document: &Document) -> Vec<String> {
    layers(document).into_iter().map(|row| row.name).collect()
}

#[test]
fn folders_and_moves_undo_to_the_same_picture() {
    let mut document = create(&NewPicture {
        width: 4,
        height: 4,
        paper: Some(Color::srgb8(255, 255, 255)),
        ..NewPicture::default()
    })
    .unwrap();
    let start = document.clone();
    let [paper, ink] = [document.layers[0].id, document.layers[1].id];
    let mut undo = UndoStack::new();
    let (edit, folder) = new_folder(&document, Some(ink), true);
    undo.apply(&mut document, edit).unwrap();
    assert_eq!(folder_of(&document, ink), Some(folder));
    let edit = set_folder(&document, paper, Some(folder)).unwrap();
    undo.apply(&mut document, edit).unwrap();
    assert_eq!(members(&document, folder), [ink, paper]);
    let edit = move_block(&document, &[paper], None).unwrap();
    undo.apply(&mut document, edit).unwrap();
    assert_eq!(document.layers[0].id, paper);
    for _ in 0..3 {
        undo.undo(&mut document).unwrap();
    }
    assert_eq!(names(&document), names(&start));
    assert_eq!(document, start);
}
