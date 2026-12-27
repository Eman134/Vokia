use rusqlite::{params, Connection, OptionalExtension};

use crate::agents::canonical_agent_id;
use crate::events::Agent;
use crate::orchestration::stages::plan_script_refusal;
use crate::plan_proposal::{parse_proposal, PlanDraft, PlanLot};

use super::cards::{activity_entry, board_column, find_card, fresh_card, insert_card, next_card_id, normalize_public_id, normalized_title, push_card_activity};
use super::activity_texts::ActivityTexts;
use super::constants::{BOARD_COLUMNS, DEFAULT_COLUMN, EMPTY_PLAN, IN_PROGRESS_COLUMN, ITEM_STATES, ITEM_TYPES, ITEM_WITH_ERROR, LINKED_PLAN, LINKED_PLAN_REQUIRED, MICRO_TASK_STATUSES, ORIGINS, ORIGIN_AGENT, ORIGIN_USER, PLAN_IMPORTED_TEXT, PROPOSAL_REQUIRED, PROPOSED_PLAN, READY_COLUMN, ROTEIRO_REFUSED_NOTE, USER_CARD_TYPE, USER_OWNER};
use super::model::{BacklogItem, CardDraft, ItemPlanInput, LinkedPlan};
use super::plan_cards::{create_plan_cards, refresh_parent_of, sync_plan_cards};
use super::plan_stages::{is_unstarted, plan_stage_number};
use super::rows::{ensure_project, read_item};
use super::sql::{ITEM_COLUMNS, UPSERT_PLAN_SQL};
use super::super::artifacts::{
    artifact_id, artifact_updated_at, delete_artifact, read_plan_artifact, replace_artifact, upsert_artifact_row, upsert_plan_criteria, Artifact, ArtifactCriterion,
};
use super::super::connection::Db;
use super::super::error::DbError;
use super::super::orchestration::read_snapshot;

pub(super) fn write_item_plan(
    conn: &Connection,
    project_id: i64,
    item_id: &str,
    plan: &ItemPlanInput,
) -> Result<(), DbError> {
    let item = find_card(conn, project_id, item_id)?;
    let previous = saved_plan_state(conn, project_id, item_id)?;
    let was_linked = previous.as_deref() == Some(LINKED_PLAN);
    if plan.state == EMPTY_PLAN {
        conn.execute(
            "DELETE FROM item_plans WHERE project_id = ?1 AND item_id = ?2",
            params![project_id, item_id],
        )?;
        // Descartar a proposta apaga o plano; desvincular um plano aceito o mantém (D3).
        if previous.as_deref() == Some(PROPOSED_PLAN) {
            delete_artifact(conn, project_id, item_id)?;
        }
        return Ok(());
    }
    let linked = plan.plan.as_ref();
    let own_plan = match linked {
        Some(linked) => linked.id == item_id || !card_exists(conn, project_id, &linked.id)?,
        None => true,
    };
    let proposal = plan.proposal.as_deref().filter(|text| !is_blank(text));
    let draft = proposal.filter(|_| own_plan).map(parse_proposal);
    let refusal = match &draft {
        Some(draft) if plan.state == LINKED_PLAN => roteiro_refusal(conn, &item, draft)?,
        _ => None,
    };
    conn.execute(
        UPSERT_PLAN_SQL,
        params![
            project_id,
            item_id,
            plan.state,
            plan.proposal,
            linked.map(|linked| if draft.is_some() { item_id } else { linked.id.as_str() }),
            linked.map(|linked| linked.name.as_str()),
            linked.map(|linked| linked.meta.as_str()),
            plan.agent.as_deref().map(canonical_agent_id),
        ],
    )?;
    if let Some(code) = plan
        .public_id
        .as_deref()
        .and_then(normalize_public_id)
        .or_else(|| {
            linked
                .filter(|l| l.id != item_id && !l.id.starts_with("plano-") && l.id.len() <= 12)
                .and_then(|l| normalize_public_id(&l.id))
        })
    {
        conn.execute(
            "UPDATE backlog_items SET public_id = ?3 WHERE project_id = ?1 AND id = ?2",
            params![project_id, item_id, code],
        )?;
    }
    if let (Some(text), Some(draft)) = (proposal, &draft) {
        let author = plan.agent.as_deref();
        if plan.state == PROPOSED_PLAN {
            replace_artifact(conn, project_id, item_id, &item.title, text, author, draft)?;
        } else {
            validate_item(&item)?;
            let saved = read_plan_artifact(conn, project_id, &artifact_id(item_id))?;
            let rewritten = was_linked && saved.as_ref().is_some_and(|plan| plan.detail != text);
            if saved.is_none() {
                replace_artifact(conn, project_id, item_id, &item.title, text, author, draft)?;
            } else if rewritten {
                upsert_artifact_row(conn, project_id, item_id, &item.title, text, author, draft)?;
                upsert_plan_criteria(conn, project_id, &artifact_id(item_id), draft, true)?;
            }
            match refusal {
                Some(motive) => push_card_activity(conn, project_id, item_id, format!("{ROTEIRO_REFUSED_NOTE}: {motive}"))?,
                None if rewritten => sync_plan_cards(conn, project_id, &item, author, draft)?,
                None => create_plan_cards(conn, project_id, &item, author, draft)?,
            }
        }
    }
    if item.column.as_deref().unwrap_or(DEFAULT_COLUMN) == DEFAULT_COLUMN {
        conn.execute(
            "UPDATE backlog_items SET \"column\" = ?3 WHERE project_id = ?1 AND id = ?2",
            params![project_id, item_id, READY_COLUMN],
        )?;
        refresh_parent_of(conn, project_id, item_id)?;
    }
    Ok(())
}

