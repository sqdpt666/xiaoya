pub mod agents;
pub mod config;
pub mod content;
pub mod editorial;
pub mod error;
pub mod layout;
pub mod models;
pub mod review_feedback;
pub mod sample;
pub mod secrets;
pub mod store;
pub mod util;
pub mod validation;

pub use error::{FrameError, Result, ResultExt};

pub const VERSION: &str = env!("CARGO_PKG_VERSION");
