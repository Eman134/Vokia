use rusqlite::params;

use crate::agents::Agent;

use super::checks::{check_instructions, check_name};
use super::constants::{FLOW_START, is_orchestrator};
use super::drafts::TeamDraft;
use super::model::Team;
use super::queries::{fetch_team, is_placed_in, team_exists};
use super::super::agent_removal::{hand_over_cards, FeedNote};
use super::super::connection::Db;
use super::super::error::DbError;
use super::team_flow::{clear_start_edge, set_start_edge};
use super::writes::insert_team;

impl Db {

    pub fn set_team_leader(&self, team_id: &str, leader: &str) -> Result<Team, DbError> {
        if is_orchestrator(leader) {
            return Err(DbError::OrchestratorNotLeader);
        }
        let mut conn = self.conn()?;
        let tx = conn.transaction()?;
        let changed = tx.execute(
            "UPDATE orch_teams SET leader_agent = ?2 WHERE id = ?1",
            params![team_id, leader],
        )?;
        if changed == 0 {
            return Err(DbError::TeamNotFound(team_id.to_string()));
        }
        // Líder fora do time não tem como receber a seta de início.
        if is_placed_in(&tx, team_id, leader)? {
            set_start_edge(&tx, team_id, leader)?;
        } else {
            clear_start_edge(&tx, team_id)?;
        }
        let team = fetch_team(&tx, team_id)?;
        tx.commit()?;
        Ok(team)
    }

    // "Automático": o time deixa de ter líder gravado e a ligação de início sai; o líder passa a vir da composição.
    pub fn clear_team_leader(&self, team_id: &str) -> Result<Team, DbError> {
        let mut conn = self.conn()?;
        let tx = conn.transaction()?;
        let changed = tx.execute(
            "UPDATE orch_teams SET leader_agent = NULL WHERE id = ?1",
            params![team_id],
        )?;
        if changed == 0 {
            return Err(DbError::TeamNotFound(team_id.to_string()));
        }
        clear_start_edge(&tx, team_id)?;
        let team = fetch_team(&tx, team_id)?;
        tx.commit()?;
        Ok(team)
    }

    // Só preenche time sem líder: o líder já gravado nunca muda por aqui. O menor índice no elenco vence,
    // a mesma ordem que o interpretador usava para escolher o líder pela camada planejar.
    pub fn fill_missing_team_leaders(&self, roster: &[String]) -> Result<(), DbError> {
        let mut conn = self.conn()?;
        let tx = conn.transaction()?;
        let candidates: Vec<(String, String)> = {
            let mut statement = tx.prepare(
                "SELECT p.team_id, p.agent_id FROM orch_placements p \
                 JOIN orch_layers l ON l.id = p.layer_id \
                 JOIN orch_teams t ON t.id = p.team_id \
                 WHERE t.leader_agent IS NULL AND l.kind = 'planejar' \
                   AND NOT EXISTS (SELECT 1 FROM orch_flow_edges e \
                                   WHERE e.team_id = t.id AND e.from_node = ?1)",
            )?;
            let rows =
                statement.query_map(params![FLOW_START], |row| Ok((row.get(0)?, row.get(1)?)))?;
            rows.collect::<Result<_, _>>()?
        };
        let mut chosen: Vec<(String, usize, String)> = Vec::new();
        for (team_id, agent_id) in candidates {
            let Some(rank) = roster.iter().position(|id| *id == agent_id) else {
                continue;
            };
            match chosen.iter_mut().find(|(team, _, _)| *team == team_id) {
                Some(entry) => {
                    if rank < entry.1 {
                        entry.1 = rank;
                        entry.2 = agent_id;
                    }
                }
                None => chosen.push((team_id, rank, agent_id)),
            }
        }
        for (team_id, _, agent_id) in chosen {
            tx.execute(
                "UPDATE orch_teams SET leader_agent = ?2 WHERE id = ?1 AND leader_agent IS NULL",
                params![team_id, agent_id],
            )?;
            set_start_edge(&tx, &team_id, &agent_id)?;
        }
        tx.commit()?;
        Ok(())
    }

    // Sem instructions no rascunho, o texto gravado fica como está.
    pub fn save_team(&self, draft: &TeamDraft) -> Result<Team, DbError> {
        check_name(&draft.name)?;
        check_instructions(draft.instructions.as_deref().unwrap_or_default())?;
        let mut conn = self.conn()?;
        let tx = conn.transaction()?;
        let id = match &draft.id {
            Some(id) => {
                let changed = tx.execute(
                    "UPDATE orch_teams SET name = ?2, instructions = COALESCE(?3, instructions) WHERE id = ?1",
                    params![id, draft.name, draft.instructions],
                )?;
                if changed == 0 {
                    return Err(DbError::TeamNotFound(id.clone()));
                }
                id.clone()
            }
            None => insert_team(&tx, draft)?,
        };
        let team = fetch_team(&tx, &id)?;
        tx.commit()?;
        Ok(team)
    }

    // Os agentes do time ficam sem posição (continuam no elenco) e seus cards, de todos os projetos,
    // passam ao sucessor, tudo na mesma transação que remove o time e, com ele, o líder do time.
    pub fn delete_team(
        &self,
        id: &str,
        successor: &Agent,
        successor_name: &str,
        agent_name: impl Fn(&Agent) -> String,
        time: u64,
    ) -> Result<Vec<FeedNote>, DbError> {
        let mut conn = self.conn()?;
        let tx = conn.transaction()?;
        if !team_exists(&tx, id)? {
            return Err(DbError::TeamNotFound(id.to_string()));
        }
        let mut statement = tx
            .prepare("SELECT agent_id FROM orch_placements WHERE team_id = ?1 ORDER BY agent_id")?;
        let placed: Vec<String> = statement
            .query_map(params![id], |row| row.get(0))?
            .collect::<rusqlite::Result<_>>()?;
        drop(statement);
        let mut notes = Vec::new();
        for stored in placed {
            let Some(agent) = Agent::from_stored(&stored) else {
                continue;
            };
            notes.extend(hand_over_cards(
                &tx,
                None,
                &agent,
                &agent_name(&agent),
                successor,
                successor_name,
                time,
            )?);
        }
        tx.execute(
            "DELETE FROM orch_placements WHERE team_id = ?1",
            params![id],
        )?;
        tx.execute("DELETE FROM orch_teams WHERE id = ?1", params![id])?;
        tx.commit()?;
        Ok(notes)
    }
}
