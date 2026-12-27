use super::definitions::definitions;
use super::scope::ToolScope;
use crate::i18n::Locale;
use serde_json::json;
use serde_json::Value;

// Teto explícito do payload JSON de `tools/list` (baseline abaixo dos tetos 11,5 KB Coordinator / 10,2 KB Worker,
// já com a tool `firecrawl`, que precisa estar à vista para o agente disparar o consentimento, e com os campos
// estruturados do `delegate`, que substituíram o texto livre que os líderes parafraseavam).
// Impede inflação acidental de tokens fixos pagos a cada turno; novos comandos devem entrar em `commands/dispatcher/mod.rs`.
// +360 B para a tool `shell` (fora da lista só no Ember), que tira da sessão do Claude a definição bem maior do Bash nativo.
// +460 B para `report_problem`, à vista de todo escopo porque agentes sem supervisão precisam relatar falhas do ambiente.
// +800 B no Worker para `app_commands_list`/`app_command_call`: sem elas o worker não alcança os comandos de
// protótipo (`prototype_put_frame`...), restritos aos domínios de WORKER_COMMAND_DOMAINS.
// O teto vale para o idioma mais longo.
#[cfg_attr(not(test), allow(dead_code))]
pub(crate) const TOOLS_LIST_COORDINATOR_MAX_BYTES: usize = 11_500;

#[cfg_attr(not(test), allow(dead_code))]
pub(crate) const TOOLS_LIST_WORKER_MAX_BYTES: usize = 10_200;

pub(in crate::mcp) fn narrow_for_scope(scope: ToolScope, mut definition: Value) -> Value {
    // Worker só alcança WORKER_COMMAND_DOMAINS: restringe o enum e economiza bytes no tools/list.
    if scope == ToolScope::Worker
        && definition.get("name").and_then(Value::as_str) == Some(super::names::APP_COMMANDS_LIST)
    {
        if let Some(domain) = definition.pointer_mut("/inputSchema/properties/domain") {
            domain["enum"] = json!(super::names::WORKER_COMMAND_DOMAINS);
        }
    }
    definition
}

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
        .map(|definition| narrow_for_scope(scope, definition))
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
