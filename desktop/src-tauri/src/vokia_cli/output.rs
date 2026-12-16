use serde_json::Value;

use crate::text::tf;
use crate::{ENV_TOKEN, ENV_URL};

pub(crate) fn extract_content_text(result: &Value) -> String {
    let Some(items) = result.get("content").and_then(Value::as_array) else {
        return String::new();
    };
    items
        .iter()
        .filter_map(|item| item.get("text").and_then(Value::as_str))
        .collect::<Vec<_>>()
        .join("\n")
}

pub(crate) fn print_named_list(result: &Value, key: &str) {
    let Some(items) = result.get(key).and_then(Value::as_array) else {
        return;
    };
    for item in items {
        let name = item.get("name").and_then(Value::as_str).unwrap_or("");
        let desc = item.get("description").and_then(Value::as_str).unwrap_or("");
        match item.get("domain").and_then(Value::as_str) {
            Some(domain) => println!("[{domain}] {name} — {desc}"),
            None => println!("{name} — {desc}"),
        }
        if let Some(when) = item.get("when_to_use").and_then(Value::as_str) {
            println!("{}", tf("cli.whenToUse", &[("when", when)]));
        }
    }
}

pub(crate) fn print_help() {
    println!("{}", tf("cli.help", &[("url", ENV_URL), ("token", ENV_TOKEN)]));
}
