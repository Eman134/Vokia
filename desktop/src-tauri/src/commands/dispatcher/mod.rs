

mod routes;
mod schemas;

mod guard;
mod policy;
mod scope;
mod catalog;
mod dispatch;
mod response;

pub use policy::CommandMeta;
pub(super) use catalog::catalog;
pub use catalog::{command_domain, list_commands_for_locale};
pub(crate) use dispatch::{APP_PREFIX, run_approved};
pub use dispatch::dispatch_for_project;
#[cfg(test)]
pub use policy::CommandPolicy;
#[cfg(test)]
pub use dispatch::dispatch;
#[cfg(test)]
pub use catalog::{list_commands, list_commands_filtered};
#[cfg(test)]
use dispatch::run;

#[cfg(test)]
#[path = "../../../tests/agent_settings_tests.rs"]
mod agent_settings_tests;

#[cfg(test)]
#[path = "../../../tests/dispatcher_security_tests.rs"]
mod dispatcher_security_tests;

#[cfg(test)]
#[path = "../../../tests/dispatcher_schema_tests.rs"]
mod dispatcher_schema_tests;

