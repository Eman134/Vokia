use rusqlite::{params, Connection};

use crate::agents::Team;
use crate::events::Agent;

use super::activity_texts::ActivityTexts;
use super::agent_cards::{may_reassign, responsible_change_text};
use super::cards::{activity_entry, find_card, normalize_public_id};
use super::constants::{BACKLOG_LABEL_MAX_CHARS, GIT_REF_KINDS, IN_PROGRESS_LABEL, PLANNING_LABELS, USER_OWNER};
use super::model::{CardOutcome, GitRefLinkInput, Link};
use super::plans::validate_item;
use super::rows::{ensure_project, to_json};
use super::super::connection::Db;
use super::super::error::DbError;

// Mesma regra do normalizeTag do front: espaços colapsados e minúsculas, para comparar etiquetas.
pub(super) fn label_key(raw: &str) -> String {
    raw.split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .to_lowercase()
}

pub(super) fn running_tags(tags: &[String]) -> Vec<String> {
    let mut next: Vec<String> = tags
        .iter()
        .filter(|tag| {
            let key = label_key(tag);
            !PLANNING_LABELS.contains(&key.as_str())
        })
        .cloned()
        .collect();
    if !next.iter().any(|tag| label_key(tag) == IN_PROGRESS_LABEL) {
        next.push(IN_PROGRESS_LABEL.to_string());
    }
    next
}

pub(super) fn normalized_label(raw: &str) -> Result<String, DbError> {
    let label = label_key(raw);
    if (1..=BACKLOG_LABEL_MAX_CHARS).contains(&label.chars().count()) {
        Ok(label)
    } else {
        Err(DbError::BacklogLabelLength)
    }
}

pub(super) fn write_tags(conn: &Connection, project_id: i64, item_id: &str, tags: &[String]) -> Result<(), DbError> {
    let json = to_json(item_id, "tags", &tags)?;
    conn.execute(
        "UPDATE backlog_items SET tags = ?3 WHERE project_id = ?1 AND id = ?2",
        params![project_id, item_id, json],
    )?;
    Ok(())
}

pub(super) fn normalized_git_ref_link(input: &GitRefLinkInput) -> Result<Link, DbError> {
    let kind = input.kind.trim().to_ascii_lowercase();
    if !GIT_REF_KINDS.contains(&kind.as_str()) {
        return Err(DbError::InvalidGitRefKind(input.kind.clone()));
    }
    let ref_id = input.ref_id.trim();
    if ref_id.is_empty() {
        return Err(DbError::EmptyGitRef);
    }
    let label = input
        .label
        .as_deref()
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .unwrap_or(ref_id)
        .to_string();
    let url = input
        .url
        .as_deref()
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .map(str::to_string);
    Ok(Link {
        id: format!("{kind}:{ref_id}"),
        label,
        kind: Some(kind),
        url,
    })
}

pub(super) fn write_links(conn: &Connection, project_id: i64, item_id: &str, links: &[Link]) -> Result<(), DbError> {
    let json = to_json(item_id, "links", &links)?;
    conn.execute(
        "UPDATE backlog_items SET links = ?3 WHERE project_id = ?1 AND id = ?2",
        params![project_id, item_id, json],
    )?;
    Ok(())
}
impl Db {

    pub fn add_backlog_label(&self, project_id: i64, item_id: &str, label: &str) -> Result<(), DbError> {
        let label = normalized_label(label)?;
        let conn = self.conn()?;
        ensure_project(&conn, project_id)?;
        let item = find_card(&conn, project_id, item_id)?;
        validate_item(&item)?;
        if item.tags.iter().any(|tag| label_key(tag) == label) {
            return Err(DbError::DuplicateBacklogLabel(label));
        }
        let mut tags = item.tags;
        tags.push(label);
        write_tags(&conn, project_id, item_id, &tags)
    }

