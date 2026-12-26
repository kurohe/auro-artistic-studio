use super::*;
use crate::UndoStack;

#[test]
fn adding_and_renaming_a_layer_can_be_undone() {
    let layer = Layer::new("ink", LayerContent::Folder(Vec::new()));
    let id = layer.id;
    let mut document = Document::default();
    let mut history = UndoStack::new();
    history
        .apply(&mut document, AddLayer::new(None, 0, layer))
        .unwrap();
    history
        .apply(&mut document, Rename::new(id, "lines"))
        .unwrap();
    history.undo(&mut document).unwrap();
    assert_eq!(document.layer(id).unwrap().name, "ink");
    history.undo(&mut document).unwrap();
    assert!(document.layer(id).is_none());
}
