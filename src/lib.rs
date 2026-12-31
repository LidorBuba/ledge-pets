//! The platform-independent half of Ledgelings. The Windows half is in `main.rs`.

pub mod brain;
pub mod pet;
pub mod render;

include!(concat!(env!("OUT_DIR"), "/builtin.rs"));
