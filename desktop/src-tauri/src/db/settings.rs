use std::collections::HashMap;

use rusqlite::params;

use super::connection::Db;
use super::error::DbError;

const SETTING_THEME: &str = "theme";
// Espelha THEME_CHOICES de src/features/theme/useTheme.ts.
const THEME_VALUES: &[&str] = &["light", "dark", "system"];
pub const SETTING_APP_LANGUAGE: &str = "app_language";
const APP_LANGUAGE_VALUES: &[&str] = &["auto", "pt-BR", "en", "en-US", "es"];
pub const SETTING_PERMISSION_GRANT: &str = "permission_grant";
pub const SETTING_AUTO_TRIAGE: &str = "auto_triage";
pub const SETTING_ACTIVE_LLM: &str = "active_llm";
pub const SETTING_AGENT_SECTIONS: &str = "agent_sections";
pub const SETTING_PENDING_ORCHESTRATION: &str = "pending_orchestration";
pub const SETTING_LLM_FALLBACK: &str = "llm_fallback";
pub const SETTING_WEB_SEARCH: &str = "web_search";
pub const SETTING_COMMAND_ALLOWLIST: &str = "command_allowlist";
pub const SETTING_FIRECRAWL: &str = "firecrawl";
pub const SETTING_WHISPER_CONFIG: &str = "whisper_config";
pub const SETTING_AUTO_PAUSE_ON_LIMIT: &str = "auto_pause_on_limit";
pub const SETTING_USAGE_PAUSE_THRESHOLD: &str = "usage_pause_threshold";
pub const SETTING_CONTINUATION_ENABLED: &str = "continuationEnabled";
pub const SETTING_CONTINUATION_MAX_COUNT: &str = "continuationMaxCount";
pub const SETTING_LEARNING_MODE: &str = "learning_mode";
pub const SETTING_LEARNING_TURN_CADENCE: &str = "learning_turn_cadence";
pub const SETTING_MEMORY_GRAPH_DETAIL: &str = "memory_graph_detail";
const MEMORY_GRAPH_DETAIL_VALUES: &[&str] = &["minimal", "balanced", "detailed"];
pub const SETTING_ARTIFACT_TRIAGE_OPEN: &str = "artifact_triage_open";
pub const SETTING_NOTIFICATIONS_ENABLED: &str = "notifications_enabled";
pub const SETTING_AUTO_COMPACT_PERCENT: &str = "auto_compact_percent";
pub const AUTO_COMPACT_OFF: &str = "off";
pub const AUTO_COMPACT_DEFAULT_PERCENT: u8 = 70;
const AUTO_COMPACT_VALUES: &[&str] = &["50", "60", "70", "80", "90", AUTO_COMPACT_OFF];
pub const SETTING_ROUTING_TABLE: &str = "routing_table";
pub const SETTING_ECONOMY_CONFIG: &str = "economy_config";
pub const SETTING_STEP_OVERRIDES: &str = "step_overrides";
pub const SETTING_ADVISOR_CONFIG: &str = "advisor_config";
pub const SETTING_MCP_CONNECTIONS: &str = "mcp_connections";
pub const SETTING_ECONOMY_LEVEL: &str = "economy_level";
pub const SETTING_ECONOMY_AUTO: &str = "economy_auto";
pub const SETTING_ECONOMY_ENGAGED_BY_AUTO: &str = "economy_engaged_by_auto";
pub const ECONOMY_LEVEL_NORMAL: &str = "normal";
pub const ECONOMY_LEVEL_ECONOMIC: &str = "economic";
pub const ECONOMY_AUTO_ASK: &str = "ask";
pub const ECONOMY_AUTO_ON: &str = "on";
pub const ECONOMY_AUTO_OFF: &str = "off";
const ECONOMY_LEVEL_VALUES: &[&str] = &[ECONOMY_LEVEL_NORMAL, ECONOMY_LEVEL_ECONOMIC];
const ECONOMY_AUTO_VALUES: &[&str] = &[ECONOMY_AUTO_ASK, ECONOMY_AUTO_ON, ECONOMY_AUTO_OFF];
pub const SETTING_MOMENTS_CONFIG: &str = "moments_config";
pub const SETTING_GUIDED_TOUR_STATE: &str = "guided_tour_state";
pub const LEARNING_MODE_ASK: &str = "ask";
pub const LEARNING_MODE_OFF: &str = "off";
pub const LEARNING_MODE_AUTO: &str = "auto";
const LEARNING_MODE_VALUES: &[&str] = &[LEARNING_MODE_ASK, LEARNING_MODE_OFF, LEARNING_MODE_AUTO];
const LEARNING_CADENCE_VALUES: &[&str] = &["10", "20", "40", "0"];
const CONTINUATION_MAX_COUNT_MIN: u32 = 0;
const CONTINUATION_MAX_COUNT_MAX: u32 = 50;
pub const SETTING_TERMINAL_HIBERNATION: &str = "terminal_hibernation_minutes";
pub const TERMINAL_HIBERNATION_OFF: &str = "off";
const TERMINAL_HIBERNATION_VALUES: &[&str] = &["15", "30", "60", TERMINAL_HIBERNATION_OFF];
pub const SETTING_TERMINALS_KEPT_AWAKE: &str = "terminals_kept_awake";
const BOOL_VALUES: &[&str] = &["true", "false"];
const USAGE_PAUSE_THRESHOLD_VALUES: &[&str] = &["85", "90", "95", "off"];
pub const GRANT_SESSION: &str = "session";
pub const GRANT_ONCE: &str = "once";
const PERMISSION_GRANT_VALUES: &[&str] = &[GRANT_SESSION, GRANT_ONCE];
const AUTO_TRIAGE_VALUES: &[&str] = &["true", "false"];
const SETTING_PROVIDER_AUTO_UPDATE: &str = "provider_auto_update";
const SETTING_PROVIDER_AUTO_UPDATE_BLOCKED: &str = "provider_auto_update_blocked";
// Espelham as chaves de src/features/settings/useAppPreferences.ts.
const SETTING_ACTIONBAR_MODE: &str = "actionbar_mode";
const ACTIONBAR_MODE_VALUES: &[&str] = &["auto", "always-open"];
const SETTING_ACTIONBAR_SHOW_FLAME: &str = "actionbar_show_flame";
const SETTING_ACTIONBAR_SHOW_STEPS: &str = "actionbar_show_steps";
const SETTING_PROTOTYPE_ASSEMBLE: &str = "prototype_assemble_animation";
const SETTING_BALLOON_DURATION_SEC: &str = "balloon_duration_sec";
const BALLOON_DURATION_MIN_SEC: u32 = 3;
const BALLOON_DURATION_MAX_SEC: u32 = 60;
const SETTING_AVATAR_PROFILES: &str = "avatar_profiles";
const SETTING_USER_NAME: &str = "user_name";
const SETTING_USER_AVATAR: &str = "user_avatar";
pub const SETTING_DEFAULT_EXECUTION_MODE: &str = "default_execution_mode";
pub const SETTING_PROJECT_EXECUTION_MODES: &str = "project_execution_modes";
// Espelha EXECUTION_MODES de src/features/permissions/executionModes.ts.
const EXECUTION_MODE_VALUES: &[&str] = &["planejamento", "manual", "auto", "bypass"];
const SETTING_BYPASS_WARNING_ACK: &str = "bypass_warning_acknowledged";
const BYPASS_WARNING_ACK_VALUES: &[&str] = &["1", "true"];
// Mesmos limites de NAME_MIN_CHARS/NAME_MAX_CHARS dos agentes (src/agents.rs, onde são privados).
const USER_NAME_MIN_CHARS: usize = 2;
const USER_NAME_MAX_CHARS: usize = 20;

