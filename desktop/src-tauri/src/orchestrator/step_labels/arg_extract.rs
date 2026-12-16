use serde_json::Value;

use super::secrets::REDACTED;

pub(super) fn extract_read_file(prog: &str, args: &[String]) -> Option<String> {
    let mut i = 0;
    while i < args.len() {
        let arg = args[i].as_str();
        let lower = arg.to_ascii_lowercase();
        if matches!(prog, "get-content" | "gc") {
            if matches!(lower.as_str(), "-path" | "-literalpath") {
                return args.get(i + 1).cloned();
            }
            if matches!(
                lower.as_str(),
                "-totalcount" | "-head" | "-first" | "-tail" | "-last" | "-encoding" | "-delimiter"
            ) {
                i += 2;
                continue;
            }
        }
        if matches!(prog, "head" | "tail") && matches!(arg, "-n" | "-c" | "--lines" | "--bytes") {
            i += 2;
            continue;
        }
        if arg == "--" {
            return args.get(i + 1).cloned();
        }
        if arg.starts_with('-') {
            i += 1;
            continue;
        }
        return Some(arg.to_string());
    }
    None
}

pub(super) fn extract_script_tool_file(prog: &str, args: &[String]) -> Option<String> {
    let mut i = 0;
    let mut has_explicit_script = false;
    let mut positional: Vec<&str> = Vec::new();
    while i < args.len() {
        let arg = args[i].as_str();
        if arg == "--" {
            positional.extend(args[i + 1..].iter().map(String::as_str));
            break;
        }
        if matches!(arg, "-e" | "-f" | "--expression" | "--file" | "--from-file") {
            has_explicit_script = true;
            i += 2;
            continue;
        }
        if prog == "awk" || prog == "gawk" {
            if matches!(arg, "-F" | "-v") {
                i += 2;
                continue;
            }
        }
        if prog == "jq" && matches!(arg, "--arg" | "--argjson" | "--slurpfile" | "--rawfile") {
            i += 3;
            continue;
        }
        if arg.starts_with('-') {
            i += 1;
            continue;
        }
        positional.push(arg);
        i += 1;
    }
    if has_explicit_script {
        positional.first().map(|s| (*s).to_string())
    } else {
        positional.get(1).map(|s| (*s).to_string())
    }
}

pub(super) fn extract_list_path(prog: &str, args: &[String]) -> Option<String> {
    let mut i = 0;
    while i < args.len() {
        let arg = args[i].as_str();
        let lower = arg.to_ascii_lowercase();
        if matches!(prog, "get-childitem" | "gci") {
            if matches!(lower.as_str(), "-path" | "-literalpath") {
                return args.get(i + 1).cloned();
            }
            if matches!(
                lower.as_str(),
                "-filter" | "-include" | "-exclude" | "-depth" | "-attributes"
            ) {
                i += 2;
                continue;
            }
        }
        if matches!(prog, "find" | "fd" | "tree")
            && matches!(
                arg,
                "-maxdepth" | "-mindepth" | "-name" | "-iname" | "-type" | "-L" | "-I" | "-P"
                    | "-d" | "-e" | "-t"
            )
        {
            i += 2;
            continue;
        }
        if arg == "--" {
            return args.get(i + 1).cloned();
        }
        if arg.starts_with('-') || (prog == "dir" && arg.starts_with('/')) {
            i += 1;
            continue;
        }
        return Some(arg.to_string());
    }
    None
}

pub(super) fn extract_url_host_from_args(prog: &str, args: &[String]) -> Option<String> {
    let mut i = 0;
    let mut fallback_candidate: Option<&str> = None;
    while i < args.len() {
        let arg = args[i].as_str();
        let lower = arg.to_ascii_lowercase();
        if matches!(
            lower.as_str(),
            "-uri" | "--url"
        ) {
            if let Some(url) = args.get(i + 1) {
                if let Some(host) = extract_host(url) {
                    return Some(host);
                }
            }
            i += 2;
            continue;
        }
        if takes_value_for_http(prog, &lower) {
            i += 2;
            continue;
        }
        if arg.starts_with('-') {
            i += 1;
            continue;
        }
        if lower.starts_with("http://") || lower.starts_with("https://") {
            if let Some(host) = extract_host(arg) {
                return Some(host);
            }
        } else if fallback_candidate.is_none() && (arg.contains('.') || arg.starts_with("localhost")) {
            fallback_candidate = Some(arg);
        }
        i += 1;
    }
    fallback_candidate.and_then(extract_host)
}

pub(super) fn takes_value_for_http(prog: &str, flag_lower: &str) -> bool {
    if matches!(
        prog,
        "invoke-webrequest" | "iwr" | "invoke-restmethod" | "irm"
    ) {
        return matches!(
            flag_lower,
            "-method"
                | "-headers"
                | "-body"
                | "-outfile"
                | "-contenttype"
                | "-useragent"
                | "-timeoutsec"
                | "-token"
                | "-authentication"
                | "-credential"
        );
    }
    matches!(
        flag_lower,
        "-h" | "--header"
            | "-d"
            | "--data"
            | "--data-raw"
            | "--data-binary"
            | "--data-urlencode"
            | "-x"
            | "--request"
            | "-o"
            | "--output"
            | "-u"
            | "--user"
            | "--proxy-user"
            | "-a"
            | "--user-agent"
            | "-e"
            | "--referer"
            | "-b"
            | "--cookie"
            | "-c"
            | "--cookie-jar"
            | "-f"
            | "--form"
            | "-m"
            | "--max-time"
            | "--connect-timeout"
            | "-w"
            | "--write-out"
            | "--resolve"
            | "--cacert"
            | "--cert"
            | "--key"
            | "--oauth2-bearer"
            | "-q"
            | "--output-document"
            | "--directory-prefix"
            | "-p"
            | "--post-data"
    )
}

pub fn extract_host(raw: &str) -> Option<String> {
    let trimmed = raw.trim().trim_matches(['"', '\'', '<', '>']);
    if trimmed.is_empty() {
        return None;
    }
    let without_scheme = match trimmed.find("://") {
        Some(idx) => &trimmed[idx + 3..],
        None => trimmed,
    };
    let authority = without_scheme
        .split(['/', '?', '#'])
        .next()
        .unwrap_or("")
        .trim();
    if authority.is_empty() {
        return None;
    }
    let host_port = match authority.rfind('@') {
        Some(idx) => &authority[idx + 1..],
        None => authority,
    };
    let host = if let Some(rest) = host_port.strip_prefix('[') {
        rest.split(']').next().unwrap_or("")
    } else {
        host_port.split(':').next().unwrap_or("")
    };
    let host = host.trim();
    if host.is_empty() || host.contains(char::is_whitespace) || host.contains(REDACTED) {
        return None;
    }
    Some(host.to_string())
}

pub(super) fn first_str<'a>(candidates: &[Option<&'a Value>]) -> Option<&'a str> {
    candidates
        .iter()
        .filter_map(|opt| opt.and_then(Value::as_str))
        .map(str::trim)
        .find(|s| !s.is_empty())
}

pub(super) fn first_value<'a>(candidates: &[Option<&'a Value>]) -> Option<&'a Value> {
    candidates
        .iter()
        .flatten()
        .copied()
        .find(|v| !v.is_null())
}

pub(super) fn parse_maybe_json_string(value: Option<&Value>) -> Option<Value> {
    let v = value?;
    if let Some(raw) = v.as_str() {
        serde_json::from_str::<Value>(raw).ok()
    } else {
        Some(v.clone())
    }
}
