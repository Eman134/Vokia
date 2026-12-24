use rusqlite::{params, Connection, OptionalExtension};

use super::activity_texts::ActivityTexts;
use super::cards::{activity_entry, ensure_title_free, find_card, fresh_card, insert_card, next_card_id};
use super::constants::{DEFAULT_COLUMN, IN_PROGRESS_LABEL, LINKED_PLAN, ORIGIN_USER, PLANNING_LABELS, PROPOSED_PLAN, USER_CARD_TYPE, USER_CREATED_TEXT, USER_OWNER};
use super::labels::label_key;
use super::model::{BacklogItem, CardDraft, ItemPlanInput};
use super::plans::{is_blank, write_item_plan};
use super::rows::{ensure_project, upsert_item};
use super::super::connection::Db;
use super::super::error::DbError;

struct SourcePlan {
    proposal: String,
    agent: Option<String>,
}

// Etiquetas de fase do fluxo (triagem, plano pronto, em andamento) descrevem a execução, não o card.
fn is_content_tag(tag: &str) -> bool {
    let key = label_key(tag);
    key != IN_PROGRESS_LABEL && !PLANNING_LABELS.contains(&key.as_str())
}

fn source_plan(conn: &Connection, project_id: i64, item_id: &str) -> Result<Option<SourcePlan>, DbError> {
    let saved: Option<(Option<String>, Option<String>)> = conn
        .query_row(
            "SELECT text, agent FROM item_plans WHERE project_id = ?1 AND item_id = ?2 AND state IN (?3, ?4)",
            params![project_id, item_id, PROPOSED_PLAN, LINKED_PLAN],
            |row| Ok((row.get(0)?, row.get(1)?)),
        )
        .optional()?;
    Ok(saved.and_then(|(text, agent)| {
        text.filter(|text| !is_blank(text))
            .map(|proposal| SourcePlan { proposal, agent })
    }))
}

// "Título (cópia)", "Título (cópia 2)"...: o primeiro nome que não repete card aberto.
fn free_copy_title(conn: &Connection, project_id: i64, title: &str, suffix: &str) -> Result<String, DbError> {
    let mut attempt = 1u32;
    loop {
        let label = if attempt == 1 { suffix.to_string() } else { format!("{suffix} {attempt}") };
        let candidate = format!("{} ({label})", title.trim());
        match ensure_title_free(conn, project_id, &candidate) {
            Ok(()) => return Ok(candidate),
            Err(DbError::DuplicateCardTitle(_)) => attempt += 1,
            Err(error) => return Err(error),
        }
    }
}

fn copied_card(source: &BacklogItem, id: &str, title: String, created: String) -> BacklogItem {
    let draft = CardDraft {
        title,
        kind: USER_CARD_TYPE,
        owner: USER_OWNER,
        description: source.description.clone(),
        origin: ORIGIN_USER,
        activity: vec![activity_entry(id, 1, created)],
        links: Vec::new(),
    };
    let mut card = fresh_card(id, draft);
    card.tags = source.tags.iter().filter(|tag| is_content_tag(tag)).cloned().collect();
    card.priority = source.priority.clone();
    card.estimate = source.estimate.clone();
    card.effort = source.effort;
    card.criteria = source
        .criteria
        .iter()
        .cloned()
        .map(|mut criterion| {
            criterion.done = false;
            criterion.blocked = false;
            criterion.blocked_reason = None;
            criterion
        })
        .collect();
    card
}

impl Db {
    // Copia o conteúdo do card (título, descrição, etiquetas, critérios desmarcados, esforço e plano como proposto).
    // Execução, worktree, conversa, refs de git e sprint ficam de fora; o novo card nasce em Backlog.
    pub fn duplicate_backlog_item(&self, project_id: i64, item_id: &str, copy_suffix: &str) -> Result<BacklogItem, DbError> {
        let mut conn = self.conn()?;
        let tx = conn.transaction()?;
        ensure_project(&tx, project_id)?;
        let source = find_card(&tx, project_id, item_id)?;
        let plan = source_plan(&tx, project_id, &source.id)?;
        let title = free_copy_title(&tx, project_id, &source.title, copy_suffix)?;
        let (id, position) = next_card_id(&tx, project_id, &title)?;
        let card = copied_card(&source, &id, title, ActivityTexts::of(&tx)?.text(USER_CREATED_TEXT));
        insert_card(&tx, project_id, &card, position)?;
        upsert_item(&tx, project_id, &card)?;
        if let Some(plan) = plan {
            let input = ItemPlanInput {
                state: PROPOSED_PLAN.to_string(),
                proposal: Some(plan.proposal),
                plan: None,
                agent: plan.agent,
                public_id: None,
            };
            write_item_plan(&tx, project_id, &id, &input)?;
            // Salvar o plano leva o card para Ready; a cópia volta ao Backlog.
            tx.execute(
                "UPDATE backlog_items SET \"column\" = ?3 WHERE project_id = ?1 AND id = ?2",
                params![project_id, id, DEFAULT_COLUMN],
            )?;
        }
        let stored = find_card(&tx, project_id, &id)?;
        tx.commit()?;
        Ok(stored)
    }
}
