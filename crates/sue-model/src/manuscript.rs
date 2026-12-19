//! Manuscripts: the shape every long piece of writing agrees on. A novel, a
//! thesis, a screenplay, a song book or a manual is an entity of class
//! [`crate::class::MANUSCRIPT`] whose ordered `sue.child` relations make a
//! binder: folders ([`crate::class::FOLDER`]) and rich text documents
//! ([`crate::class::DOCUMENT`], a `StringBuffer` with [`crate::TextMarks`]),
//! nested as deep as the work needs. Its top folders have a [`ROLE`]: the
//! draft that is published, research kept beside it (any entity: pictures,
//! sounds, web pages), and a trash. Every document carries its synopsis,
//! notes, status, label and word target as shared properties, so a writing
//! studio, an outliner, a publishing layout and an e-book exporter all read
//! the same thing.

use sue_core::{Arena, CHILD, Entity, EntityId, Value};

use crate::class;

/// A top folder's role (`Text`): one of [`role`].
pub const ROLE: &str = "manuscript.role";
/// A colored label, e.g. `Concept` (`Text`).
pub const LABEL: &str = "doc.label";
/// The title the work is published under (`Text`).
pub const TITLE: &str = "doc.title";
/// Who wrote it (`Text`).
pub const AUTHOR: &str = "doc.author";

/// The roles of a manuscript's top folders.
pub mod role {
    /// The work itself, in reading order.
    pub const DRAFT: &str = "draft";
}

/// `true` if `entity` is a folder.
#[must_use]
pub fn is_folder(entity: &Entity) -> bool {
    entity.class() == class::FOLDER
}

/// The children of `id`, in order.
#[must_use]
pub fn children(arena: &Arena, id: EntityId) -> Vec<EntityId> {
    arena.relations().children(id)
}

/// The parent of `id` in the binder.
#[must_use]
pub fn parent(arena: &Arena, id: EntityId) -> Option<EntityId> {
    arena.relations().parent(id, CHILD)
}

/// The top folder of `manuscript` with role `role`.
#[must_use]
pub fn folder(arena: &Arena, manuscript: EntityId, role: &str) -> Option<EntityId> {
    children(arena, manuscript).into_iter().find(|child| {
        arena
            .get_by_id(*child)
            .ok()
            .and_then(|entity| entity.property(ROLE))
            .and_then(Value::as_str)
            == Some(role)
    })
}

/// Everything under `root`, depth first in binder order, with its depth
/// (`root`'s children are at depth 0).
#[must_use]
pub fn walk(arena: &Arena, root: EntityId) -> Vec<(EntityId, usize)> {
    let mut out = Vec::new();
    let mut stack: Vec<(EntityId, usize)> = children(arena, root)
        .into_iter()
        .rev()
        .map(|child| (child, 0))
        .collect();
    while let Some((id, depth)) = stack.pop() {
        if out.len() > 1_000_000 {
            break;
        }
        out.push((id, depth));
        stack.extend(
            children(arena, id)
                .into_iter()
                .rev()
                .map(|child| (child, depth + 1)),
        );
    }
    out
}

/// The words in document `id` (0 for anything else).
#[must_use]
pub fn words(arena: &Arena, id: EntityId) -> usize {
    arena
        .get_by_id(id)
        .ok()
        .and_then(Entity::string_buffer)
        .map_or(0, |text| crate::text::word_count(text.as_str()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use sue_core::{Relation, StringBuffer};

    fn add(arena: &mut Arena, parent: EntityId, entity: Entity) -> EntityId {
        let id = entity.id();
        arena.insert_keep_id(entity).unwrap();
        let order = arena.relations().next_order(parent, CHILD);
        arena
            .relate(Relation::new(parent, CHILD, id).ordered(order))
            .unwrap();
        id
    }

    fn text(name: &str, body: &str) -> Entity {
        Entity::new(name, StringBuffer::from(body)).with_class(class::DOCUMENT)
    }

}
