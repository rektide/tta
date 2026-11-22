//! Optional runtime adapters for the runner-free `tta-launcher` and `tta-command`.
#![forbid(unsafe_code)]

pub use bounded_process_capture as capture;
pub mod command;
pub mod execute;
pub mod observe;
pub mod ssh;
