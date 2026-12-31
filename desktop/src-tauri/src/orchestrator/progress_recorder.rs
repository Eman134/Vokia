use std::sync::{Arc, Mutex as StdMutex, MutexGuard, PoisonError};
use std::time::Duration;

use tauri::{AppHandle, Manager};

use crate::claude::TurnActivity;
use crate::db::{Db, DbError, DbState, EphemeralProgress, SegmentPlace};

const SAVE_INTERVAL: Duration = Duration::from_millis(500);
const BLOCK_SEPARATOR: &str = "\n\n";

// Onde o progresso é guardado: no registro do turno da thread ou na linha da conversa do card ou canal.
pub(super) enum ProgressTarget {
    Room(String),
    Conversation(SegmentPlace),
}

#[derive(Default)]
struct RecorderState {
    progress: EphemeralProgress,
    // Linha da conversa, criada na primeira gravação com conteúdo.
    row: Option<i64>,
    save_scheduled: bool,
    closed: bool,
}

// Guarda no banco, enquanto o agente responde, o que ele já escreveu e as ferramentas que usou.
#[derive(Clone)]
pub(super) struct ProgressRecorder {
    app: AppHandle,
    target: Arc<ProgressTarget>,
    state: Arc<StdMutex<RecorderState>>,
}

impl ProgressRecorder {
    pub(super) fn new(app: &AppHandle, target: ProgressTarget) -> Self {
        Self { app: app.clone(), target: Arc::new(target), state: Arc::default() }
    }

    // Outro provedor recomeça o turno: o que o anterior escreveu não entra na conversa.
    pub(super) fn reset(&self) {
        let mut state = self.lock();
        state.progress = EphemeralProgress::default();
        if !state.closed && matches!(*self.target, ProgressTarget::Conversation(_)) {
            self.save(&mut state);
        }
    }

    // O que veio antes já virou mensagem: gravado de novo, uma interrupção o repetiria na conversa.
    pub(super) fn restart(&self, activity: &TurnActivity) {
        let mut state = self.lock();
        state.progress = EphemeralProgress { text: String::new(), activity: activity.clone() };
        if !state.closed {
            self.save(&mut state);
        }
    }

    pub(super) fn activity(&self, activity: &TurnActivity) {
        self.update(|progress| progress.activity = activity.clone());
    }

    pub(super) fn text_delta(&self, delta: &str) {
        self.update(|progress| progress.text.push_str(delta));
    }

    pub(super) fn text_block(&self, block: &str) {
        self.update(|progress| {
            if !progress.text.is_empty() {
                progress.text.push_str(BLOCK_SEPARATOR);
            }
            progress.text.push_str(block.trim());
        });
    }

    // Fim do turno. A thread guarda o último estado, que o desfecho ainda lê; a conversa do card ou canal
    // recebe a resposta por outro caminho, então a linha sai.
    pub(super) fn close(&self) {
        match *self.target {
            ProgressTarget::Room(_) => self.freeze(),
            ProgressTarget::Conversation(_) => {
                let mut state = self.lock();
                state.progress = EphemeralProgress::default();
                if !state.closed {
                    self.save(&mut state);
                    state.closed = true;
                }
            }
        }
    }

    pub(super) fn is_closed(&self) -> bool {
        self.lock().closed
    }

    // Última gravação: depois dela nem uma gravação agendada nem o fim do turno mexem no que foi guardado.
    pub(super) fn freeze(&self) {
        let mut state = self.lock();
        if !state.closed {
            self.save(&mut state);
            state.closed = true;
        }
    }

    fn lock(&self) -> MutexGuard<'_, RecorderState> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn update(&self, change: impl FnOnce(&mut EphemeralProgress)) {
        let mut state = self.lock();
        change(&mut state.progress);
        if state.save_scheduled || state.closed {
            return;
        }
        state.save_scheduled = true;
        let recorder = self.clone();
        tauri::async_runtime::spawn(async move {
            tokio::time::sleep(SAVE_INTERVAL).await;
            let snapshot = {
                let mut state = recorder.lock();
                state.save_scheduled = false;
                if state.closed {
                    None
                } else {
                    Some((state.row, state.progress.clone()))
                }
            };
            let Some((row, progress)) = snapshot else {
                return;
            };
            let worker = recorder.clone();
            if let Ok(Some(next_row)) = tauri::async_runtime::spawn_blocking(move || {
                worker.write_snapshot(row, &progress)
            })
            .await
            {
                let mut state = recorder.lock();
                if !state.closed && state.row == row {
                    state.row = next_row;
                }
            }
        });
    }

    fn write_snapshot(&self, row: Option<i64>, progress: &EphemeralProgress) -> Option<Option<i64>> {
        let db_state = self.app.state::<DbState>();
        let db = db_state.db()?;
        match &*self.target {
            ProgressTarget::Room(room_id) => {
                let _ = db.save_ephemeral_progress(room_id, progress);
                None
            }
            ProgressTarget::Conversation(place) => {
                if !progress.text.trim().is_empty() || !progress.activity.is_blank() {
                    db.save_live_segment(row, place, progress).ok().map(Some)
                } else if let Some(existing) = row {
                    let _ = db.delete_live_segment(existing);
                    Some(None)
                } else {
                    None
                }
            }
        }
    }

    fn save(&self, state: &mut RecorderState) {
        if let Some(db) = self.app.state::<DbState>().db() {
            // Gravação auxiliar: falhar aqui não pode derrubar o turno do agente.
            let _ = match &*self.target {
                ProgressTarget::Room(room_id) => db.save_ephemeral_progress(room_id, &state.progress),
                ProgressTarget::Conversation(place) => save_conversation(db, place, state),
            };
        }
    }
}

fn save_conversation(db: &Db, place: &SegmentPlace, state: &mut RecorderState) -> Result<(), DbError> {
    let progress = &state.progress;
    if !progress.text.trim().is_empty() || !progress.activity.is_blank() {
        state.row = Some(db.save_live_segment(state.row, place, progress)?);
    } else if let Some(row) = state.row.take() {
        db.delete_live_segment(row)?;
    }
    Ok(())
}