fn saved_plan_state(conn: &Connection, project_id: i64, item_id: &str) -> Result<Option<String>, DbError> {
    Ok(conn
        .query_row(
            "SELECT state FROM item_plans WHERE project_id = ?1 AND item_id = ?2",
            params![project_id, item_id],
            |row| row.get(0),
        )
        .optional()?)
}

// Quem começa a execução de um plano proposto é a aprovação do usuário, não o agente movendo o card.
pub(super) fn ensure_plan_accepted(conn: &Connection, project_id: i64, item_id: &str, column: &str) -> Result<(), DbError> {
    let proposed = column == IN_PROGRESS_COLUMN && saved_plan_state(conn, project_id, item_id)?.as_deref() == Some(PROPOSED_PLAN);
    if proposed {
        return Err(DbError::PlanNotApproved(item_id.to_string()));
    }
    Ok(())
}

pub(super) fn is_blank(text: &str) -> bool {
    text.trim().is_empty()
}

// O resumo (meta) é opcional: vincular não depende de como o plano foi escrito.
pub(super) fn is_complete_plan(plan: &LinkedPlan) -> bool {
    !is_blank(&plan.id) && !is_blank(&plan.name)
}

pub(super) fn validate_item(item: &BacklogItem) -> Result<(), DbError> {
    if item.error.is_some() {
        return Err(DbError::BacklogItemData {
            item_id: item.id.clone(),
            reason: ITEM_WITH_ERROR.to_string(),
        });
    }
    if !ORIGINS.contains(&item.origin.as_str()) {
        return Err(DbError::InvalidBacklogOrigin(item.origin.clone()));
    }
    if !ITEM_TYPES.contains(&item.kind.as_str()) {
        return Err(DbError::InvalidBacklogType(item.kind.clone()));
    }
    if !ITEM_STATES.contains(&item.state.as_str()) {
        return Err(DbError::InvalidBacklogState(item.state.clone()));
    }
    if let Some(column) = item.column.as_deref() {
        if !BOARD_COLUMNS.contains(&column) {
            return Err(DbError::InvalidBacklogColumn(column.to_string()));
        }
    }
    if let Some(task) = item
        .micro
        .iter()
        .find(|task| !MICRO_TASK_STATUSES.contains(&task.status.as_str()))
    {
        return Err(DbError::InvalidMicroTaskStatus(task.status.clone()));
    }
    Ok(())
}

