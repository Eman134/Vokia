use super::sanitize::file_basename;

pub(super) const MAX_UNWRAP_DEPTH: usize = 8;

pub(super) fn unwrap_shell_command(command: &str, depth: usize) -> String {
    if depth >= MAX_UNWRAP_DEPTH {
        return command.to_string();
    }
    let tokens = tokenize_shell(command);
    if tokens.is_empty() {
        return command.to_string();
    }
    let stripped = strip_command_prefixes(&tokens);
    let Some(first) = stripped.first() else {
        return command.to_string();
    };
    let prog = normalize_program(first);
    let args = &stripped[1..];
    let inner = match prog.as_str() {
        "bash" | "sh" | "zsh" | "dash" | "fish" | "ash" => extract_posix_shell_arg(args),
        "cmd" => extract_cmd_arg(args),
        "pwsh" | "powershell" => extract_pwsh_arg(args),
        _ => None,
    };
    match inner {
        Some(next) if !next.trim().is_empty() => unwrap_shell_command(&next, depth + 1),
        _ => command.to_string(),
    }
}

pub(super) fn extract_posix_shell_arg(args: &[String]) -> Option<String> {
    let mut i = 0;
    while i < args.len() {
        let arg = args[i].as_str();
        if arg == "--" {
            return None;
        }
        if arg == "-o" || arg == "+o" {
            i += 2;
            continue;
        }
        if arg.starts_with('-') && !arg.starts_with("--") && arg.len() > 1 {
            if arg[1..].contains('c') {
                return args.get(i + 1).cloned();
            }
            i += 1;
            continue;
        }
        return None;
    }
    None
}

pub(super) fn extract_cmd_arg(args: &[String]) -> Option<String> {
    for (idx, arg) in args.iter().enumerate() {
        if arg.eq_ignore_ascii_case("/c") || arg.eq_ignore_ascii_case("/k") {
            let rest = &args[idx + 1..];
            if rest.is_empty() {
                return None;
            }
            return Some(if rest.len() == 1 {
                rest[0].clone()
            } else {
                rest.join(" ")
            });
        }
    }
    None
}

pub(super) fn extract_pwsh_arg(args: &[String]) -> Option<String> {
    let mut i = 0;
    while i < args.len() {
        let lower = args[i].to_ascii_lowercase();
        match lower.as_str() {
            "-c" | "-command" => {
                let rest = &args[i + 1..];
                if rest.is_empty() {
                    return None;
                }
                return Some(if rest.len() == 1 {
                    rest[0].clone()
                } else {
                    rest.join(" ")
                });
            }
            "-executionpolicy" | "-ep" | "-windowstyle" | "-w" | "-workingdirectory"
            | "-wd" | "-inputformat" | "-outputformat" | "-configurationname" => {
                i += 2;
            }
            s if s.starts_with('-') => {
                i += 1;
            }
            _ => return None,
        }
    }
    None
}

pub(super) fn first_meaningful_segment(command: &str) -> Option<&str> {
    let segments = split_chain_segments(command);
    for seg in segments {
        let trimmed = seg.trim();
        if trimmed.is_empty() {
            continue;
        }
        // Take the first command in a pipeline (`cmd1 | cmd2`)
        let first_pipe = split_first_pipe(trimmed).trim();
        if first_pipe.is_empty() || is_setup_command(first_pipe) {
            continue;
        }
        return Some(first_pipe);
    }
    None
}

pub(super) fn split_chain_segments(command: &str) -> Vec<&str> {
    let mut parts = Vec::new();
    let bytes = command.as_bytes();
    let mut start = 0;
    let mut i = 0;
    let mut in_single = false;
    let mut in_double = false;
    while i < bytes.len() {
        let b = bytes[i];
        if in_single {
            if b == b'\'' {
                in_single = false;
            }
            i += 1;
            continue;
        }
        if in_double {
            if b == b'\\' && i + 1 < bytes.len() && (bytes[i + 1] == b'"' || bytes[i + 1] == b'\\') {
                i += 2;
                continue;
            }
            if b == b'"' {
                in_double = false;
            }
            i += 1;
            continue;
        }
        match b {
            b'\'' => {
                in_single = true;
                i += 1;
            }
            b'"' => {
                in_double = true;
                i += 1;
            }
            b';' | b'\n' => {
                parts.push(&command[start..i]);
                i += 1;
                start = i;
            }
            b'&' if i + 1 < bytes.len() && bytes[i + 1] == b'&' => {
                parts.push(&command[start..i]);
                i += 2;
                start = i;
            }
            b'|' if i + 1 < bytes.len() && bytes[i + 1] == b'|' => {
                parts.push(&command[start..i]);
                i += 2;
                start = i;
            }
            _ => i += 1,
        }
    }
    parts.push(&command[start..]);
    parts
}

pub(super) fn split_first_pipe(segment: &str) -> &str {
    let bytes = segment.as_bytes();
    let mut i = 0;
    let mut in_single = false;
    let mut in_double = false;
    while i < bytes.len() {
        let b = bytes[i];
        if in_single {
            if b == b'\'' {
                in_single = false;
            }
            i += 1;
            continue;
        }
        if in_double {
            if b == b'\\' && i + 1 < bytes.len() && (bytes[i + 1] == b'"' || bytes[i + 1] == b'\\') {
                i += 2;
                continue;
            }
            if b == b'"' {
                in_double = false;
            }
            i += 1;
            continue;
        }
        match b {
            b'\'' => in_single = true,
            b'"' => in_double = true,
            b'|' if bytes.get(i + 1) != Some(&b'|') => return &segment[..i],
            _ => {}
        }
        i += 1;
    }
    segment
}