enum SettingRule {
    OneOf(&'static [&'static str]),
    // O formato do JSON é validado no front (useAvatarProfiles); aqui só se recusa texto que não é JSON.
    Json,
    // Conta caracteres (não bytes) do texto sem as pontas e recusa quebra de linha.
    Text { min: usize, max: usize },
    // Inteiro não negativo dentro do intervalo fechado [min, max].
    Uint { min: u32, max: u32 },
}

const SETTINGS_SCHEMA: &[(&str, SettingRule)] = &[
    (SETTING_THEME, SettingRule::OneOf(THEME_VALUES)),
    (
        SETTING_APP_LANGUAGE,
        SettingRule::OneOf(APP_LANGUAGE_VALUES),
    ),
    (
        SETTING_PERMISSION_GRANT,
        SettingRule::OneOf(PERMISSION_GRANT_VALUES),
    ),
    (SETTING_AUTO_TRIAGE, SettingRule::OneOf(AUTO_TRIAGE_VALUES)),
    (SETTING_AVATAR_PROFILES, SettingRule::Json),
    (
        SETTING_USER_NAME,
        SettingRule::Text {
            min: USER_NAME_MIN_CHARS,
            max: USER_NAME_MAX_CHARS,
        },
    ),
    (SETTING_USER_AVATAR, SettingRule::Json),
    (SETTING_ACTIVE_LLM, SettingRule::Json),
    (SETTING_AGENT_SECTIONS, SettingRule::Json),
    (SETTING_PENDING_ORCHESTRATION, SettingRule::Json),
    (SETTING_LLM_FALLBACK, SettingRule::Json),
    (SETTING_WEB_SEARCH, SettingRule::Json),
    (SETTING_COMMAND_ALLOWLIST, SettingRule::Json),
    (SETTING_FIRECRAWL, SettingRule::Json),
    (SETTING_WHISPER_CONFIG, SettingRule::Json),
    (SETTING_AUTO_PAUSE_ON_LIMIT, SettingRule::OneOf(BOOL_VALUES)),
    (
        SETTING_USAGE_PAUSE_THRESHOLD,
        SettingRule::OneOf(USAGE_PAUSE_THRESHOLD_VALUES),
    ),
    (
        SETTING_CONTINUATION_ENABLED,
        SettingRule::OneOf(BOOL_VALUES),
    ),
    (
        SETTING_CONTINUATION_MAX_COUNT,
        SettingRule::Uint {
            min: CONTINUATION_MAX_COUNT_MIN,
            max: CONTINUATION_MAX_COUNT_MAX,
        },
    ),
    (
        SETTING_LEARNING_MODE,
        SettingRule::OneOf(LEARNING_MODE_VALUES),
    ),
    (
        SETTING_LEARNING_TURN_CADENCE,
        SettingRule::OneOf(LEARNING_CADENCE_VALUES),
    ),
    (
        SETTING_MEMORY_GRAPH_DETAIL,
        SettingRule::OneOf(MEMORY_GRAPH_DETAIL_VALUES),
    ),
    (SETTING_NOTIFICATIONS_ENABLED, SettingRule::OneOf(BOOL_VALUES)),
    (SETTING_ARTIFACT_TRIAGE_OPEN, SettingRule::OneOf(BOOL_VALUES)),
    (SETTING_PROVIDER_AUTO_UPDATE, SettingRule::OneOf(BOOL_VALUES)),
    (SETTING_PROVIDER_AUTO_UPDATE_BLOCKED, SettingRule::Json),
    (SETTING_TERMINAL_HIBERNATION, SettingRule::OneOf(TERMINAL_HIBERNATION_VALUES)),
    (SETTING_TERMINALS_KEPT_AWAKE, SettingRule::Json),
    (SETTING_ROUTING_TABLE, SettingRule::Json),
    (SETTING_ECONOMY_CONFIG, SettingRule::Json),
    (SETTING_STEP_OVERRIDES, SettingRule::Json),
    (SETTING_ADVISOR_CONFIG, SettingRule::Json),
    (SETTING_MCP_CONNECTIONS, SettingRule::Json),
    (SETTING_AUTO_COMPACT_PERCENT, SettingRule::OneOf(AUTO_COMPACT_VALUES)),
    (SETTING_ECONOMY_LEVEL, SettingRule::OneOf(ECONOMY_LEVEL_VALUES)),
    (SETTING_ECONOMY_AUTO, SettingRule::OneOf(ECONOMY_AUTO_VALUES)),
    (SETTING_ECONOMY_ENGAGED_BY_AUTO, SettingRule::OneOf(BOOL_VALUES)),
    (SETTING_MOMENTS_CONFIG, SettingRule::Json),
    (SETTING_GUIDED_TOUR_STATE, SettingRule::Json),
    (SETTING_ACTIONBAR_MODE, SettingRule::OneOf(ACTIONBAR_MODE_VALUES)),
    (SETTING_ACTIONBAR_SHOW_FLAME, SettingRule::OneOf(BOOL_VALUES)),
    (SETTING_PROTOTYPE_ASSEMBLE, SettingRule::OneOf(BOOL_VALUES)),
    (SETTING_ACTIONBAR_SHOW_STEPS, SettingRule::OneOf(BOOL_VALUES)),
    (SETTING_DEFAULT_EXECUTION_MODE, SettingRule::OneOf(EXECUTION_MODE_VALUES)),
    (SETTING_PROJECT_EXECUTION_MODES, SettingRule::Json),
    (SETTING_BYPASS_WARNING_ACK, SettingRule::OneOf(BYPASS_WARNING_ACK_VALUES)),
    (
        SETTING_BALLOON_DURATION_SEC,
        SettingRule::Uint {
            min: BALLOON_DURATION_MIN_SEC,
            max: BALLOON_DURATION_MAX_SEC,
        },
    ),
];

