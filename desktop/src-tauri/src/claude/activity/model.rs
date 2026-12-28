use crate::commands::workspace_tree::WorkspaceDiffLine;
use crate::orchestrator::turn_plan::TurnPlan;
use serde::Deserialize;
use serde::Serialize;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ToolCategory {
    Read,
    Edit,
    Command,
    Search,
    List,
    Web,
    Mcp,
    App,
    Agent,
    Plan,
    Other,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ToolStatus {
    Running,
    Ok,
    Failed,
}

// Só o que a captura real confirmou: Read (offset/limit, file.totalLines), Glob (numFiles/filenames),
// TaskCreate (task.id) e TaskUpdate (taskId/status).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "lowercase")]
pub enum ToolDetail {
    Read {
        from: u32,
        to: u32,
    },
    Found {
        count: u32,
        names: Vec<String>,
    },
    Created {
        #[serde(default, skip_serializing_if = "Option::is_none")]
        id: Option<String>,
    },
    Updated {
        #[serde(rename = "taskId")]
        task_id: String,
        status: String,
    },
    Started {
        #[serde(rename = "cardId")]
        card_id: String,
    },
    #[serde(rename = "command")]
    AppCommand {
        command: String,
        domain: Option<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        subject: Option<String>,
    },
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ToolChange {
    pub added: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub removed: Option<String>,
    // Diff numerado do resultado; enquanto não chega, a tela usa o trecho antigo e o novo.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub lines: Vec<WorkspaceDiffLine>,
    #[serde(default, skip_serializing_if = "is_zero")]
    pub hidden_lines: u32,
}

fn is_zero(count: &u32) -> bool {
    *count == 0
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ToolActivity {
    pub call_id: String,
    pub name: String,
    pub category: ToolCategory,
    pub target: String,
    pub status: ToolStatus,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub added: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub removed: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub change: Option<ToolChange>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub duration_ms: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub detail: Option<ToolDetail>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub result: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub exit_code: Option<i32>,
    // Resumo compacto dos argumentos de uma ferramenta MCP (`agent=Axiom task=…`), para as etapas mostrarem o que foi chamado.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub args: Option<String>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TurnActivity {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub thinking_ms: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub thinking_text: Option<String>,
    pub tools: Vec<ToolActivity>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub current_step_label: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub plan: Option<TurnPlan>,
    // Resposta curta a uma mensagem que o usuário mandou durante o turno.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub user_reply: Option<String>,
    // Texto acumulado enquanto o turno ainda roda; nunca é persistido na mensagem final.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub partial_text: Option<String>,
}

impl TurnActivity {
    pub(crate) fn is_blank(&self) -> bool {
        self.tools.is_empty() && self.thinking_text.is_none() && self.plan.is_none() && self.user_reply.is_none()
    }
}