pub(super) fn validate_plan(plan: &ItemPlanInput) -> Result<(), DbError> {
    if plan.state == EMPTY_PLAN {
        return Ok(());
    }
    if let Some(agent) = plan.agent.as_deref() {
        if Agent::from_stored(agent).is_none() {
            return Err(DbError::InvalidPlanAgent(agent.to_string()));
        }
    }
    match plan.state.as_str() {
        PROPOSED_PLAN if plan.proposal.as_deref().is_none_or(is_blank) => {
            Err(DbError::InvalidBacklogPlan(PROPOSAL_REQUIRED))
        }
        PROPOSED_PLAN => Ok(()),
        LINKED_PLAN if !plan.plan.as_ref().is_some_and(is_complete_plan) => {
            Err(DbError::InvalidBacklogPlan(LINKED_PLAN_REQUIRED))
        }
        LINKED_PLAN => Ok(()),
        _ => Err(DbError::InvalidPlanState(plan.state.clone())),
    }
}

// Ids derivados do plano tornam a criação idempotente: aceitar de novo não duplica nem altera etapas.
// Plano de card com flow: quem de cada etapa precisa ser do flow e a ordem não pode pular camada obrigatória.
// O roteiro fora da ordem do fluxo não impede de vincular: o plano fica gravado, só as etapas não são criadas.
pub(super) fn roteiro_refusal(conn: &Connection, item: &BacklogItem, draft: &PlanDraft) -> Result<Option<String>, DbError> {
    if let Some(motive) = draft.dependency_refusal() {
        return Ok(Some(motive));
    }
    let snapshot = read_snapshot(conn)?;
    let Some(team) = snapshot
        .teams
        .iter()
        .find(|team| team.leader_agent.as_deref() == Some(item.who.as_str()))
    else {
        return Ok(None);
    };
    let lots: Vec<(u32, Option<&str>)> = draft
        .lots
        .iter()
        .map(|lot| (lot.n, lot.who.as_deref()))
        .collect();
    Ok(plan_script_refusal(&snapshot, team, &lots))
}

fn card_exists(conn: &Connection, project_id: i64, id: &str) -> Result<bool, DbError> {
    Ok(conn.query_row(
        "SELECT EXISTS(SELECT 1 FROM backlog_items WHERE project_id = ?1 AND id = ?2)",
        params![project_id, id],
        |row| row.get(0),
    )?)
}

impl Db {
    // Quem aprova o plano de um card do usuário é o usuário: antes de o card começar, o "vinculado" do agente vira proposta.
    pub fn agent_plan(&self, project_id: i64, item_id: &str, mut plan: ItemPlanInput) -> Result<ItemPlanInput, DbError> {
        if plan.state == EMPTY_PLAN {
            return Ok(plan);
        }
        let item = self.read_card(project_id, item_id)?;
        let unstarted = is_unstarted(item.column.as_deref().unwrap_or(DEFAULT_COLUMN));
        let approved = self.item_plan_state(project_id, item_id)?.as_deref() == Some(LINKED_PLAN);
        // Com o card em execução, regravar o plano aceito acrescenta etapas a ele: não volta a ser proposta.
        if approved && !unstarted && plan.proposal.as_deref().is_some_and(|text| !is_blank(text)) {
            plan.state = LINKED_PLAN.to_string();
            plan.plan.get_or_insert_with(|| LinkedPlan { id: item.id, name: item.title, meta: String::new() });
            return Ok(plan);
        }
        let rewritten = plan.proposal.is_some() && plan.proposal != self.plan_proposal_text(project_id, item_id)?;
        if plan.state == LINKED_PLAN && item.origin != ORIGIN_AGENT && unstarted && (!approved || rewritten) {
            plan.state = PROPOSED_PLAN.to_string();
            plan.plan = None;
        }
        Ok(plan)
    }

    // Devolve true quando este pedido aprova o plano (passa a vinculado); regravar um plano já aceito não aprova de novo.
    pub fn save_item_plan(
        &self,
        project_id: i64,
        item_id: &str,
        plan: &ItemPlanInput,
    ) -> Result<bool, DbError> {
        validate_plan(plan)?;
        let mut conn = self.conn()?;
        let tx = conn.transaction()?;
        ensure_project(&tx, project_id)?;
        let previous = saved_plan_state(&tx, project_id, item_id)?;
        write_item_plan(&tx, project_id, item_id, plan)?;
        tx.commit()?;
        Ok(plan.state == LINKED_PLAN && previous.as_deref() != Some(LINKED_PLAN))
    }

    pub fn has_saved_plan(&self, project_id: i64, item_id: &str) -> Result<bool, DbError> {
        let state = self.item_plan_state(project_id, item_id)?;
        Ok(state.is_some_and(|state| state == PROPOSED_PLAN || state == LINKED_PLAN))
    }