// Só entram aqui as configurações que o backend precisa resolver; o tema tem o padrão no front.
const SETTING_DEFAULTS: &[(&str, &str)] = &[
    (SETTING_PERMISSION_GRANT, GRANT_SESSION),
    (SETTING_AUTO_PAUSE_ON_LIMIT, "false"),
    (SETTING_USAGE_PAUSE_THRESHOLD, "90"),
    (SETTING_CONTINUATION_ENABLED, "true"),
    (SETTING_CONTINUATION_MAX_COUNT, "5"),
    (SETTING_LEARNING_MODE, LEARNING_MODE_ASK),
    (SETTING_LEARNING_TURN_CADENCE, "20"),
    (SETTING_NOTIFICATIONS_ENABLED, "true"),
    (SETTING_PROVIDER_AUTO_UPDATE, "true"),
    (SETTING_TERMINAL_HIBERNATION, "30"),
    (SETTING_ECONOMY_LEVEL, ECONOMY_LEVEL_NORMAL),
    (SETTING_AUTO_COMPACT_PERCENT, "70"),
    (SETTING_ECONOMY_AUTO, ECONOMY_AUTO_ASK),
    (SETTING_ECONOMY_ENGAGED_BY_AUTO, "false"),
];

impl Db {
    pub fn load_settings(&self) -> Result<HashMap<String, String>, DbError> {
        let conn = self.conn()?;
        let mut statement = conn.prepare("SELECT key, value FROM settings")?;
        let rows = statement.query_map([], |row| {
            Ok((row.get::<_, String>(0)?, row.get::<_, String>(1)?))
        })?;
        let mut settings = HashMap::new();
        for row in rows {
            let (key, value) = row?;
            if is_loadable_setting(&key, &value) {
                settings.insert(key, value);
            }
        }
        for (key, value) in SETTING_DEFAULTS {
            settings
                .entry((*key).to_string())
                .or_insert_with(|| (*value).to_string());
        }
        Ok(settings)
    }

