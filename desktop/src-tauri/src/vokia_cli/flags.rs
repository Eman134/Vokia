use std::io::{self, Read};
use std::str::FromStr;

use serde_json::{Map, Value};

use crate::text::{t, tf};

pub(crate) type Flags = Vec<(String, String)>;

pub(crate) fn read_stdin_utf8() -> Result<String, String> {
    let mut buf = String::new();
    io::stdin()
        .read_to_string(&mut buf)
        .map_err(|err| tf("cli.stdinReadFailed", &[("error", &err.to_string())]))?;
    Ok(buf)
}

// Toda flag leva valor; a mesma flag pode se repetir (a última vence em `get_one`).
pub(crate) fn parse_flags(rest: &[String], allowed: &[&str]) -> Result<Flags, String> {
    let mut out = Vec::new();
    let mut i = 0;
    while i < rest.len() {
        let key = &rest[i];
        if !allowed.contains(&key.as_str()) {
            return Err(tf("cli.unknownArg", &[("arg", key)]));
        }
        i += 1;
        out.push((key.clone(), next_val(rest, i, key)?));
        i += 1;
    }
    Ok(out)
}

pub(crate) fn next_val(rest: &[String], idx: usize, flag: &str) -> Result<String, String> {
    rest.get(idx).cloned().ok_or_else(|| tf("cli.missingValue", &[("flag", flag)]))
}

pub(crate) fn get_one(flags: &[(String, String)], key: &str) -> Option<String> {
    flags.iter().rev().find(|(k, _)| k == key).map(|(_, v)| v.clone())
}

pub(crate) fn all_values(flags: &[(String, String)], key: &str) -> Vec<String> {
    flags.iter().filter(|(k, _)| k == key).map(|(_, v)| v.clone()).collect()
}

pub(crate) fn require_one(flags: &[(String, String)], key: &str) -> Result<String, String> {
    get_one(flags, key).ok_or_else(|| missing_flag(key))
}

pub(crate) fn missing_flag(flag: &str) -> String {
    tf("cli.missingFlag", &[("flag", flag)])
}

pub(crate) fn unknown_arg_in(command: &str, arg: &str) -> String {
    tf("cli.unknownArgIn", &[("command", command), ("arg", arg)])
}

pub(crate) fn parse_bool(flag: &str, raw: &str) -> Result<bool, String> {
    match raw {
        "true" => Ok(true),
        "false" => Ok(false),
        other => Err(tf("cli.boolExpected", &[("flag", flag), ("value", other)])),
    }
}

pub(crate) fn parse_integer<T: FromStr>(flag: &str, raw: &str) -> Result<T, String> {
    raw.trim().parse().map_err(|_| tf("cli.integerExpected", &[("flag", flag), ("value", raw)]))
}

pub(crate) fn parse_json_object(text: &str) -> Result<Map<String, Value>, String> {
    match serde_json::from_str::<Value>(text.trim()).map_err(|err| tf("cli.invalidJson", &[("error", &err.to_string())]))? {
        Value::Object(map) => Ok(map),
        _ => Err(t("cli.jsonMustBeObject")),
    }
}

// Argumentos em JSON vêm de `--json <texto>` ou de `--stdin`, nunca dos dois.
#[derive(Default)]
pub(crate) struct JsonInput {
    raw: Option<String>,
    from_stdin: bool,
}

impl JsonInput {
    pub(crate) fn accept(&mut self, rest: &[String], i: &mut usize) -> Result<bool, String> {
        match rest[*i].as_str() {
            "--json" => {
                *i += 1;
                self.raw = Some(next_val(rest, *i, "--json")?);
                Ok(true)
            }
            "--stdin" => {
                self.from_stdin = true;
                Ok(true)
            }
            _ => Ok(false),
        }
    }

    pub(crate) fn is_present(&self) -> bool {
        self.raw.is_some() || self.from_stdin
    }

    pub(crate) fn ensure_single(&self) -> Result<(), String> {
        if self.raw.is_some() && self.from_stdin {
            return Err(t("cli.jsonOrStdin"));
        }
        Ok(())
    }

    pub(crate) fn read_object<F>(self, read_stdin: F) -> Result<Option<Map<String, Value>>, String>
    where
        F: FnOnce() -> Result<String, String>,
    {
        self.ensure_single()?;
        let text = match (self.raw, self.from_stdin) {
            (Some(text), _) => text,
            (None, true) => read_stdin()?,
            (None, false) => return Ok(None),
        };
        parse_json_object(&text).map(Some)
    }
}