pub(super) fn is_setup_command(segment: &str) -> bool {
    let tokens = tokenize_shell(segment);
    let Some(first) = tokens.first() else {
        return true;
    };
    let lower = normalize_program(first);
    if matches!(
        lower.as_str(),
        "cd" | "set-location" | "sl" | "pushd" | "popd" | "export" | "unset" | "true" | ":"
    ) {
        return true;
    }
    if lower == "set" && tokens.get(1).is_some_and(|t| t.contains('=') || t.starts_with('-')) {
        return true;
    }
    if first.starts_with("$env:") || first.starts_with("$ENV:") {
        return true;
    }
    if tokens.iter().all(|t| is_env_assignment(t)) {
        return true;
    }
    false
}

pub(super) fn tokenize_shell(input: &str) -> Vec<String> {
    let mut tokens = Vec::new();
    let mut current = String::new();
    let mut in_token = false;
    let mut in_single = false;
    let mut in_double = false;
    let mut chars = input.chars().peekable();

    while let Some(ch) = chars.next() {
        if in_single {
            if ch == '\'' {
                in_single = false;
            } else {
                current.push(ch);
            }
            continue;
        }
        if in_double {
            if ch == '\\' {
                if let Some(&next) = chars.peek() {
                    if next == '"' || next == '\\' {
                        if let Some(escaped) = chars.next() {
                            current.push(escaped);
                        }
                        continue;
                    }
                }
                current.push(ch);
            } else if ch == '"' {
                in_double = false;
            } else {
                current.push(ch);
            }
            continue;
        }
        match ch {
            '\'' => {
                in_single = true;
                in_token = true;
            }
            '"' => {
                in_double = true;
                in_token = true;
            }
            '\\' => {
                if let Some(&next) = chars.peek() {
                    if next.is_whitespace() || next == '"' || next == '\'' {
                        if let Some(escaped) = chars.next() {
                            current.push(escaped);
                        }
                        in_token = true;
                        continue;
                    }
                }
                current.push(ch);
                in_token = true;
            }
            c if c.is_whitespace() => {
                if in_token {
                    tokens.push(std::mem::take(&mut current));
                    in_token = false;
                }
            }
            _ => {
                current.push(ch);
                in_token = true;
            }
        }
    }
    if in_token {
        tokens.push(current);
    }
    tokens
}

pub(super) fn strip_command_prefixes(tokens: &[String]) -> &[String] {
    let mut i = 0;
    while i < tokens.len() {
        let tok = tokens[i].as_str();
        if is_env_assignment(tok) {
            i += 1;
            continue;
        }
        let lower = normalize_program(tok);
        match lower.as_str() {
            "sudo" => {
                i += 1;
                while i < tokens.len() && tokens[i].starts_with('-') {
                    let flag = tokens[i].as_str();
                    i += if matches!(flag, "-u" | "-g" | "-C" | "-p" | "-r" | "-t" | "-T") {
                        2
                    } else {
                        1
                    };
                }
            }
            "env" => {
                i += 1;
                while i < tokens.len() {
                    let t = tokens[i].as_str();
                    if t == "--" {
                        i += 1;
                        break;
                    }
                    if matches!(t, "-u" | "-C" | "-S" | "-P") {
                        i += 2;
                        continue;
                    }
                    if t.starts_with('-') || is_env_assignment(t) {
                        i += 1;
                        continue;
                    }
                    break;
                }
            }
            "command" | "nohup" | "time" => {
                i += 1;
                while i < tokens.len() && tokens[i].starts_with('-') {
                    i += 1;
                }
            }
            "nice" => {
                i += 1;
                if tokens.get(i).map(String::as_str) == Some("-n") {
                    i += 2;
                }
            }
            "timeout" => {
                i += 1;
                while i < tokens.len() && tokens[i].starts_with('-') {
                    let flag = tokens[i].as_str();
                    i += if matches!(flag, "-k" | "-s" | "--signal" | "--kill-after") {
                        2
                    } else {
                        1
                    };
                }
                if i < tokens.len() {
                    i += 1; // duration argument
                }
            }
            _ => break,
        }
    }
    &tokens[i.min(tokens.len())..]
}

pub(super) fn is_env_assignment(token: &str) -> bool {
    let Some((name, _)) = token.split_once('=') else {
        return false;
    };
    !name.is_empty()
        && !name.starts_with('-')
        && name
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '_')
        && name
            .chars()
            .next()
            .is_some_and(|c| c.is_ascii_alphabetic() || c == '_')
}

pub(super) fn normalize_program(raw: &str) -> String {
    let base = file_basename(raw);
    let lower = base.to_ascii_lowercase();
    for ext in [".exe", ".cmd", ".bat", ".ps1"] {
        if let Some(stripped) = lower.strip_suffix(ext) {
            return stripped.to_string();
        }
    }
    lower
}