    // Voltar ao padrão: sem linha, `load_settings` não devolve a chave e quem lê usa o padrão atual do produto.
    pub fn delete_setting(&self, key: &str) -> Result<(), DbError> {
        let conn = self.conn()?;
        conn.execute("DELETE FROM settings WHERE key = ?1", params![key])?;
        Ok(())
    }

    pub fn save_setting(&self, key: &str, value: &str) -> Result<(), DbError> {
        if !is_valid_setting(key, value) {
            return Err(DbError::InvalidSetting(key.to_string(), value.to_string()));
        }
        let conn = self.conn()?;
        conn.execute(
            "INSERT INTO settings(key, value) VALUES (?1, ?2) \
             ON CONFLICT(key) DO UPDATE SET value = excluded.value",
            params![key, value],
        )?;
        Ok(())
    }

    // Porcentagem do contexto a partir da qual a sessão é rotacionada com pacote de passagem; None = desligado.
    pub fn auto_compact_percent(&self) -> Result<Option<u8>, DbError> {
        let settings = self.load_settings()?;
        let value = settings
            .get(SETTING_AUTO_COMPACT_PERCENT)
            .map_or("70", String::as_str);
        Ok(if value == AUTO_COMPACT_OFF {
            None
        } else {
            Some(value.parse().unwrap_or(AUTO_COMPACT_DEFAULT_PERCENT))
        })
    }

    pub fn auto_pause_on_limit(&self) -> Result<bool, DbError> {
        let settings = self.load_settings()?;
        Ok(settings
            .get(SETTING_AUTO_PAUSE_ON_LIMIT)
            .is_some_and(|value| value == "true"))
    }

    pub fn usage_pause_threshold(&self) -> Result<Option<u8>, DbError> {
        let settings = self.load_settings()?;
        Ok(parse_usage_pause_threshold(
            settings
                .get(SETTING_USAGE_PAUSE_THRESHOLD)
                .map(String::as_str)
                .unwrap_or("90"),
        ))
    }

    #[cfg_attr(not(test), allow(dead_code))]
    pub fn continuation_enabled(&self) -> Result<bool, DbError> {
        let settings = self.load_settings()?;
        Ok(settings
            .get(SETTING_CONTINUATION_ENABLED)
            .map_or(true, |value| value == "true"))
    }