    pub fn remove_backlog_label(&self, project_id: i64, item_id: &str, label: &str) -> Result<(), DbError> {
        let label = label_key(label);
        let conn = self.conn()?;
        ensure_project(&conn, project_id)?;
        let item = find_card(&conn, project_id, item_id)?;
        validate_item(&item)?;
        if !item.tags.iter().any(|tag| label_key(tag) == label) {
            return Err(DbError::BacklogLabelNotFound(label));
        }
        let tags: Vec<String> = item
            .tags
            .into_iter()
            .filter(|tag| label_key(tag) != label)
            .collect();
        write_tags(&conn, project_id, item_id, &tags)
    }

    pub fn link_git_ref(
        &self,
        project_id: i64,
        item_id: &str,
        input: &GitRefLinkInput,
    ) -> Result<Link, DbError> {
        let link = normalized_git_ref_link(input)?;
        let conn = self.conn()?;
        ensure_project(&conn, project_id)?;
        let item = find_card(&conn, project_id, item_id)?;
        validate_item(&item)?;
        if item.links.iter().any(|existing| existing.id == link.id) {
            return Err(DbError::DuplicateGitRef(link.id.clone()));
        }
        let mut links = item.links;
        links.push(link.clone());
        write_links(&conn, project_id, item_id, &links)?;
        Ok(link)
    }

    pub fn unlink_git_ref(
        &self,
        project_id: i64,
        item_id: &str,
        link_id: &str,
    ) -> Result<(), DbError> {
        let link_id = link_id.trim();
        if link_id.is_empty() {
            return Err(DbError::EmptyGitRef);
        }
        let conn = self.conn()?;
        ensure_project(&conn, project_id)?;
        let item = find_card(&conn, project_id, item_id)?;
        validate_item(&item)?;
        if !item.links.iter().any(|existing| existing.id == link_id) {
            return Err(DbError::GitRefNotFound(link_id.to_string()));
        }
        let links: Vec<Link> = item
            .links
            .into_iter()
            .filter(|existing| existing.id != link_id)
            .collect();
        write_links(&conn, project_id, item_id, &links)
    }

    // Requester None é a interface do usuário, que tem permissão global como o Ember.
    pub fn set_backlog_responsible(
        &self,
        project_id: i64,
        item_id: &str,
        agent: &Agent,
        team: &Team,
        requester: Option<&Agent>,
    ) -> Result<CardOutcome, DbError> {
        if team.profile(agent).is_none() {
            return Err(DbError::ResponsibleOutsideTeam(agent.to_string()));
        }
        let mut conn = self.conn()?;
        let tx = conn.transaction()?;
        ensure_project(&tx, project_id)?;
        let mut item = find_card(&tx, project_id, item_id)?;
        validate_item(&item)?;
        if item.who == agent.as_str() {
            return Ok(CardOutcome::Unchanged);
        }
        let unassigned = item.who == USER_OWNER || item.who == Agent::ember().as_str();
        if !unassigned && !may_reassign(requester, &item.who) {
            return Err(DbError::ResponsibleNotAllowed(item.id));
        }
        let text = responsible_change_text(&ActivityTexts::of(&tx)?, team, requester, &item.who, agent, unassigned);
        item.activity
            .push(activity_entry(&item.id, item.activity.len() + 1, text));
        tx.execute(
            "UPDATE backlog_items SET who = ?3, activity = ?4 WHERE project_id = ?1 AND id = ?2",
            params![
                project_id,
                item_id,
                agent.as_str(),
                to_json(item_id, "activity", &item.activity)?,
            ],
        )?;
        tx.commit()?;
        Ok(CardOutcome::Updated)
    }

    pub fn set_backlog_public_id(
        &self,
        project_id: i64,
        item_id: &str,
        public_id: &str,
    ) -> Result<(), DbError> {
        let Some(normalized) = normalize_public_id(public_id) else {
            return Ok(());
        };
        let conn = self.conn()?;
        ensure_project(&conn, project_id)?;
        conn.execute(
            "UPDATE backlog_items SET public_id = ?3 WHERE project_id = ?1 AND id = ?2",
            params![project_id, item_id, normalized],
        )?;
        Ok(())
    }
}
