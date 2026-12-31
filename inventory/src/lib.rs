mod model;
pub use model::*;
mod db;
pub use db::*;
pub mod catalog;
pub mod commands;
pub mod managers;
pub mod portable;
mod scanner;
pub mod windows_sources;
pub use scanner::*;
#[allow(
    non_snake_case,
    non_camel_case_types,
    non_upper_case_globals,
    dead_code,
    unsafe_op_in_unsafe_fn,
    unused_imports,
    clippy::all
)]
mod deployment {
    include!(concat!(env!("OUT_DIR"), "/winget.rs"));
}