    #[cfg_attr(not(test), allow(dead_code))]
    pub fn continuation_max_count(&self) -> Result<u32, DbError> {
        let settings = self.load_settings()?;
        Ok(settings
            .get(SETTING_CONTINUATION_MAX_COUNT)
            .and_then(|value| value.parse::<u32>().ok())
            .unwrap_or(5))
    }

    pub fn learning_mode(&self) -> Result<String, DbError> {
        let settings = self.load_settings()?;
        Ok(settings
            .get(SETTING_LEARNING_MODE)
            .cloned()
            .unwrap_or_else(|| LEARNING_MODE_ASK.to_string()))
    }

    pub fn learning_turn_cadence(&self) -> Result<u32, DbError> {
        let settings = self.load_settings()?;
        Ok(settings
            .get(SETTING_LEARNING_TURN_CADENCE)
            .and_then(|value| value.parse::<u32>().ok())
            .unwrap_or(20))
    }

    pub fn open_triage_allowed(&self) -> Result<bool, DbError> {
        let settings = self.load_settings()?;
        Ok(settings.get(SETTING_ARTIFACT_TRIAGE_OPEN).is_some_and(|value| value == "true"))
    }

    pub fn notifications_enabled(&self) -> Result<bool, DbError> {
        let settings = self.load_settings()?;
        Ok(settings
            .get(SETTING_NOTIFICATIONS_ENABLED)
            .map_or(true, |value| value == "true"))
    }

    pub fn app_language(&self) -> Result<Option<String>, DbError> {
        let settings = self.load_settings()?;
        Ok(settings.get(SETTING_APP_LANGUAGE).cloned())
    }
}

pub fn parse_usage_pause_threshold(raw: &str) -> Option<u8> {
    match raw.trim() {
        "off" | "0" => None,
        "85" => Some(85),
        "95" => Some(95),
        _ => Some(90),
    }
}

impl SettingRule {
    fn accepts(&self, value: &str) -> bool {
        match self {
            SettingRule::OneOf(allowed) => allowed.contains(&value),
            SettingRule::Json => serde_json::from_str::<serde_json::Value>(value).is_ok(),
            SettingRule::Text { min, max } => {
                !value.contains(['\n', '\r'])
                    && (*min..=*max).contains(&value.trim().chars().count())
            }
            SettingRule::Uint { min, max } => {
                value.parse::<u32>().is_ok_and(|n| (*min..=*max).contains(&n))
            }
        }
    }
}

// Valor JSON inválido sai bruto: o front precisa vê-lo para avisar e não gravar por cima.
fn is_loadable_setting(key: &str, value: &str) -> bool {
    SETTINGS_SCHEMA.iter().any(|(known, rule)| {
        *known == key && (matches!(rule, SettingRule::Json) || rule.accepts(value))
    })
}

fn is_valid_setting(key: &str, value: &str) -> bool {
    SETTINGS_SCHEMA
        .iter()
        .any(|(known, rule)| *known == key && rule.accepts(value))
}

#[cfg(test)]
mod tests {
    use super::{is_valid_setting, SETTING_DEFAULTS};

    #[test]
    fn preferencias_da_barra_de_acao_sao_aceitas_e_validadas() {
        assert!(is_valid_setting("actionbar_mode", "always-open"));
        assert!(is_valid_setting("actionbar_mode", "auto"));
        assert!(!is_valid_setting("actionbar_mode", "sempre"));
        assert!(is_valid_setting("actionbar_show_flame", "false"));
        assert!(is_valid_setting("actionbar_show_steps", "true"));
        assert!(is_valid_setting("balloon_duration_sec", "8"));
        assert!(!is_valid_setting("balloon_duration_sec", "2"));
        assert!(!is_valid_setting("balloon_duration_sec", "61"));
    }

    #[test]
    fn atualizacao_automatica_de_provedores_vale_por_padrao_e_valida_os_valores() {
        assert!(SETTING_DEFAULTS.contains(&("provider_auto_update", "true")));
        assert!(is_valid_setting("provider_auto_update", "false"));
        assert!(!is_valid_setting("provider_auto_update", "maybe"));
        assert!(is_valid_setting("provider_auto_update_blocked", r#"["codex"]"#));
        assert!(!is_valid_setting("provider_auto_update_blocked", "codex"));
    }
}
