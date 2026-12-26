use std::fs;
use std::io::ErrorKind;
use std::path::{Path, PathBuf};

use tauri::{AppHandle, Manager};

use crate::i18n::{self, locale_from_app, Locale};
use crate::providers::{ProviderConfig, ProviderRegistry};

use super::args::{BuildSetupPromptArgs, InspectCliArgs};
use super::catalog::validate_provider_config;
use super::model::{PreparedProviderSetup, ProviderSetupResult};
use super::process::split_command;
use super::setup::{extract_json_object, inspect_command, setup_prompt};

const SETUP_DIR: &str = "provider-setup";
const INSTRUCTIONS_FILE: &str = "VOKIA-SETUP.md";
const RESULT_FILE: &str = "vokia-provider.json";

// A CLI ainda desconhecida não recebe token do Vokia: ela só lê as instruções e grava o JSON nesta pasta.
pub(crate) async fn prepare_provider_setup_exec(
    app: &AppHandle,
    args: InspectCliArgs,
) -> Result<PreparedProviderSetup, String> {
    let locale = locale_from_app(app);
    let command = args.command.trim().to_string();
    let (program, _) = split_command(locale, &command)?;
    if which::which(&program).is_err() {
        return Err(i18n::format(locale, "providers.setupCommandNotFound", &[("command", &program)]));
    }
    // CLI sem `--help` não impede a configuração: o próprio agente consegue se inspecionar no terminal.
    let help_text = inspect_command(locale, &command).await.map(|result| result.help_text).unwrap_or_default();

    let dir = setup_dir(app)?;
    let write_failed = |error: std::io::Error| {
        i18n::format(locale, "providers.setupFolderFailed", &[("path", &dir.display().to_string()), ("error", &error.to_string())])
    };
    fs::create_dir_all(&dir).map_err(write_failed)?;
    let result_path = dir.join(RESULT_FILE);
    match fs::remove_file(&result_path) {
        Err(error) if error.kind() != ErrorKind::NotFound => return Err(write_failed(error)),
        _ => {}
    }
    let schema = setup_prompt(locale, &BuildSetupPromptArgs { cli_name: program_name(&program), command, help_text });
    let instructions = i18n::format(
        locale,
        "prompts.providerSetupFile",
        &[("resultPath", &result_path.display().to_string()), ("schema", &schema)],
    );
    fs::write(dir.join(INSTRUCTIONS_FILE), instructions).map_err(write_failed)?;

    Ok(PreparedProviderSetup {
        directory: dir.display().to_string(),
        prompt: i18n::format(
            locale,
            "prompts.providerSetupTerminal",
            &[("instructions", INSTRUCTIONS_FILE), ("result", RESULT_FILE)],
        ),
        instructions_file: INSTRUCTIONS_FILE.to_string(),
    })
}

pub(crate) fn read_provider_setup_exec(
    app: &AppHandle,
    args: InspectCliArgs,
) -> Result<ProviderSetupResult, String> {
    let locale = locale_from_app(app);
    let path = setup_dir(app)?.join(RESULT_FILE);
    let raw = match fs::read_to_string(&path) {
        Ok(raw) => raw,
        Err(error) if error.kind() == ErrorKind::NotFound => {
            return Ok(ProviderSetupResult { ready: false, config: None })
        }
        Err(error) => {
            return Err(i18n::format(
                locale,
                "providers.readFileFailed",
                &[("path", &path.display().to_string()), ("error", &error.to_string())],
            ))
        }
    };
    let json = extract_json_object(&raw)
        .ok_or_else(|| i18n::text(locale, "providers.autoConfigInvalidJsonResponse").to_string())?;
    let generated: ProviderConfig = serde_json::from_str(json)
        .map_err(|error| i18n::format(locale, "providers.autoConfigGeneratedJsonInvalid", &[("error", &error.to_string())]))?;
    let registered = app.state::<ProviderRegistry>().list().map_err(|error| error.to_string())?;
    let config = reconcile(locale, args.command.trim(), generated, &registered)?;
    validate_provider_config(locale, &config)?;
    Ok(ProviderSetupResult { ready: true, config: Some(config) })
}

// O JSON vem de um agente: ele não pode apontar para outro programa nem substituir o protocolo de um provedor já cadastrado.
fn reconcile(
    locale: Locale,
    command: &str,
    generated: ProviderConfig,
    registered: &[ProviderConfig],
) -> Result<ProviderConfig, String> {
    let requested = command_program(locale, command)?;
    if command_program(locale, &generated.default_command)? != requested {
        return Err(i18n::format(
            locale,
            "providers.setupOtherProgram",
            &[("command", &generated.default_command), ("expected", command)],
        ));
    }
    let existing = registered
        .iter()
        .find(|provider| provider.default_command.trim() == command)
        .or_else(|| registered.iter().find(|provider| provider.id == generated.id));
    let Some(existing) = existing else {
        return Ok(generated);
    };
    if command_program(locale, &existing.default_command)? != requested {
        return Err(i18n::format(locale, "providers.setupIdInUse", &[("id", &generated.id)]));
    }
    Ok(ProviderConfig {
        default_model: generated.default_model,
        models: generated.models,
        tiers: generated.tiers,
        ..existing.clone()
    })
}

fn setup_dir(app: &AppHandle) -> Result<PathBuf, String> {
    app.path().app_data_dir().map(|dir| dir.join(SETUP_DIR)).map_err(|error| error.to_string())
}

fn command_program(locale: Locale, command: &str) -> Result<String, String> {
    split_command(locale, command).map(|(program, _)| program_name(&program).to_lowercase())
}

fn program_name(program: &str) -> String {
    Path::new(program)
        .file_stem()
        .map_or_else(|| program.to_string(), |stem| stem.to_string_lossy().into_owned())
}
