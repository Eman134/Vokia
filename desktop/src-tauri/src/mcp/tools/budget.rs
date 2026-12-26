use super::definitions::definitions;
use super::scope::ToolScope;
use crate::i18n::Locale;
use serde_json::json;
use serde_json::Value;

// Teto explícito do payload JSON de `tools/list` (baseline atual: ~13.1 KB Coordinator / ~11.0 KB Worker,
// já com a tool `firecrawl`, que precisa estar à vista para o agente disparar o consentimento, e com os campos
// estruturados do `delegate`, que substituíram o texto livre que os líderes parafraseavam).
// Impede inflação acidental de tokens fixos pagos a cada turno; novos comandos devem entrar em `commands/dispatcher/mod.rs`.
// +360 B para a tool `shell` (fora da lista no nível Leitura), que tira da sessão do Claude a definição bem maior do Bash nativo.
// +460 B para `report_problem`, à vista de todo escopo porque agentes sem supervisão precisam relatar falhas do ambiente.
// +800 B no Worker para `app_commands_list`/`app_command_call`: sem elas o worker não alcança os comandos de
// protótipo (`prototype_put_frame`...), restritos aos domínios de WORKER_COMMAND_DOMAINS.
// O teto vale para o idioma mais longo (pt-BR: ~13.9 KB Coordinator / ~12.5 KB Worker).
#[cfg_attr(not(test), allow(dead_code))]
pub(crate) const TOOLS_LIST_COORDINATOR_MAX_BYTES: usize = 11_500;

#[cfg_attr(not(test), allow(dead_code))]
pub(crate) const TOOLS_LIST_WORKER_MAX_BYTES: usize = 10_200;

#[cfg_attr(not(test), allow(dead_code))]
pub(crate) fn definitions_for_scope(scope: ToolScope, locale: Locale) -> Vec<Value> {
    definitions(locale)
        .into_iter()
        .filter(|definition| {
            let name = definition
                .get("name")
                .and_then(Value::as_str)
                .unwrap_or_default();
            scope.allows(name)
        })
        .collect()
}

#[cfg_attr(not(test), allow(dead_code))]
pub(crate) fn tools_list_payload_bytes(definitions: &[Value]) -> usize {
    serde_json::to_vec(&json!({ "tools": definitions }))
        .map(|bytes| bytes.len())
        .unwrap_or(usize::MAX)
}

#[cfg_attr(not(test), allow(dead_code))]
pub(crate) fn check_tools_list_budget(
    scope_label: &str,
    definitions: &[Value],
    max_bytes: usize,
) -> Result<usize, String> {
    let bytes = tools_list_payload_bytes(definitions);
    if bytes > max_bytes {
        Err(format!(
            "Orçamento de contexto de tools/list ({scope_label}) excedido: {bytes} bytes > teto de {max_bytes} bytes. \
             Evite adicionar texto excessivo ou novas ferramentas diretas em tools/list (aumenta tokens fixos por sessão); \
             exponha comandos sob demanda em commands/dispatcher/mod.rs."
        ))
    } else {
        Ok(bytes)
    }
}
