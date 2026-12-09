use crate::providers::ProviderProtocol;
use crate::pty::session_resume::PtySessionDriver;

pub struct GenericPtyDriver;

pub static GENERIC_PTY_DRIVER: GenericPtyDriver = GenericPtyDriver;

impl PtySessionDriver for GenericPtyDriver {
    fn id(&self) -> &'static str {
        "generic"
    }

    fn matches_program(&self, _stem: &str) -> bool {
        false
    }

    fn matches_provider(&self, _provider_id: &str, _protocol: ProviderProtocol) -> bool {
        false
    }

    fn supports_session_resume(&self) -> bool {
        false
    }

    fn model_flag<'a>(&self, custom_flag: Option<&'a str>) -> &'a str {
        custom_flag.unwrap_or("--model")
    }
}
