//! Steam network message types.
//!
//! The protobuf types are generated from the vendored definitions in `proto/`.
//! The Steam protos declare no package, so prost puts them all in one module.

#[allow(clippy::all, non_camel_case_types, non_snake_case)]
mod generated {
    include!(concat!(env!("OUT_DIR"), "/_.rs"));
}

pub use generated::*;

pub mod emsg;
pub use emsg::{EMsg, PROTO_MASK};
