//! Your own Rust code for Sue's Home: every `.rs` file in `bins/sue/addons/`
//! is built in and registered (see `addons/README.md`).

include!(concat!(env!("OUT_DIR"), "/addons.rs"));
