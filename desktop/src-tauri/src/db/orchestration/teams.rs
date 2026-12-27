use rusqlite::params;

use crate::agents::Agent;

use super::checks::{check_instructions, check_name};
use super::constants::{is_orchestrator, FLOW_START};
use super::drafts::TeamDraft;
use super::model::Team;
use super::queries::{active_project_id, fetch_team, is_placed_in, team_exists};
use super::super::agent_removal::{hand_over_cards, FeedNote};
use super::super::connection::Db;
use super::super::error::DbError;
use super::team_flow::{clear_start_edge, set_start_edge};
use super::writes::insert_team;

impl Db {
    pub fn set_team_leader(&self, team_id: &str, leader: &str) -> Result<Team, DbError> {
        let conn = self.conn()?;
        let pid = active_project_id(&conn)?.ok_or(DbError::NoSelectedProject)?;
        drop(conn);
        self.set_team_leader_for_project(pid, team_id, leader)
    }

    pub fn set_team_leader_for_project(
        &self,
        project_id: i64,
        team_id: &str,
        leader: &str,
    ) -> Result<Team, DbError> {
        if is_orchestrator(leader) {
            return Err(DbError::OrchestratorNotLeader);
        }
        let mut conn = self.conn()?;
        let tx = conn.transaction()?;
        let changed = tx.execute(
            "UPDATE orch_teams SET leader_agent = ?3 WHERE project_id = ?1 AND id = ?2",
            params![project_id, team_id, leader],
        )?;
        if changed == 0 {
            return Err(DbError::TeamNotFound(team_id.to_string()));
        }
        if is_placed_in(&tx, project_id, team_id, leader)? {
            set_start_edge(&tx, project_id, team_id, leader)?;
        } else {
            clear_start_edge(&tx, project_id, team_id)?;
        }
        let team = fetch_team(&tx, project_id, team_id)?;
        tx.commit()?;
        Ok(team)
    }

    pub fn clear_team_leader(&self, team_id: &str) -> Result<Team, DbError> {
        let conn = self.conn()?;
        let pid = active_project_id(&conn)?.ok_or(DbError::NoSelectedProject)?;
        drop(conn);
        self.clear_team_leader_for_project(pid, team_id)
    }

    pub fn clear_team_leader_for_project(
        &self,
        project_id: i64,
        team_id: &str,
    ) -> Result<Team, DbError> {
        let mut conn = self.conn()?;
        let tx = conn.transaction()?;
        let changed = tx.execute(
            "UPDATE orch_teams SET leader_agent = NULL WHERE project_id = ?1 AND id = ?2",
            params![project_id, team_id],
        )?;
        if changed == 0 {
            return Err(DbError::TeamNotFound(team_id.to_string()));
        }
        clear_start_edge(&tx, project_id, team_id)?;
        let team = fetch_team(&tx, project_id, team_id)?;
        tx.commit()?;
        Ok(team)
    }

    pub fn fill_missing_team_leaders(&self, roster: &[String]) -> Result<(), DbError> {
        let conn = self.conn()?;
        let Some(pid) = active_project_id(&conn)? else {
            return Ok(());
        };
        drop(conn);
        self.fill_missing_team_leaders_for_project(pid, roster)
    }

