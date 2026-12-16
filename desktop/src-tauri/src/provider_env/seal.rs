use super::store::{decode_hex, encode_hex, StoredEnvEntry};
use super::texts::text;
use crate::i18n::Locale;

#[cfg(windows)]
mod platform_seal {
    use super::{text, Locale};
    use std::ffi::c_void;
    use std::ptr;

    const CRYPTPROTECT_UI_FORBIDDEN: u32 = 0x1;
    const ENTROPY: &[u8] = b"vokia-provider-env-v1";

    #[repr(C)]
    struct DataBlob {
        cb_data: u32,
        pb_data: *mut u8,
    }

    #[link(name = "crypt32")]
    extern "system" {
        fn CryptProtectData(
            p_data_in: *const DataBlob,
            sz_data_descr: *const u16,
            p_optional_entropy: *const DataBlob,
            pv_reserved: *mut c_void,
            p_prompt_struct: *mut c_void,
            dw_flags: u32,
            p_data_out: *mut DataBlob,
        ) -> i32;

        fn CryptUnprotectData(
            p_data_in: *const DataBlob,
            ppsz_data_descr: *mut *mut u16,
            p_optional_entropy: *const DataBlob,
            pv_reserved: *mut c_void,
            p_prompt_struct: *mut c_void,
            dw_flags: u32,
            p_data_out: *mut DataBlob,
        ) -> i32;
    }

    #[link(name = "kernel32")]
    extern "system" {
        fn LocalFree(h_mem: *mut c_void) -> *mut c_void;
    }

    pub fn seal(locale: Locale, secret: &str) -> Result<Vec<u8>, String> {
        let mut input = secret.as_bytes().to_vec();
        let mut entropy = ENTROPY.to_vec();
        let data_in = DataBlob {
            cb_data: input.len() as u32,
            pb_data: input.as_mut_ptr(),
        };
        let entropy_blob = DataBlob {
            cb_data: entropy.len() as u32,
            pb_data: entropy.as_mut_ptr(),
        };
        let mut data_out = DataBlob {
            cb_data: 0,
            pb_data: ptr::null_mut(),
        };
        let ok = unsafe {
            CryptProtectData(
                &data_in,
                ptr::null(),
                &entropy_blob,
                ptr::null_mut(),
                ptr::null_mut(),
                CRYPTPROTECT_UI_FORBIDDEN,
                &mut data_out,
            )
        };
        if ok == 0 || data_out.pb_data.is_null() {
            return Err(text(locale, "sealFailed"));
        }
        let slice =
            unsafe { std::slice::from_raw_parts(data_out.pb_data, data_out.cb_data as usize) };
        let result = slice.to_vec();
        unsafe {
            LocalFree(data_out.pb_data.cast::<c_void>());
        }
        Ok(result)
    }

    pub fn unseal(cipher: &[u8]) -> Result<String, String> {
        let mut input = cipher.to_vec();
        let mut entropy = ENTROPY.to_vec();
        let data_in = DataBlob {
            cb_data: input.len() as u32,
            pb_data: input.as_mut_ptr(),
        };
        let entropy_blob = DataBlob {
            cb_data: entropy.len() as u32,
            pb_data: entropy.as_mut_ptr(),
        };
        let mut data_out = DataBlob {
            cb_data: 0,
            pb_data: ptr::null_mut(),
        };
        let ok = unsafe {
            CryptUnprotectData(
                &data_in,
                ptr::null_mut(),
                &entropy_blob,
                ptr::null_mut(),
                ptr::null_mut(),
                CRYPTPROTECT_UI_FORBIDDEN,
                &mut data_out,
            )
        };
        if ok == 0 || data_out.pb_data.is_null() {
            return Err("Falha ao descriptografar credencial via DPAPI do Windows.".to_string());
        }
        let slice =
            unsafe { std::slice::from_raw_parts(data_out.pb_data, data_out.cb_data as usize) };
        let out = String::from_utf8(slice.to_vec())
            .map_err(|_| "Credencial descriptografada não é UTF-8 válido.".to_string());
        unsafe {
            LocalFree(data_out.pb_data.cast::<c_void>());
        }
        out
    }
}

pub(super) fn seal_secret(
    locale: Locale,
    _provider_id: &str,
    _key: &str,
    value: &str,
) -> Result<(String, Option<String>), String> {
    #[cfg(windows)]
    {
        let blob = platform_seal::seal(locale, value)?;
        Ok(("dpapi".to_string(), Some(encode_hex(&blob))))
    }

    #[cfg(target_os = "macos")]
    {
        let account = format!("{_provider_id}:{_key}");
        let status = std::process::Command::new("security")
            .args([
                "add-generic-password",
                "-U",
                "-a",
                &account,
                "-s",
                "vokia.provider_env",
                "-w",
                value,
            ])
            .status();
        if status.is_ok_and(|s| s.success()) {
            return Ok(("keychain".to_string(), None));
        }
    }

    #[cfg(all(unix, not(target_os = "macos")))]
    {
        let account = format!("{_provider_id}:{_key}");
        let mut child = std::process::Command::new("secret-tool")
            .args([
                "store",
                "--label",
                &format!("Vokia {account}"),
                "service",
                "vokia.provider_env",
                "account",
                &account,
            ])
            .stdin(std::process::Stdio::piped())
            .spawn()
            .ok();
        if let Some(mut proc) = child {
            use std::io::Write;
            if let Some(mut stdin) = proc.stdin.take() {
                let _ = stdin.write_all(value.as_bytes());
            }
            if proc.wait().is_ok_and(|s| s.success()) {
                return Ok(("secret-tool".to_string(), None));
            }
        }
    }

    #[cfg(not(windows))]
    {
        let sealed = fallback_xor_seal(locale, value.as_bytes())?;
        Ok(("sealed-file".to_string(), Some(encode_hex(&sealed))))
    }
}

