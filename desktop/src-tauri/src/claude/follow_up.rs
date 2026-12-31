// Mensagem que chega com o turno fechando abre um turno a mais na CLI. A saída dele precisa ser lida neste pedido,
// senão a sessão viva a entregaria como resposta do pedido seguinte.
use std::time::Duration;

use serde_json::Value as Json;

use super::stream::{CliResponse, RateLimits};

const NEW_TURN_GRACE: Duration = Duration::from_secs(3);
const REPLY_TAG: &str = "<user_reply>";
const NEW_TURN_LINES: [&str; 2] = ["assistant", "stream_event"];

type Finished = (CliResponse, Option<RateLimits>);

#[derive(Default)]
pub(super) struct FollowUp {
    unanswered: usize,
    held: Option<Finished>,
    started: bool,
}

impl FollowUp {
    pub(super) fn steered(&mut self) {
        self.unanswered = self.unanswered.saturating_add(1);
    }

    // O agente responde a mensagem recebida dentro da marca pedida no prompt de steering.
    pub(super) fn read_text(&mut self, text: &str) {
        let replies = text.matches(REPLY_TAG).count();
        if replies > 0 {
            self.unanswered = self.unanswered.saturating_sub(replies);
        }
    }

    pub(super) fn read_line(&mut self, line: &str) {
        if self.held.is_some() && !self.started {
            self.started = opens_turn(line);
        }
    }

    // Quanto esperar pela próxima linha: pouco enquanto não se sabe se a CLI vai abrir outro turno.
    pub(super) fn line_limit(&self, turn_limit: Duration) -> Duration {
        if self.held.is_some() && !self.started {
            NEW_TURN_GRACE
        } else {
            turn_limit
        }
    }

    // Devolve o resultado do pedido, ou None quando ainda é preciso ver se vem outro turno.
    pub(super) fn close_turn(&mut self, response: CliResponse, limits: Option<RateLimits>) -> Option<Finished> {
        let finished = match self.held.take() {
            Some((earlier, earlier_limits)) => (earlier.followed_by(response), limits.or(earlier_limits)),
            None => (response, limits),
        };
        if self.unanswered == 0 || finished.0.failed() {
            return Some(finished);
        }
        self.unanswered = 0;
        self.started = false;
        self.held = Some(finished);
        None
    }

    pub(super) fn take(&mut self) -> Option<Finished> {
        self.held.take()
    }
}

fn opens_turn(line: &str) -> bool {
    let Ok(message) = serde_json::from_str::<Json>(line) else {
        return false;
    };
    let kind = message.get("type").and_then(Json::as_str).unwrap_or_default();
    NEW_TURN_LINES.contains(&kind) || (kind == "system" && message.get("subtype").and_then(Json::as_str) == Some("init"))
}