    pub fn fill_missing_team_leaders_for_project(
        &self,
        project_id: i64,
        roster: &[String],
    ) -> Result<(), DbError> {
        let mut conn = self.conn()?;
        let tx = conn.transaction()?;
        let candidates: Vec<(String, String)> = {
            let mut statement = tx.prepare_cached(
                "SELECT p.team_id, p.agent_id FROM orch_placements p \
                 JOIN orch_layers l ON l.project_id = p.project_id AND l.id = p.layer_id \
                 JOIN orch_teams t ON t.project_id = p.project_id AND t.id = p.team_id \
                 WHERE p.project_id = ?1 AND t.leader_agent IS NULL AND l.kind = 'planejar' \
                   AND NOT EXISTS (SELECT 1 FROM orch_flow_edges e \
                                   WHERE e.project_id = p.project_id AND e.team_id = t.id AND e.from_node = ?2)",
            )?;
            let rows = statement
                .query_map(params![project_id, FLOW_START], |row| Ok((row.get(0)?, row.get(1)?)))?;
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
                "UPDATE orch_teams SET leader_agent = ?3 \
                 WHERE project_id = ?1 AND id = ?2 AND leader_agent IS NULL",
                params![project_id, team_id, agent_id],
            )?;
            set_start_edge(&tx, project_id, &team_id, &agent_id)?;
        }
        tx.commit()?;
        Ok(())
    }

    pub fn save_team(&self, draft: &TeamDraft) -> Result<Team, DbError> {
        let conn = self.conn()?;
        let pid = active_project_id(&conn)?.ok_or(DbError::NoSelectedProject)?;
        drop(conn);
        self.save_team_for_project(pid, draft)
    }

    pub fn save_team_for_project(
        &self,
        project_id: i64,
        draft: &TeamDraft,
    ) -> Result<Team, DbError> {
        check_name(&draft.name)?;
        check_instructions(draft.instructions.as_deref().unwrap_or_default())?;
        let mut conn = self.conn()?;
        let tx = conn.transaction()?;
        let id = match &draft.id {
            Some(id) => {
                let changed = tx.execute(
                    "UPDATE orch_teams SET name = ?3, instructions = COALESCE(?4, instructions) \
                     WHERE project_id = ?1 AND id = ?2",
                    params![project_id, id, draft.name, draft.instructions],
                )?;
                if changed == 0 {
                    return Err(DbError::TeamNotFound(id.clone()));
                }
                id.clone()
            }
            None => insert_team(&tx, project_id, draft)?,
        };
        let team = fetch_team(&tx, project_id, &id)?;
        tx.commit()?;
        Ok(team)
    }

    pub fn delete_team(
        &self,
        id: &str,
        successor: &Agent,
        successor_name: &str,
        agent_name: impl Fn(&Agent) -> String,
        time: u64,
    ) -> Result<Vec<FeedNote>, DbError> {
        let conn = self.conn()?;
        let pid = active_project_id(&conn)?.ok_or(DbError::NoSelectedProject)?;
        drop(conn);
        self.delete_team_for_project(pid, id, successor, successor_name, agent_name, time)
    }

    pub fn delete_team_for_project(
        &self,
        project_id: i64,
        id: &str,
        successor: &Agent,
        successor_name: &str,
        agent_name: impl Fn(&Agent) -> String,
        time: u64,
    ) -> Result<Vec<FeedNote>, DbError> {
        let mut conn = self.conn()?;
        let tx = conn.transaction()?;
        if !team_exists(&tx, project_id, id)? {
            return Err(DbError::TeamNotFound(id.to_string()));
        }
        let mut statement = tx.prepare_cached(
            "SELECT agent_id FROM orch_placements WHERE project_id = ?1 AND team_id = ?2 ORDER BY agent_id",
        )?;
        let placed: Vec<String> = statement
            .query_map(params![project_id, id], |row| row.get(0))?
            .collect::<rusqlite::Result<_>>()?;
        drop(statement);
        let mut notes = Vec::new();
        for stored in placed {
            let Some(agent) = Agent::from_stored(&stored) else {
                continue;
            };
            notes.extend(hand_over_cards(
                &tx,
                Some(project_id),
                &agent,
                &agent_name(&agent),
                successor,
                successor_name,
                time,
            )?);
        }
        tx.execute(
            "DELETE FROM orch_placements WHERE project_id = ?1 AND team_id = ?2",
            params![project_id, id],
        )?;
        tx.execute(
            "DELETE FROM orch_teams WHERE project_id = ?1 AND id = ?2",
            params![project_id, id],
        )?;
        tx.commit()?;
        Ok(notes)
    }
}
