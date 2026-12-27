//! Application orchestration shared by the CLI, HTTP workbench and MCP server.

mod account_login;
pub mod card_creator;
pub mod douyin_data;
pub mod engine_install;
pub mod interest_card;
pub mod knowledge;
pub mod mandates;
pub mod pipeline;
pub mod studio;
pub mod team;
pub mod types;
mod voice_jobs;

pub use card_creator::CardCreatorRequest;
pub use interest_card::{
    InterestCardActionRequest, InterestCardInstallOutcome, InterestCardInstallRecord,
    InterestCardInstallerView, InterestCardList, InterestCardLocal, InterestCardLocalView,
    InterestCardProject, InterestCardStatus,
};
pub use studio::StudioService;
pub use types::*;
