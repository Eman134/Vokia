use crate::agents::write_atomic;
use serde::Deserialize;
use serde::Serialize;
use std::collections::BTreeMap;
use std::fs;
use std::path::Path;
use std::time::SystemTime;
use std::time::UNIX_EPOCH;

pub(super) const FILE_VERSION: u32 = 1;

pub(super) const ENV_FILE_TMP: &str = "provider_env.json.tmp";

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct StoredEnvEntry {
    pub(super) key: String,
    pub(super) sensitive: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(super) plain_value: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(super) sealed_hex: Option<String>,
    #[serde(default)]
    pub(super) storage_kind: String,
    pub(super) updated_at_ms: u64,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct ProviderEnvFile {
    pub(super) version: u32,
    #[serde(default)]
    pub(super) providers: BTreeMap<String, Vec<StoredEnvEntry>>,
}

pub(super) fn read_env_file(file: &Path) -> Result<ProviderEnvFile, String> {
    if !file.exists() {
        return Ok(ProviderEnvFile {
            version: FILE_VERSION,
            providers: BTreeMap::new(),
        });
    }
    let text = fs::read_to_string(file).map_err(|e| e.to_string())?;
    let parsed: ProviderEnvFile = serde_json::from_str(&text).map_err(|e| e.to_string())?;
    if parsed.version != FILE_VERSION {
        return Err(format!(
            "Versão desconhecida em provider_env.json: {}",
            parsed.version
        ));
    }
    Ok(parsed)
}

pub(super) fn write_env_file(file: &Path, data: &ProviderEnvFile) -> Result<(), String> {
    if let Some(parent) = file.parent() {
        fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    }
    let text = serde_json::to_string_pretty(data).map_err(|e| e.to_string())?;
    write_atomic(file, ENV_FILE_TMP, &text)?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let _ = fs::set_permissions(file, fs::Permissions::from_mode(0o600));
    }
    Ok(())
}

pub(super) fn now_millis() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_millis() as u64)
}

pub(super) fn encode_hex(bytes: &[u8]) -> String {
    const HEX: &[u8; 16] = b"0123456789abcdef";
    let mut out = String::with_capacity(bytes.len() * 2);
    for &b in bytes {
        out.push(HEX[(b >> 4) as usize] as char);
        out.push(HEX[(b & 0x0f) as usize] as char);
    }
    out
}

pub(super) fn decode_hex(hex: &str) -> Result<Vec<u8>, String> {
    let clean = hex.trim();
    if clean.len() % 2 != 0 {
        return Err("Hexadecimal inválido.".to_string());
    }
    let bytes = clean.as_bytes();
    let mut out = Vec::with_capacity(bytes.len() / 2);
    for pair in bytes.chunks_exact(2) {
        let hi = (pair[0] as char)
            .to_digit(16)
            .ok_or_else(|| "Caractere hexadecimal inválido.".to_string())?;
        let lo = (pair[1] as char)
            .to_digit(16)
            .ok_or_else(|| "Caractere hexadecimal inválido.".to_string())?;
        out.push(((hi << 4) | lo) as u8);
    }
    Ok(out)
}
