#[path = "format.rs"]
mod format;

pub use format::{is_gui_executable, read_target, write_launcher};
