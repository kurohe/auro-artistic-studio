use super::*;
use crate::doc::{self, NewPicture};
use sue_core::ReversibleTransaction;

#[test]
fn comps_show_their_layers_again_and_keep_as_text() {
    let mut arena = Arena::new();
    let (mut made, picture) = doc::create(&NewPicture {
        width: 8,
        height: 8,
        ..NewPicture::default()
    })
    .unwrap();
    made.apply(&mut arena).unwrap();
    let layers: Vec<EntityId> = doc::layers(&arena, picture)
        .into_iter()
        .map(|info| info.id)
        .collect();
    let top = *layers.last().unwrap();
    let day = capture(&arena, picture, "Day");
    // Night: the top layer hidden, at half opacity, multiplied.
    for (key, value) in [
        (picture::VISIBLE, Value::from(false)),
        (picture::OPACITY, Value::from(0.5)),
        (picture::BLEND, Value::from("multiply")),
    ] {
        arena
            .get_by_id_mut(top)
            .unwrap()
            .properties_mut()
            .set(key, value);
    }
    let night = capture(&arena, picture, "Night\twith a tab");
    let comps = vec![day.clone(), night];
    let text = encode(&comps);
    let back = decode(&text);
    assert_eq!(back.len(), 2);
    assert_eq!(back[0], day);
    assert_eq!(back[1].name, "Night with a tab");
    assert_eq!(back[1].states.last().unwrap().blend, "multiply");
    // Back to day, as one edit that undoes exactly.
    let mut edit = apply(&arena, picture, &day, "Day");
    edit.apply(&mut arena).unwrap();
    let style = doc::layers(&arena, picture).last().unwrap().style;
    assert!(style.visible && (style.opacity - 1.0).abs() < 1e-6);
    assert_eq!(style.blend, sue_model::BlendMode::Normal);
    edit.revert(&mut arena).unwrap();
    assert!(!doc::layers(&arena, picture).last().unwrap().style.visible);
    // Kept on the picture.
    let mut keep = store(picture, &back, "Keep");
    keep.apply(&mut arena).unwrap();
    assert_eq!(read(&arena, picture), back);
    // A layer gone since is passed over.
    let gone = Comp {
        name: "Gone".to_owned(),
        states: vec![LayerState {
            layer: EntityId::new(),
            visible: false,
            opacity: 1.0,
            blend: "normal".to_owned(),
        }],
    };
    let mut nothing = apply(&arena, picture, &gone, "Gone");
    nothing.apply(&mut arena).unwrap();
}

#[test]
fn a_folder_with_no_mode_is_through_in_new_and_old_comps() {
    let mut arena = Arena::new();
    let (mut made, picture) = doc::create(&NewPicture {
        width: 8,
        height: 8,
        ..NewPicture::default()
    })
    .unwrap();
    made.apply(&mut arena).unwrap();
    let layer = doc::layers(&arena, picture).last().unwrap().id;
    let (mut grouped, folder) = doc::new_folder(&arena, picture, Some(layer), true);
    grouped.apply(&mut arena).unwrap();
    // New comps say what the folder does.
    let now = capture(&arena, picture, "Now");
    let state = |comp: &Comp| {
        comp.states
            .iter()
            .find(|state| state.layer == folder)
            .unwrap()
            .blend
            .clone()
    };
    assert_eq!(state(&now), "through");
    let mut keep = store(picture, std::slice::from_ref(&now), "Keep");
    keep.apply(&mut arena).unwrap();
    assert_eq!(read(&arena, picture), vec![now.clone()]);
    // Comps of 0.0.75 named such a folder normal: read as Through, so
    // showing the comp leaves the folder as it is.
    let old = encode(std::slice::from_ref(&now))
        .lines()
        .skip(1)
        .collect::<String>()
        .replace("through", "normal");
    arena
        .get_by_id_mut(picture)
        .unwrap()
        .properties_mut()
        .set(COMPS, old.as_str());
    let read_back = read(&arena, picture);
    assert_eq!(state(&read_back[0]), "through");
    assert!(apply(&arena, picture, &read_back[0], "Show").is_empty());
    // A folder given Normal since keeps it from a new comp.
    let mut normal = SetProperty::new(folder, picture::BLEND, "normal");
    normal.apply(&mut arena).unwrap();
    let comp = capture(&arena, picture, "Normal");
    assert_eq!(state(&comp), "normal");
    let mut keep = store(picture, std::slice::from_ref(&comp), "Keep");
    keep.apply(&mut arena).unwrap();
    assert_eq!(state(&read(&arena, picture)[0]), "normal");
}
