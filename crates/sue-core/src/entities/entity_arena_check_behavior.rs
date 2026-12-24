use super::*;
use crate::{
    CHILD, MeshBuffer3D, OpaqueComponent, PixelFormat, RasterTile2D, TimeSpan,
};

#[test]
fn spawn_get_despawn() {
    let mut arena = Arena::new();
    let handle = arena.spawn("note.txt", StringBuffer::from("hello"));
    assert_eq!(arena.len(), 1);
    let entity = arena.get(handle).unwrap();
    assert_eq!(entity.name(), "note.txt");
    assert_eq!(entity.base_kind(), Some(ComponentKind::StringBuffer));
    assert_eq!(entity.class(), "sue.text");
    assert_eq!(entity.string_buffer().unwrap().as_str(), "hello");
    let id = entity.id();
    assert_eq!(arena.handle_of(id), Some(handle));
    let removed = arena.despawn(handle).unwrap();
    assert_eq!(removed.name(), "note.txt");
    assert!(arena.is_empty());
    assert_eq!(arena.get(handle), Err(CoreError::StaleHandle(handle)));
    assert_eq!(arena.get_by_id(id), Err(CoreError::UnknownId(id)));
    assert!(arena.despawn(handle).is_err());
}

#[test]
fn restored_entities_keep_their_handle() {
    let mut arena = Arena::new();
    let handle = arena.spawn("a", StringBuffer::new());
    let id = arena.get(handle).unwrap().id();
    let entity = arena.despawn(handle).unwrap();
    assert_eq!(arena.restore(handle, entity), handle);
    assert!(arena.get(handle).is_ok());
    assert_eq!(arena.handle_of(id), Some(handle));
}

#[test]
fn ids_are_unique_within_an_arena() {
    let mut arena = Arena::new();
    let first = arena.spawn("a", StringBuffer::new());
    let id = arena.get(first).unwrap().id();
    let copy = arena.get(first).unwrap().clone();
    assert_eq!(
        arena.insert_keep_id(copy.clone()),
        Err(CoreError::DuplicateId(id))
    );
    let second = arena.insert(copy);
    assert_ne!(arena.get(second).unwrap().id(), id);
}

#[test]
fn handles_are_never_reused() {
    let mut arena = Arena::new();
    let first = arena.spawn("a", StringBuffer::new());
    arena.despawn(first).unwrap();
    let second = arena.spawn("b", StringBuffer::new());
    assert_ne!(first, second);
    assert!(!arena.contains(first));
    assert!(arena.contains(second));
}

#[test]
fn revisions_track_changes() {
    let mut arena = Arena::new();
    let a = arena.spawn("a", StringBuffer::new());
    let b = arena.spawn("b", StringBuffer::new());
    let seen = arena.get(a).unwrap().revision();
    let before = arena.revision();
    arena.get(a).unwrap();
    assert_eq!(arena.revision(), before, "reading changes nothing");
    arena.get_mut(b).unwrap();
    assert_eq!(arena.get(a).unwrap().revision(), seen);
    assert!(arena.get(b).unwrap().revision() > seen);
    assert!(arena.revision() > before);
}

#[test]
fn projection_rules_are_enforced() {
    let mut arena = Arena::new();
    let handle = arena.spawn("tile", RasterTile2D::new(2, 2, PixelFormat::Gray8).unwrap());
    assert_eq!(
        arena.attach_projection(handle, Projection::Mesh3D, StringBuffer::new().into()),
        Err(CoreError::ProjectionMismatch {
            projection: Projection::Mesh3D,
            found: ComponentKind::StringBuffer
        })
    );
    arena
        .attach_projection(
            handle,
            Projection::Mesh3D,
            MeshBuffer3D::quad(2.0, 2.0).into(),
        )
        .unwrap();
    assert!(matches!(
        arena.attach_projection(handle, Projection::Mesh3D, MeshBuffer3D::default().into()),
        Err(CoreError::AlreadyProjected { .. })
    ));
    assert!(matches!(
        arena.detach_projection(handle, Projection::Raster2D),
        Err(CoreError::CannotDetachBase { .. })
    ));
    let mesh = arena.detach_projection(handle, Projection::Mesh3D).unwrap();
    assert_eq!(mesh.kind(), ComponentKind::MeshBuffer3D);
    assert!(matches!(
        arena.detach_projection(handle, Projection::Mesh3D),
        Err(CoreError::NotProjected { .. })
    ));
}

#[test]
fn entities_carry_metadata_and_properties() {
    let mut arena = Arena::new();
    let handle = arena.spawn("photo.jxl", StringBuffer::new());
    let entity = arena.get_mut(handle).unwrap();
    assert_eq!(entity.set_meta("source", "C:/photos/photo.jxl"), None);
    assert_eq!(entity.set_meta("bytes", "1024"), None);
    assert_eq!(entity.set_meta("bytes", "2048").as_deref(), Some("1024"));
    entity.properties_mut().set("photo.exposure", 0.5);
    let entity = arena.get(handle).unwrap();
    assert_eq!(entity.meta("bytes"), Some("2048"));
    assert_eq!(entity.metadata().count(), 2);
    assert_eq!(entity.meta("missing"), None);
    assert_eq!(entity.properties().f64("photo.exposure"), Some(0.5));
}

#[test]
fn arenas_round_trip_through_bytes() {
    let mut arena = Arena::new();
    let doc = arena.spawn("doc", StringBuffer::from("hello"));
    let group = arena.insert(
        Entity::empty("group", "sue.group")
            .with_property("ui.color", Value::Int(3))
            .with_ext(OpaqueComponent {
                type_name: "future.thing".into(),
                version: 9,
                bytes: vec![1, 2, 3],
            }),
    );
    arena
        .attach_projection(
            doc,
            Projection::Timeline,
            TimeSpan::new(5, 10).unwrap().into(),
        )
        .unwrap();
    let (doc_id, group_id) = (arena.get(doc).unwrap().id(), arena.get(group).unwrap().id());
    arena
        .relate(Relation::new(group_id, CHILD, doc_id))
        .unwrap();
    arena.get_mut(doc).unwrap().set_meta("source", "a.txt");

    let mut out = Writer::new();
    arena.encode(&mut out);
    let bytes = out.into_bytes();
    let back = Arena::decode(&mut Reader::new(&bytes), &ComponentRegistry::new()).unwrap();
    assert_eq!(back.len(), 2);
    assert_eq!(back.get_by_id(doc_id).unwrap(), arena.get(doc).unwrap());
    assert_eq!(back.get_by_id(group_id).unwrap(), arena.get(group).unwrap());
    assert_eq!(back.relations(), arena.relations());

    let mut again = Writer::new();
    back.encode(&mut again);
    assert_eq!(again.into_bytes(), bytes, "saving a loaded file is stable");
}

#[test]
fn iterates_live_entities_only() {
    let mut arena = Arena::new();
    let a = arena.spawn("a", StringBuffer::from("1234"));
    let b = arena.spawn("b", StringBuffer::from("56"));
    arena.despawn(a).unwrap();
    let handles: Vec<_> = arena.iter().map(|(handle, _)| handle).collect();
    assert_eq!(handles, vec![b]);
    assert_eq!(arena.heap_bytes(), 2);
}
