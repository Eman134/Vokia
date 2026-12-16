use tauri::AppHandle;

use crate::i18n::{self, locale_from_app};

// Falha do runtime (join do spawn_blocking), não do comando: a chave recebe `{error}`.
pub(crate) async fn run_blocking<T, F>(
    app: &AppHandle,
    failure_key: &str,
    job: F,
) -> Result<T, String>
where
    T: Send + 'static,
    F: FnOnce() -> Result<T, String> + Send + 'static,
{
    let locale = locale_from_app(app);
    tauri::async_runtime::spawn_blocking(job)
        .await
        .map_err(|error| i18n::format(locale, failure_key, &[("error", &error.to_string())]))?
}
