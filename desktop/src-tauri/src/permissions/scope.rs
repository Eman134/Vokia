use serde::{Deserialize, Serialize};

const SUB_ITEM_SEPARATOR: char = '.';

// Onde um modo de execução foi definido. O mais específico vence; sem ele, vale o do projeto.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum ExecutionScope {
    Project(i64),
    Channel { project_id: i64, channel_id: i64 },
    Card { project_id: i64, item_id: String },
    Room(String),
}

// De onde vem um pedido (ou qual tela está mudando de modo). Projeto 0 é a thread sem projeto.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ExecutionOrigin {
    #[serde(default)]
    pub project_id: i64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub item_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub channel_id: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub room_id: Option<String>,
}

impl ExecutionOrigin {
    pub fn project(project_id: i64) -> Self {
        Self { project_id, ..Self::default() }
    }

    pub fn room(project_id: i64, room_id: impl Into<String>) -> Self {
        Self { project_id, room_id: Some(room_id.into()), ..Self::default() }
    }

    // A thread avulsa e o trabalho sem projeto não têm canal: o estado do agente ali não é do projeto nem do #geral.
    pub fn in_project_conversation(&self) -> bool {
        self.room_id.is_none() && self.project_id != 0
    }

    pub fn scope(&self) -> ExecutionScope {
        self.scopes().swap_remove(0)
    }

    // Do mais específico ao mais geral. O trabalho de um card pedido num canal herda o modo desse canal;
    // a thread avulsa não pertence a canal nem card.
    pub fn scopes(&self) -> Vec<ExecutionScope> {
        let project_id = self.project_id;
        let mut scopes = Vec::new();
        if let Some(room_id) = &self.room_id {
            scopes.push(ExecutionScope::Room(room_id.clone()));
        } else {
            if let Some(item_id) = self.item_id.as_deref().filter(|id| !id.trim().is_empty()) {
                scopes.push(ExecutionScope::Card { project_id, item_id: item_id.to_string() });
                if let Some((parent, _)) = item_id.split_once(SUB_ITEM_SEPARATOR) {
                    scopes.push(ExecutionScope::Card { project_id, item_id: parent.to_string() });
                }
            }
            if let Some(channel_id) = self.channel_id {
                scopes.push(ExecutionScope::Channel { project_id, channel_id });
            }
        }
        scopes.push(ExecutionScope::Project(project_id));
        scopes
    }
}

impl From<ExecutionScope> for ExecutionOrigin {
    fn from(scope: ExecutionScope) -> Self {
        match scope {
            ExecutionScope::Project(project_id) => Self::project(project_id),
            ExecutionScope::Channel { project_id, channel_id } => {
                Self { project_id, channel_id: Some(channel_id), ..Self::default() }
            }
            ExecutionScope::Card { project_id, item_id } => {
                Self { project_id, item_id: Some(item_id), ..Self::default() }
            }
            ExecutionScope::Room(room_id) => Self { room_id: Some(room_id), ..Self::default() },
        }
    }
}