    pub fn has_proposed_plan(&self, project_id: i64, item_id: &str) -> Result<bool, DbError> {
        Ok(self.item_plan_state(project_id, item_id)?.as_deref() == Some(PROPOSED_PLAN))
    }

    pub fn ensure_agent_can_move(&self, project_id: i64, item_id: &str, column: &str) -> Result<(), DbError> {
        let card = self.read_card(project_id, item_id)?;
        ensure_plan_accepted(&*self.read_conn()?, project_id, &card.id, board_column(column)?)
    }

    fn item_plan_state(&self, project_id: i64, item_id: &str) -> Result<Option<String>, DbError> {
        let conn = self.read_conn()?;
        ensure_project(&conn, project_id)?;
        saved_plan_state(&conn, project_id, item_id)
    }

    pub fn plan_proposal_text(&self, project_id: i64, item_id: &str) -> Result<Option<String>, DbError> {
        let conn = self.read_conn()?;
        ensure_project(&conn, project_id)?;
        let proposal: Option<Option<String>> = conn
            .query_row(
                "SELECT text FROM item_plans WHERE project_id = ?1 AND item_id = ?2",
                params![project_id, item_id],
                |row| row.get(0),
            )
            .optional()?;
        Ok(proposal.flatten().filter(|text| !is_blank(text)))
    }

    // Dependências entre as etapas, lidas do plano gravado: número da etapa e números que ela espera.
    pub fn plan_dependencies(&self, project_id: i64, item_id: &str) -> Result<Vec<(u32, Vec<u32>)>, DbError> {
        let conn = self.read_conn()?;
        ensure_project(&conn, project_id)?;
        let plan = read_plan_artifact(&conn, project_id, &artifact_id(item_id))?;
        Ok(plan.map(|plan| parse_proposal(&plan.detail).dependencies()).unwrap_or_default())
    }

    // Lote do plano gravado que a etapa executa: mesmo título primeiro, número do card depois, como assign_child_ids.
    pub fn plan_stage_lot(&self, project_id: i64, item_id: &str, stage: &BacklogItem) -> Result<Option<PlanLot>, DbError> {
        let conn = self.read_conn()?;
        ensure_project(&conn, project_id)?;
        let Some(plan) = read_plan_artifact(&conn, project_id, &artifact_id(item_id))? else {
            return Ok(None);
        };
        let lots = parse_proposal(&plan.detail).lots;
        let by_title = lots
            .iter()
            .position(|lot| lot.title.trim().eq_ignore_ascii_case(stage.title.trim()));
        let by_number = || {
            let number = plan_stage_number(item_id, &stage.id)?;
            lots.iter().position(|lot| lot.n == number)
        };
        Ok(by_title.or_else(by_number).and_then(|index| lots.into_iter().nth(index)))
    }

    // Etapas (#lote) do plano do card, na ordem do plano; etapas arquivadas ficam de fora.
    pub fn plan_stages(&self, project_id: i64, item_id: &str) -> Result<Vec<BacklogItem>, DbError> {
        let conn = self.read_conn()?;
        ensure_project(&conn, project_id)?;
        let prefix = format!("{}.", artifact_id(item_id));
        let mut statement = conn.prepare_cached(&format!(
            "SELECT {ITEM_COLUMNS} FROM backlog_items \
             WHERE project_id = ?1 AND parent = ?2 AND archived_at IS NULL"
        ))?;
        let rows = statement.query_map(params![project_id, item_id], read_item)?;
        let mut stages = rows
            .collect::<rusqlite::Result<Vec<BacklogItem>>>()?
            .into_iter()
            .filter_map(|stage| {
                let number: u32 = stage.id.strip_prefix(&prefix)?.parse().ok()?;
                Some((number, stage))
            })
            .collect::<Vec<_>>();
        stages.sort_by_key(|(number, _)| *number);
        Ok(stages.into_iter().map(|(_, stage)| stage).collect())
    }

