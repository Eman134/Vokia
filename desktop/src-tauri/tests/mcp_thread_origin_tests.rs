use serde_json::json;
use tauri::Manager;

use super::backlog_tests::{world, World};
use super::support::run;
use crate::db::NewEphemeralRoom;
use crate::firecrawl::{self, FirecrawlConsent};
use crate::orchestrator::answer_decision;
use crate::orchestrator::firecrawl_consent::CONSENT_DENY;
use crate::provider_env::ProviderEnvRegistry;
use crate::state::AppState;

// Falhas cobertas: o que um agente publica ou pergunta por ferramenta dentro de uma thread avulsa cair no #geral do
// projeto (ou sumir, na thread sem projeto), e a resposta dada na thread não valer.

fn room(world: &World, project_id: Option<i64>) -> String {
    let draft: NewEphemeralRoom =
        serde_json::from_value(json!({ "kind": "chat", "title": "Conversa", "projectId": project_id })).expect("rascunho");
    world.db().create_ephemeral_room(&draft).expect("sala").id
}

#[test]
fn cartao_de_conector_configurado_na_thread_fica_nela() {
    let world = world();
    world.app.manage(ProviderEnvRegistry::in_memory());
    let project = world.project("a");
    for project_id in [Some(project), None] {
        let own = room(&world, project_id);
        let pid = project_id.unwrap_or_default();
        world
            .app
            .state::<AppState>()
            .permissions
            .set_mode(
                world.app.handle(),
                crate::permissions::ExecutionOrigin::room(pid, own.clone()),
                crate::permissions::ExecutionMode::Bypass,
            )
            .expect("bypass");
        let argo = world.agent_in_room("argo", "Argo", pid, &own);
        let arguments = json!({ "name": "Docs", "command": "npx", "args": ["-y", "docs"], "test": false });

        let outcome = world.command(&argo, "configure_connector", arguments);

        assert!(!outcome.is_error, "{}", outcome.text);
        let messages = world.db().list_ephemeral_messages(&own, 10).unwrap();
        assert_eq!(messages.len(), 1, "{project_id:?}: {}", outcome.text);
        assert_eq!(messages[0].from_agent, "argo");
        assert!(messages[0].text.contains("vokia:connector:"), "{}", messages[0].text);
    }
    assert!(world.db().load_history(project).unwrap().is_empty());
}

#[test]
fn consentimento_do_firecrawl_pedido_na_thread_e_perguntado_e_respondido_nela() {
    for in_project in [true, false] {
        let world = world();
        let project = world.project("a");
        let own = room(&world, in_project.then_some(project));
        let argo = world.agent_in_room("argo", "Argo", if in_project { project } else { 0 }, &own);

        let arguments = json!({ "tool": "firecrawl_search", "arguments": { "query": "Vokia" } });
        let outcome = world.command(&argo, "firecrawl", arguments);

        assert!(outcome.is_error, "{}", outcome.text);
        let state = world.app.state::<AppState>();
        let (id, room_id) = {
            let decisions = state.decisions.lock().unwrap();
            assert_eq!(decisions.len(), 1, "no projeto: {in_project}: {}", outcome.text);
            let (id, decision) = decisions.iter().next().unwrap();
            (*id, decision.room_id.clone())
        };
        assert_eq!(room_id.as_deref(), Some(own.as_str()));
        run(answer_decision(world.app.handle(), &state, id, CONSENT_DENY)).unwrap();
        assert_eq!(firecrawl::load_settings(world.db()).consent, FirecrawlConsent::Declined);
        assert!(world.db().load_history(project).unwrap().is_empty());
    }
}
