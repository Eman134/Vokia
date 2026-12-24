use rusqlite::{Connection, OptionalExtension};

use crate::i18n::{self, Locale};

use super::constants::FLOW_WORD;
use super::super::error::DbError;
use super::super::settings::SETTING_APP_LANGUAGE;

const EDITED_TITLE: &str = "cardActivity.editedTitle";
const EDITED_DESCRIPTION: &str = "cardActivity.editedDescription";
const EDITED_USER_REQUEST: &str = "cardActivity.editedUserRequest";

pub(super) enum EditedPart {
    Title,
    Description,
    UserRequest,
}

impl EditedPart {
    fn key(&self) -> &'static str {
        match self {
            Self::Title => EDITED_TITLE,
            Self::Description => EDITED_DESCRIPTION,
            Self::UserRequest => EDITED_USER_REQUEST,
        }
    }
}

// Textos do histórico do card no idioma configurado. Lê o idioma pela própria transação: quem grava já segura a conexão.
pub(super) struct ActivityTexts {
    locale: Locale,
}

impl ActivityTexts {
    pub(super) fn of(conn: &Connection) -> Result<Self, DbError> {
        let setting: Option<String> = conn
            .query_row("SELECT value FROM settings WHERE key = ?1", [SETTING_APP_LANGUAGE], |row| row.get(0))
            .optional()?;
        Ok(Self { locale: i18n::resolve_locale(setting.as_deref()) })
    }

    pub(super) fn text(&self, key: &str) -> String {
        i18n::text(self.locale, key).to_string()
    }

    pub(super) fn user_actor(&self) -> &'static str {
        i18n::text(self.locale, "cardActivity.userActor")
    }

    pub(super) fn stage_from_plan(&self, item: &str) -> String {
        i18n::format(self.locale, "cardActivity.stageFromPlan", &[("item", item)])
    }

    pub(super) fn created_in_conversation(&self, actor: &str) -> String {
        i18n::format(self.locale, "cardActivity.createdInConversation", &[("actor", actor)])
    }

    // O flow padrão se chama "Flow": sem este cuidado o texto sai "para o flow Flow".
    pub(super) fn created_for_flow(&self, actor: &str, flow_name: &str, leader: &str) -> String {
        let name = flow_name.trim();
        let mut words = name.split_whitespace();
        let starts_with_word = words.next().is_some_and(|word| word.eq_ignore_ascii_case(FLOW_WORD));
        let flow = match (starts_with_word, words.next()) {
            (true, None) => FLOW_WORD.to_string(),
            (true, Some(_)) => name.to_string(),
            (false, _) => format!("{FLOW_WORD} {name}"),
        };
        i18n::format(self.locale, "cardActivity.createdForFlow", &[("actor", actor), ("flow", &flow), ("leader", leader)])
    }

    pub(super) fn moved(&self, actor: &str, from: &str, to: &str) -> String {
        i18n::format(self.locale, "cardActivity.moved", &[("actor", actor), ("from", from), ("to", to)])
    }

    pub(super) fn edited(&self, actor: &str, parts: &[EditedPart]) -> String {
        let parts: Vec<&str> = parts.iter().map(|part| i18n::text(self.locale, part.key())).collect();
        let parts = parts.join(i18n::text(self.locale, "cardActivity.editedJoiner"));
        i18n::format(self.locale, "cardActivity.edited", &[("actor", actor), ("parts", &parts)])
    }

    pub(super) fn responsible_set(&self, actor: &str, next: &str) -> String {
        i18n::format(self.locale, "cardActivity.responsibleSet", &[("actor", actor), ("next", next)])
    }

    pub(super) fn responsible_changed(&self, actor: &str, previous: &str, next: &str) -> String {
        i18n::format(self.locale, "cardActivity.responsibleChanged", &[("actor", actor), ("previous", previous), ("next", next)])
    }
}
