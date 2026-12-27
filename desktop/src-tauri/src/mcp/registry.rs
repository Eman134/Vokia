use std::collections::{HashMap, HashSet};
use std::fmt;
use std::path::PathBuf;
use std::sync::{Arc, Mutex, MutexGuard, OnceLock};

use serde_json::Value;

use crate::events::Agent;

use super::slot::ExchangeSlot;
use super::tools::{self, ToolScope};
use crate::i18n::Locale;
use crate::permissions::ExecutionOrigin;

const TOKEN_BYTES: usize = 32;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Token(String);

impl Token {
    pub(crate) fn from_raw(raw: String) -> Self {
        Self(raw)
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

#[derive(Clone, Debug)]
pub struct Binding {
    pub project_id: i64,
    pub agent: Agent,
    pub agent_name: String,
    pub slot: ExchangeSlot,
    pub scope: ToolScope,
    // Thread avulsa em que o agente fala: permissões e confirmações pedidas por ferramenta aparecem só nela.
    pub room_id: Option<String>,
    // Ausente no Ember: sem isto a tool `shell` não aparece nem executa.
    pub shell: Option<ShellAccess>,
}

impl Binding {
    pub fn origin(&self) -> ExecutionOrigin {
        let slot = self.slot.lock();
        ExecutionOrigin {
            project_id: self.project_id,
            item_id: slot.item_id.clone(),
            channel_id: slot.channel_id,
            room_id: self.room_id.clone(),
        }
    }
}

#[derive(Clone, Debug)]
pub struct ShellAccess {
    pub dir: PathBuf,
    pub grant_per_session: bool,
    pub granted: Arc<Mutex<HashSet<String>>>,
}

#[derive(Debug)]
pub struct RandomnessUnavailable(getrandom::Error);

impl fmt::Display for RandomnessUnavailable {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "o sistema não forneceu bytes aleatórios: {}", self.0)
    }
}

pub fn random_hex(byte_count: usize) -> Result<String, RandomnessUnavailable> {
    let mut bytes = vec![0u8; byte_count];
    getrandom::fill(&mut bytes).map_err(RandomnessUnavailable)?;
    Ok(bytes.iter().map(|byte| format!("{byte:02x}")).collect())
}

#[derive(Default)]
pub struct Sessions(Mutex<HashMap<String, Binding>>);

impl Sessions {
    pub fn register(&self, binding: Binding) -> Result<Token, RandomnessUnavailable> {
        let token = Token(random_hex(TOKEN_BYTES)?);
        self.lock().insert(token.0.clone(), binding);
        Ok(token)
    }

    pub fn revoke(&self, token: &Token) {
        self.lock().remove(&token.0);
    }

    // Percorre todos os tokens sem parar no primeiro acerto, para o tempo não revelar qual casou.
    pub fn find(&self, presented: &str) -> Option<Binding> {
        let sessions = self.lock();
        let mut found = None;
        for (token, binding) in sessions.iter() {
            if constant_time_eq(token.as_bytes(), presented.as_bytes()) {
                found = Some(binding.clone());
            }
        }
        found
    }

    fn lock(&self) -> MutexGuard<'_, HashMap<String, Binding>> {
        self.0
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
    }
}

pub(crate) fn constant_time_eq(left: &[u8], right: &[u8]) -> bool {
    left.len() == right.len()
        && left
            .iter()
            .zip(right)
            .fold(0u8, |difference, (a, b)| difference | (a ^ b))
            == 0
}

#[derive(Default)]
pub struct ToolRegistry {
    definitions: OnceLock<LocalizedDefinitions>,
}

struct LocalizedDefinitions {
    by_locale: HashMap<Locale, Vec<Value>>,
}

impl ToolRegistry {
    pub fn definitions(&self, locale: Locale) -> &[Value] {
        self.definitions
            .get()
            .and_then(|definitions| definitions.by_locale.get(&locale))
            .map_or(&[], Vec::as_slice)
    }

    // Só a primeira instalação vale: as ferramentas não mudam com o servidor no ar, só o idioma das descrições.
    pub fn install(&self, build: fn(Locale) -> Vec<Value>) {
        let by_locale = Locale::ALL
            .iter()
            .map(|&locale| (locale, build(locale)))
            .collect();
        let _ = self.definitions.set(LocalizedDefinitions { by_locale });
    }

    pub fn definitions_for(&self, scope: ToolScope, shell: bool, locale: Locale) -> Vec<Value> {
        self.definitions(locale)
            .iter()
            .filter(|definition| tools::visible(name_of(definition), scope, shell))
            .cloned()
            .map(|definition| tools::narrow_for_scope(scope, definition))
            .collect()
    }

    pub fn names(&self, scope: ToolScope, shell: bool) -> impl Iterator<Item = &str> {
        self.definitions(Locale::default())
            .iter()
            .map(name_of)
            .filter(move |name| tools::visible(name, scope, shell))
    }
}

fn name_of(definition: &Value) -> &str {
    definition.get("name").and_then(Value::as_str).unwrap_or_default()
}
