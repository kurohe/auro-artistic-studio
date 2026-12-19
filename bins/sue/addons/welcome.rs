//! Sue's own add-ons (the Start panel: Welcome, New and Open) live in the
//! `sue-addon` crate; this registers them.

pub fn register() {
    sue_addon::register_all();
}
