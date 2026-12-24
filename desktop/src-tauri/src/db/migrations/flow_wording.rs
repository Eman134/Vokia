use rusqlite::{params, Transaction};

const EMBER: &str = "ember";
const SEEDED_FLOW_ID: &str = "time";
const SEEDED_FLOW_OLD_NAME: &str = "Time";
const SEEDED_FLOW_NAME: &str = "Flow";

// Textos padrão já distribuídos, congelados aqui: só a cópia intocada é trocada, nunca o que a pessoa editou.
const OLD_EMBER_INSTRUCTIONS: [&str; 2] = [
    "Você é o orquestrador geral. Apenas delegue tarefas entre os outros agentes do time e não execute nada diretamente (não edite arquivos, não rode comandos nem faça implementações por conta própria). Ao delegar para o líder do time, preserve integralmente o escopo do pedido na mensagem da delegação (por exemplo, se o usuário pediu ação de vários ou de todos os agentes, instrua explicitamente o líder a delegar em paralelo para eles e retornar o resultado consolidado).",
    "You are the general orchestrator. Only delegate tasks among the other team agents and do not execute anything directly (do not edit files, run commands, or write implementations yourself). When delegating to the team lead, preserve the full scope of the request in the delegation message (for example, if the user asked for action from several or all agents, explicitly instruct the lead to delegate to them in parallel and return the consolidated result).",
];
const BUILTIN_TITLES: [(&str, &str); 4] = [
    ("Orquestrador do time", "Orquestrador dos agentes"),
    ("Team orchestrator", "Agent orchestrator"),
    ("Segunda opinião do time", "Revisor de delegações e qualidade"),
    ("Revisor de delegações e qualidade do time", "Revisor de delegações e qualidade"),
];

// A cópia do Ember gravada por projeto mandava repassar ao líder do time os pedidos a todos os agentes e
// vencia o texto do catálogo. Vazia, ela volta a seguir o catálogo no idioma da pessoa.
pub(super) fn migrate_v54_flow_wording(tx: &Transaction) -> rusqlite::Result<()> {
    for old in OLD_EMBER_INSTRUCTIONS {
        tx.execute(
            "UPDATE project_agents SET extra_instructions = '' \
             WHERE builtin = 1 AND id = ?1 AND trim(extra_instructions) = ?2",
            params![EMBER, old],
        )?;
    }
    for (old, new) in BUILTIN_TITLES {
        tx.execute(
            "UPDATE project_agents SET title = ?2 WHERE builtin = 1 AND title = ?1",
            params![old, new],
        )?;
    }
    tx.execute(
        "UPDATE orch_teams SET name = ?3 WHERE id = ?1 AND name = ?2",
        params![SEEDED_FLOW_ID, SEEDED_FLOW_OLD_NAME, SEEDED_FLOW_NAME],
    )?;
    Ok(())
}
