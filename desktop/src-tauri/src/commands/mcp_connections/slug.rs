const MAX_SLUG_LEN: usize = 40;

// Id estável de conector: minúsculas, só [a-z0-9_] e hífen colapsado no lugar do resto, até 40 chars.
pub(super) fn slug(name: &str) -> String {
    let mut out = String::with_capacity(name.len().min(MAX_SLUG_LEN));
    let mut last_dash = false;
    for c in name.to_lowercase().chars() {
        let mapped = if c.is_ascii_alphanumeric() || c == '_' {
            last_dash = false;
            c
        } else {
            if last_dash {
                continue;
            }
            last_dash = true;
            '-'
        };
        if out.len() >= MAX_SLUG_LEN {
            break;
        }
        out.push(mapped);
    }
    out.trim_matches('-').to_string()
}
