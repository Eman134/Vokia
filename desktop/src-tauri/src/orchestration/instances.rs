use crate::agents::{replica_id, replica_of, Agent, Team};

// Nome exibido de réplica: "Davi 2". Agente comum usa o nome do perfil.
pub(crate) fn display_name(team: &Team, agent: &Agent) -> String {
    let Some((base, n)) = replica_of(agent.as_str()) else {
        return team.name_of(agent).to_string();
    };
    match Agent::from_stored(base) {
        Some(base) => format!("{} {n}", team.name_of(&base)),
        None => agent.to_string(),
    }
}

// Instância ociosa do agente base, na ordem base, base-2, base-3…; None quando todas estão ocupadas.
pub(crate) fn pick(
    base: &Agent,
    max_instances: i64,
    busy: impl Fn(&Agent) -> bool,
) -> Option<Agent> {
    instances_of(base, max_instances).find(|agent| !busy(agent))
}

fn instances_of(base: &Agent, max_instances: i64) -> impl Iterator<Item = Agent> + '_ {
    std::iter::once(base.clone()).chain((2..=max_instances).map(|n| replica_id(base, n as u32)))
}

// Reaproveita primeiro uma instância ociosa com afinidade (ex.: sessão/contexto prévio do mesmo card)
// antes de abrir uma nova réplica no pool.
pub(crate) fn pick_with_affinity(
    base: &Agent,
    max_instances: i64,
    busy: impl Fn(&Agent) -> bool,
    preferred: impl Fn(&Agent) -> bool,
) -> Option<Agent> {
    instances_of(base, max_instances)
        .find(|agent| !busy(agent) && preferred(agent))
        .or_else(|| instances_of(base, max_instances).find(|agent| !busy(agent)))
}

// A instância que já executa o card fica com a mensagem dele, mesmo ocupada: o pedido entra na fila dela,
// com a mesma sessão e worktree, em vez de abrir outra réplica sem o contexto do card.
pub(crate) fn pick_for_item(
    base: &Agent,
    max_instances: i64,
    owns_item: impl Fn(&Agent) -> bool,
    busy: impl Fn(&Agent) -> bool,
    preferred: impl Fn(&Agent) -> bool,
) -> Option<Agent> {
    instances_of(base, max_instances)
        .find(|agent| owns_item(agent))
        .or_else(|| pick_with_affinity(base, max_instances, busy, preferred))
}

#[cfg(test)]
#[path = "../../tests/instances_tests.rs"]
mod tests;
