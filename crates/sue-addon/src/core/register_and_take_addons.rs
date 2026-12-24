//! The add-ons registered before the window opens.

use std::any::Any;
use std::sync::Mutex;

use crate::{Host, HubAddon};

/// What was registered and not yet taken, for every kind of window. Each is
/// a `Box<dyn HubAddon<H>>` kept as `Any`, since a static cannot be generic.
static PENDING: Mutex<Vec<Box<dyn Any + Send>>> = Mutex::new(Vec::new());

/// Adds an add-on. Call this before the window opens; a second add-on with
/// the same id replaces the first.
pub fn register<H: Host>(addon: Box<dyn HubAddon<H>>) {
    if let Ok(mut list) = PENDING.lock() {
        list.retain(|old| {
            old.downcast_ref::<Box<dyn HubAddon<H>>>()
                .is_none_or(|old| old.id() != addon.id())
        });
        list.push(Box::new(addon));
    }
}

/// Takes what was registered for window kind `H` since the last call.
#[must_use]
pub fn take_registered<H: Host>() -> Vec<Box<dyn HubAddon<H>>> {
    let Ok(mut list) = PENDING.lock() else {
        return Vec::new();
    };
    let mut mine = Vec::new();
    let mut others = Vec::new();
    for item in std::mem::take(&mut *list) {
        match item.downcast::<Box<dyn HubAddon<H>>>() {
            Ok(addon) => mine.push(*addon),
            Err(other) => others.push(other),
        }
    }
    *list = others;
    mine
}
