use super::role::role_instructions;
use super::role::ROLE_SOURCE_RULE;
use crate::agents::join_items;
use crate::agents::Team;
use crate::db::OrchestrationSnapshot;
use crate::i18n::format;
use crate::i18n::Locale;
use crate::i18n::TextKey;
use crate::orchestration::snapshot::leader_of;
use crate::orchestration::snapshot::team_outlines;
use crate::orchestration::snapshot::TeamOutline;
use crate::roles::Role;

pub(super) const EXAMPLE_TARGET_REPORT: TextKey = TextKey("prompts.exampleTargetReport");

pub(super) const EXAMPLE_TARGET_COUNT: TextKey = TextKey("prompts.exampleTargetCount");

pub(super) const EXAMPLE_SINGLE: TextKey = TextKey("prompts.exampleSingle");

pub(super) const EXAMPLE_ALTERNATE_ANIMAL: TextKey = TextKey("prompts.exampleAlternateAnimal");

pub(super) const EXAMPLE_ALTERNATE_COUNT: TextKey = TextKey("prompts.exampleAlternateCount");

pub(super) const OTHER_TOKEN: &str = "<other>";

pub(super) const LEADER_TOKEN: &str = "<leader>";

pub(super) const NO_MEMBERS: TextKey = TextKey("prompts.noMembers");

pub(super) const NO_LEADER: TextKey = TextKey("prompts.noLeader");

pub(super) const ROSTER_LABEL: TextKey = TextKey("prompts.rosterLabel");

pub(super) const UNASSIGNED_LABEL: TextKey = TextKey("prompts.unassignedLabel");

pub(super) const TEAMS_LABEL: TextKey = TextKey("prompts.teamsLabel");

pub(super) const EXAMPLES_LABEL: TextKey = TextKey("prompts.examplesLabel");

pub(super) const INTERPRETER_FIELDS: TextKey = TextKey("prompts.interpreterFields");

pub(super) const INTERPRETER_INTRO: TextKey = TextKey("prompts.interpreterIntro");

// Exemplos com dois agentes reais (líder e o primeiro outro do elenco); sem outro agente, a alternância não aparece.
pub(in crate::orchestrator) fn interpreter_role(
    team: &Team,
    orchestration: Option<&OrchestrationSnapshot>,
    registered_role: Option<&Role>,
    locale: Locale,
) -> String {
    let leader = leader_of(orchestration);
    let leader_name = team.name_of(&leader);
    let other = team.profiles().iter().find(|profile| profile.id != leader);
    let other_name = other.map_or(leader_name, |profile| profile.name.as_str());
    let mut examples = Vec::new();
    if other.is_some() {
        examples.extend([
            EXAMPLE_ALTERNATE_COUNT.get(locale),
            EXAMPLE_ALTERNATE_ANIMAL.get(locale),
        ]);
    }
    examples.extend([
        EXAMPLE_SINGLE.get(locale),
        EXAMPLE_TARGET_COUNT.get(locale),
        EXAMPLE_TARGET_REPORT.get(locale),
    ]);
    let examples: Vec<String> = examples
        .into_iter()
        .map(|example| {
            example
                .replace(LEADER_TOKEN, leader_name)
                .replace(OTHER_TOKEN, other_name)
        })
        .collect();
    let intro = INTERPRETER_INTRO
        .get(locale)
        .replace(LEADER_TOKEN, leader_name);
    let role_section = role_instructions(registered_role, locale);
    format!(
        "{}{} {} {} {}. {role_section}{}",
        intro,
        INTERPRETER_FIELDS.get(locale),
        team_map_text(team, orchestration, locale),
        EXAMPLES_LABEL.get(locale),
        examples.join(". "),
        ROLE_SOURCE_RULE.get(locale),
    )
}

// Sem times cadastrados, o interpretador vê só o elenco (o líder já está na introdução).
pub(super) fn team_map_text(
    team: &Team,
    orchestration: Option<&OrchestrationSnapshot>,
    locale: Locale,
) -> String {
    let Some(snapshot) = orchestration else {
        return roster_text(team, locale);
    };
    let outlines = team_outlines(snapshot, team, &[]);
    if outlines.teams.is_empty() {
        return roster_text(team, locale);
    }
    let teams: Vec<String> = outlines
        .teams
        .iter()
        .map(|item| team_text(item, locale))
        .collect();
    let mut text = format!("{} {}.", TEAMS_LABEL.get(locale), teams.join("; "));
    if !outlines.unassigned.is_empty() {
        text.push_str(&format!(
            " {} {}.",
            UNASSIGNED_LABEL.get(locale),
            join_items(&outlines.unassigned)
        ));
    }
    text
}

pub(super) fn team_text(team: &TeamOutline, locale: Locale) -> String {
    let leader = team.leader.as_deref().unwrap_or(NO_LEADER.get(locale));
    if let Some(instructions) = &team.instructions {
        return format(
            locale,
            "prompts.teamWithInstructions",
            &[
                ("name", &team.name),
                ("leader", leader),
                ("instructions", instructions),
            ],
        );
    }
    let members: Vec<String> = team
        .members
        .iter()
        .map(|member| format!("{} ({})", member.name, member.layer))
        .collect();
    let members = if members.is_empty() {
        NO_MEMBERS.get(locale).to_string()
    } else {
        join_items(&members)
    };
    format(
        locale,
        "prompts.teamWithMembers",
        &[
            ("name", &team.name),
            ("leader", leader),
            ("members", &members),
        ],
    )
}

pub(super) fn roster_text(team: &Team, locale: Locale) -> String {
    let items: Vec<String> = team
        .profiles()
        .iter()
        .map(|profile| format!("{} ({})", profile.name, profile.role))
        .collect();
    format!("{} {}.", ROSTER_LABEL.get(locale), join_items(&items))
}
