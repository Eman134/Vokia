mod classify;
mod diagnose;
mod executable;
mod login;
mod logout;
mod model;
mod output;
mod sessions;
mod texts;
#[cfg(any(not(windows), test))]
mod version_managers;

#[cfg(test)]
pub use classify::classify_auth_diagnostic_error;
pub use diagnose::{diagnose_provider_quick, diagnose_provider_sync};
pub use executable::resolve_provider_executable;
#[cfg(not(windows))]
pub use executable::extend_search_path;
pub(crate) use executable::user_path;
pub use login::ProviderLoginManager;
pub use logout::logout_provider;
pub use model::*;
#[cfg(test)]
pub use output::{extract_device_code, extract_first_url};
