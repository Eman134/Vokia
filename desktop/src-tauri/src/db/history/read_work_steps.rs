use super::super::connection::Db;
use super::super::error::DbError;
use super::super::work_steps::TurnWorkStepsRecord;
use super::model::{HistoryReadQuery, HistoryReadResponse};
use super::read_pack::pack_work_steps;
use super::HISTORY_READ_MAX_TOTAL_CHARS;

const WORK_STEPS_CANDIDATE_BATCH: usize = 20;
// Folga deixada ao forçar o primeiro bloco quando nem ele coube no orçamento reservado.
const FIRST_BLOCK_HEADROOM_CHARS: usize = 2_000;

// Lote de blocos `[work steps]` candidatos e o cursor próprio deles.
pub(super) struct WorkStepsPage {
    candidates: Vec<TurnWorkStepsRecord>,
    db_has_more: bool,
    offset: usize,
}

impl WorkStepsPage {
    pub(super) fn load(
        db: &Db,
        query: &HistoryReadQuery,
        agent: Option<&str>,
        card: Option<&str>,
    ) -> Result<Self, DbError> {
        let offset = query.work_steps_offset;
        if !query.include_work_steps {
            return Ok(Self { candidates: Vec::new(), db_has_more: false, offset });
        }
        let (candidates, db_has_more) =
            db.list_history_work_steps(query.project_id, agent, card, WORK_STEPS_CANDIDATE_BATCH, offset)?;
        Ok(Self { candidates, db_has_more, offset })
    }

    pub(super) fn is_empty(&self) -> bool {
        self.candidates.is_empty()
    }

    pub(super) fn pack(&self, response: &mut HistoryReadResponse, budget: usize) {
        pack_work_steps(response, &self.candidates, self.db_has_more, self.offset, budget);
    }

    // Bloco no teto de 4.000 chars com escapes JSON pode não caber no orçamento reservado: força o primeiro.
    pub(super) fn pack_at_least_one(&self, response: &mut HistoryReadResponse, budget: usize) {
        self.pack(response, budget);
        if response.work_steps.is_empty() {
            let more = self.candidates.len() > 1 || self.db_has_more;
            let budget = HISTORY_READ_MAX_TOTAL_CHARS.saturating_sub(FIRST_BLOCK_HEADROOM_CHARS);
            pack_work_steps(response, &self.candidates[..1], more, self.offset, budget);
        }
    }

    // Sobra do teto de 16.000 chars depois das mensagens vira mais blocos.
    pub(super) fn top_up(&self, response: &mut HistoryReadResponse) {
        if !self.is_empty() && response.work_steps.len() < self.candidates.len() {
            self.pack(response, HISTORY_READ_MAX_TOTAL_CHARS);
        }
    }
}
