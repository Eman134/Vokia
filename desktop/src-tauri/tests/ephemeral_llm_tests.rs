// Falhas cobertas: thread chamando a CLI com modelo vazio quando o agente herda o provedor global; modelo global de um
// provedor aplicado à CLI de outro; modelo próprio do agente ou da sala trocado pelo global.
use crate::orchestrator::fallback::LlmTarget;
use crate::providers::ProviderConfig;

use super::thread_model;

fn provider(id: &str) -> ProviderConfig {
    crate::providers::initial_providers().into_iter().find(|config| config.id == id).unwrap()
}

fn global(cli: &str, model: &str) -> LlmTarget {
    LlmTarget { cli: cli.to_string(), model_tier: None, model: Some(model.to_string()), reasoning_effort: None }
}

#[test]
fn agente_sem_modelo_herda_o_do_provedor_global() {
    assert_eq!(thread_model(&provider("claude"), None, Some(&global("claude", "haiku"))), "haiku");
    assert_eq!(thread_model(&provider("claude"), Some(" "), Some(&global("claude", "haiku"))), "haiku");
}

#[test]
fn modelo_proprio_vence_o_global() {
    assert_eq!(thread_model(&provider("claude"), Some("opus"), Some(&global("claude", "haiku"))), "opus");
}

#[test]
fn modelo_global_nao_vai_para_a_cli_de_outro_provedor() {
    let codex = provider("codex");
    assert_eq!(thread_model(&codex, None, Some(&global("claude", "haiku"))), codex.default_model);
}