    // Um critério por etapa do plano: quem executa marca o da própria etapa ao concluí-la.
    pub fn plan_criteria(&self, project_id: i64, item_id: &str) -> Result<Vec<ArtifactCriterion>, DbError> {
        let conn = self.read_conn()?;
        ensure_project(&conn, project_id)?;
        Ok(read_plan_artifact(&conn, project_id, &artifact_id(item_id))?
            .map(|plan| plan.criteria)
            .unwrap_or_default())
    }

    // Edita o texto de um plano proposto ou aceito sem perder os critérios já marcados.
    // Plano aceito também sincroniza as etapas: existentes são atualizadas, novas inseridas e removidas arquivadas.
    pub fn update_item_plan(
        &self,
        project_id: i64,
        item_id: &str,
        proposal: &str,
        expected_updated_at: Option<i64>,
    ) -> Result<Artifact, DbError> {
        let mut conn = self.conn()?;
        let tx = conn.transaction()?;
        ensure_project(&tx, project_id)?;
        let item = find_card(&tx, project_id, item_id)?;
        let saved = tx
            .query_row(
                "SELECT state, plan_id, agent FROM item_plans WHERE project_id = ?1 AND item_id = ?2",
                params![project_id, item_id],
                |row| {
                    Ok((
                        row.get::<_, String>(0)?,
                        row.get::<_, Option<String>>(1)?,
                        row.get::<_, Option<String>>(2)?,
                    ))
                },
            )
            .optional()?;
        let Some((state, linked_id, agent)) = saved else {
            return Err(DbError::PlanNotFound);
        };
        let own_plan = linked_id.as_deref().is_none_or(|linked| linked == item_id);
        if !own_plan || (state != PROPOSED_PLAN && state != LINKED_PLAN) {
            return Err(DbError::PlanNotFound);
        }
        if is_blank(proposal) {
            return Err(DbError::InvalidBacklogPlan(PROPOSAL_REQUIRED));
        }
        let draft = parse_proposal(proposal);
        let plan_id = artifact_id(item_id);
        if let (Some(expected), Some(current)) =
            (expected_updated_at, artifact_updated_at(&tx, project_id, &plan_id)?)
        {
            if expected != current {
                return Err(DbError::ArtifactConflict(plan_id));
            }
        }
        tx.execute(
            "UPDATE item_plans SET text = ?3 WHERE project_id = ?1 AND item_id = ?2",
            params![project_id, item_id, proposal],
        )?;
        upsert_artifact_row(&tx, project_id, item_id, &item.title, proposal, agent.as_deref(), &draft)?;
        upsert_plan_criteria(&tx, project_id, &plan_id, &draft, true)?;
        if state == LINKED_PLAN {
            validate_item(&item)?;
            sync_plan_cards(&tx, project_id, &item, agent.as_deref(), &draft)?;
        }
        let artifact = read_plan_artifact(&tx, project_id, &plan_id)?.ok_or(DbError::PlanNotFound)?;
        tx.commit()?;
        Ok(artifact)
    }

    // Card e plano proposto nascem na mesma transação: plano recusado não deixa card órfão.
    pub fn import_plan(
        &self,
        project_id: i64,
        title: &str,
        proposal: &str,
        author: Option<&str>,
    ) -> Result<BacklogItem, DbError> {
        let title = normalized_title(title)?;
        if is_blank(proposal) {
            return Err(DbError::InvalidBacklogPlan(PROPOSAL_REQUIRED));
        }
        let plan = ItemPlanInput {
            state: PROPOSED_PLAN.to_string(),
            proposal: Some(proposal.to_string()),
            plan: None,
            agent: author.map(str::to_string),
            public_id: None,
        };
        validate_plan(&plan)?;
        let mut conn = self.conn()?;
        let tx = conn.transaction()?;
        ensure_project(&tx, project_id)?;
        let (id, position) = next_card_id(&tx, project_id, &title)?;
        let draft = CardDraft {
            title,
            kind: USER_CARD_TYPE,
            owner: USER_OWNER,
            description: None,
            origin: ORIGIN_USER,
            activity: vec![activity_entry(&id, 1, ActivityTexts::of(&tx)?.text(PLAN_IMPORTED_TEXT))],
            links: Vec::new(),
        };
        insert_card(&tx, project_id, &fresh_card(&id, draft), position)?;
        write_item_plan(&tx, project_id, &id, &plan)?;
        let stored = find_card(&tx, project_id, &id)?;
        tx.commit()?;
        Ok(stored)
    }
}
