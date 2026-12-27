//! External integrations: AI providers, TTS, publishers and MCP clients.
//!
//! Every external program is launched directly (never through a shell string),
//! with explicit timeouts and bounded diagnostics. Credentials are read from
//! environment variables named in the config and are never persisted here.

pub mod ai;
pub mod douyin;
pub mod external_publisher;
pub mod interest_card;
pub mod jianying;
pub mod jianying_tts;
pub mod jianying_voice_job;
pub mod process;
pub mod publish;
pub mod research;
pub mod tikhub;
pub mod tts;
pub mod volc_tts;

pub use publish::{PublishAttempt, PublishContext, PublishInput};