pub(super) fn unseal_entry(
    _provider_id: &str,
    entry: &StoredEnvEntry,
) -> Result<Option<String>, String> {
    if !entry.sensitive {
        return Ok(entry.plain_value.clone());
    }
    match entry.storage_kind.as_str() {
        #[cfg(windows)]
        "dpapi" => {
            let Some(hex) = entry.sealed_hex.as_deref() else {
                return Ok(None);
            };
            let blob = decode_hex(hex)?;
            platform_seal::unseal(&blob).map(Some)
        }
        #[cfg(target_os = "macos")]
        "keychain" => {
            let account = format!("{_provider_id}:{}", entry.key);
            let output = std::process::Command::new("security")
                .args([
                    "find-generic-password",
                    "-a",
                    &account,
                    "-s",
                    "vokia.provider_env",
                    "-w",
                ])
                .output()
                .map_err(|e| e.to_string())?;
            if output.status.success() {
                Ok(Some(
                    String::from_utf8_lossy(&output.stdout)
                        .trim_end_matches(&['\r', '\n'][..])
                        .to_string(),
                ))
            } else {
                Err("Segredo não encontrado no Keychain.".to_string())
            }
        }
        #[cfg(all(unix, not(target_os = "macos")))]
        "secret-tool" => {
            let account = format!("{_provider_id}:{}", entry.key);
            let output = std::process::Command::new("secret-tool")
                .args([
                    "lookup",
                    "service",
                    "vokia.provider_env",
                    "account",
                    &account,
                ])
                .output()
                .map_err(|e| e.to_string())?;
            if output.status.success() {
                Ok(Some(
                    String::from_utf8_lossy(&output.stdout)
                        .trim_end_matches(&['\r', '\n'][..])
                        .to_string(),
                ))
            } else {
                Err("Segredo não encontrado no Secret Service.".to_string())
            }
        }
        #[cfg(not(windows))]
        "sealed-file" => {
            let Some(hex) = entry.sealed_hex.as_deref() else {
                return Ok(None);
            };
            let blob = decode_hex(hex)?;
            let plain = fallback_xor_unseal(&blob)?;
            String::from_utf8(plain)
                .map(Some)
                .map_err(|_| "Credencial inválida.".to_string())
        }
        _ => Err("Tipo de armazenamento seguro não suportado.".to_string()),
    }
}

pub(super) fn delete_os_secret(_provider_id: &str, _key: &str, _storage_kind: &str) {
    #[cfg(target_os = "macos")]
    if _storage_kind == "keychain" {
        let account = format!("{_provider_id}:{_key}");
        let _ = std::process::Command::new("security")
            .args([
                "delete-generic-password",
                "-a",
                &account,
                "-s",
                "vokia.provider_env",
            ])
            .status();
    }
    #[cfg(all(unix, not(target_os = "macos")))]
    if _storage_kind == "secret-tool" {
        let account = format!("{_provider_id}:{_key}");
        let _ = std::process::Command::new("secret-tool")
            .args([
                "clear",
                "service",
                "vokia.provider_env",
                "account",
                &account,
            ])
            .status();
    }
}

#[cfg(not(windows))]
pub(super) fn fallback_machine_key() -> [u8; 32] {
    let mut key = [0u8; 32];
    let seed = format!(
        "{}:{}:vokia-fallback-seal-v1",
        std::env::var("USER").unwrap_or_default(),
        std::env::var("HOME").unwrap_or_default()
    );
    let bytes = seed.as_bytes();
    for (idx, slot) in key.iter_mut().enumerate() {
        *slot = bytes[idx % bytes.len()].wrapping_mul((idx as u8).wrapping_add(17)) ^ 0x5a;
    }
    key
}

#[cfg(not(windows))]
pub(super) fn fallback_xor_seal(locale: Locale, plain: &[u8]) -> Result<Vec<u8>, String> {
    let mut nonce = [0u8; 16];
    getrandom::fill(&mut nonce)
        .map_err(|e| super::texts::format(locale, "entropyFailed", &[("error", &e.to_string())]))?;
    let key = fallback_machine_key();
    let mut out = Vec::with_capacity(16 + plain.len());
    out.extend_from_slice(&nonce);
    for (i, &b) in plain.iter().enumerate() {
        let mask = key[i % key.len()] ^ nonce[i % nonce.len()];
        out.push(b ^ mask);
    }
    Ok(out)
}

#[cfg(not(windows))]
pub(super) fn fallback_xor_unseal(blob: &[u8]) -> Result<Vec<u8>, String> {
    if blob.len() < 16 {
        return Err("Bloco criptografado truncado.".to_string());
    }
    let (nonce, cipher) = blob.split_at(16);
    let key = fallback_machine_key();
    let mut out = Vec::with_capacity(cipher.len());
    for (i, &b) in cipher.iter().enumerate() {
        let mask = key[i % key.len()] ^ nonce[i % nonce.len()];
        out.push(b ^ mask);
    }
    Ok(out)
}
