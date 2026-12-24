use serde_json::{json, Map, Value};

use crate::action::Action;
use crate::flags::{get_one, parse_flags, require_one};

type FlagField = (&'static str, &'static str);

// Subcomando que só repassa flags com valor como campos da tool, sem conversão.
pub(crate) struct FlagCommand {
    cli: &'static str,
    tool: &'static str,
    required: &'static [FlagField],
    optional: &'static [FlagField],
}

const ITEM_ID: FlagField = ("--item-id", "item_id");

const FLAG_COMMANDS: &[FlagCommand] = &[
    FlagCommand { cli: "list-backlog", tool: "list_backlog", required: &[], optional: &[("--column", "column")] },
    FlagCommand { cli: "read-card", tool: "read_card", required: &[("--id", "id")], optional: &[] },
    FlagCommand {
        cli: "create-card",
        tool: "create_card",
        required: &[("--title", "title")],
        optional: &[("--description", "description"), ("--priority", "priority"), ("--flow", "flow"), ("--team", "flow")],
    },
    FlagCommand {
        cli: "move-card",
        tool: "move_card",
        required: &[("--id", "id"), ("--column", "column")],
        optional: &[],
    },
    FlagCommand {
        cli: "update-card",
        tool: "update_card",
        required: &[("--id", "id")],
        optional: &[
            ("--title", "title"),
            ("--description", "description"),
            ("--effort", "effort"),
            ("--execution-style", "execution_style"),
        ],
    },
    FlagCommand {
        cli: "add-label",
        tool: "backlog_add_label",
        required: &[ITEM_ID, ("--label", "label")],
        optional: &[],
    },
    FlagCommand {
        cli: "remove-label",
        tool: "backlog_remove_label",
        required: &[ITEM_ID, ("--label", "label")],
        optional: &[],
    },
    FlagCommand {
        cli: "set-responsible",
        tool: "backlog_set_responsible",
        required: &[ITEM_ID, ("--agent", "agent")],
        optional: &[
            ("--public-id", "public_id"),
            ("--execution-style", "execution_style"),
        ],
    },
    FlagCommand { cli: "archive-card", tool: "backlog_archive_item", required: &[ITEM_ID], optional: &[] },
    FlagCommand { cli: "restore-card", tool: "backlog_restore_item", required: &[ITEM_ID], optional: &[] },
    FlagCommand { cli: "delete-card", tool: "backlog_delete_item", required: &[ITEM_ID], optional: &[] },
    FlagCommand {
        cli: "propose-request",
        tool: "propose_request",
        required: &[("--title", "title")],
        optional: &[("--detail", "detail")],
    },
    FlagCommand {
        cli: "post-channel-message",
        tool: "post_channel_message",
        required: &[("--channel", "channel"), ("--text", "text")],
        optional: &[],
    },
    FlagCommand {
        cli: "report-problem",
        tool: "report_problem",
        required: &[("--problem", "problem")],
        optional: &[ITEM_ID],
    },
    FlagCommand {
        cli: "submit-for-review",
        tool: "submit_for_review",
        required: &[],
        optional: &[ITEM_ID, ("--note", "note")],
    },
];

pub(crate) fn find_flag_command(cli: &str) -> Option<&'static FlagCommand> {
    FLAG_COMMANDS.iter().find(|command| command.cli == cli)
}

impl FlagCommand {
    pub(crate) fn parse(&self, rest: &[String]) -> Result<Action, String> {
        let allowed: Vec<&str> = self.required.iter().chain(self.optional).map(|(flag, _)| *flag).collect();
        let flags = parse_flags(rest, &allowed)?;
        let mut arguments = Map::new();
        for (flag, field) in self.required {
            arguments.insert(field.to_string(), json!(require_one(&flags, flag)?));
        }
        for (flag, field) in self.optional {
            if let Some(value) = get_one(&flags, flag) {
                arguments.insert(field.to_string(), json!(value));
            }
        }
        Ok(Action::call_tool(self.tool, Value::Object(arguments)))
    }
}
