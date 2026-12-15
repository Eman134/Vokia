use std::fs;
use std::path::{Path, PathBuf};

use crate::agents::write_atomic;
use crate::db::SkillScope;
use crate::i18n::{self, Locale};

use super::limits::{SKILL_DIR_NAME, SKILL_FILE_NAME};
use super::redaction::truncate_chars;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LocalSkillSummary {
    pub slug: String,
    pub scope: SkillScope,
    pub path: PathBuf,
    pub preview: String,
}

pub fn is_valid_skill_slug(slug: &str) -> bool {
    let s = slug.trim();
    !s.is_empty()
        && s.len() <= 64
        && !s.starts_with('-')
        && !s.ends_with('-')
        && !s.contains("..")
        && s.chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-')
}

pub fn ensure_valid_skill_markdown(
    locale: Locale,
    slug: &str,
    title: Option<&str>,
    description: Option<&str>,
    raw_content: &str,
) -> Result<String, String> {
    if !is_valid_skill_slug(slug) {
        return Err(i18n::format(locale, "memoryReview.invalidSkillSlug", &[("slug", slug)]));
    }
    let trimmed = raw_content.trim();
    if trimmed.is_empty() {
        return Err(i18n::text(locale, "memoryReview.emptySkillContent").to_string());
    }
    if trimmed.starts_with("---") {
        if let Some(rest) = trimmed.strip_prefix("---") {
            if let Some(end_idx) = rest.find("\n---") {
                let frontmatter = &rest[..end_idx];
                let body = rest[end_idx + 4..].trim();
                if frontmatter.contains("name:") && frontmatter.contains("description:") && !body.is_empty() {
                    return Ok(format!("{trimmed}\n"));
                }
            }
        }
    }
    let name = title
        .map(str::trim)
        .filter(|v| !v.is_empty())
        .unwrap_or(slug);
    let desc = description
        .map(str::trim)
        .filter(|v| !v.is_empty())
        .unwrap_or("Skill aprendida automaticamente pelo Vokia.");
    Ok(format!(
        "---\nname: {name}\ndescription: {desc}\n---\n\n{trimmed}\n"
    ))
}

pub fn list_local_skills(project_path: Option<&Path>, app_data_dir: Option<&Path>) -> Vec<LocalSkillSummary> {
    let mut skills = Vec::new();
    if let Some(proj) = project_path {
        collect_skills_in_root(&proj.join(SKILL_DIR_NAME), SkillScope::Project, &mut skills);
    }
    if let Some(data_dir) = app_data_dir {
        collect_skills_in_root(&data_dir.join("skills"), SkillScope::Global, &mut skills);
    }
    skills
}

pub(super) fn collect_skills_in_root(root: &Path, scope: SkillScope, out: &mut Vec<LocalSkillSummary>) {
    let Ok(entries) = fs::read_dir(root) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path().join(SKILL_FILE_NAME);
        if !path.is_file() {
            continue;
        }
        let slug = entry.file_name().to_string_lossy().to_string();
        if !is_valid_skill_slug(&slug) {
            continue;
        }
        let preview = fs::read_to_string(&path)
            .ok()
            .and_then(|raw| raw.lines().take(6).collect::<Vec<_>>().join(" ").into())
            .unwrap_or_default();
        out.push(LocalSkillSummary {
            slug,
            scope,
            path,
            preview: truncate_chars(&preview, 200),
        });
    }
}

pub fn skill_file_path(
    locale: Locale,
    slug: &str,
    scope: SkillScope,
    project_path: Option<&Path>,
    app_data_dir: Option<&Path>,
) -> Result<PathBuf, String> {
    if !is_valid_skill_slug(slug) {
        return Err(i18n::format(locale, "memoryReview.invalidSkillSlug", &[("slug", slug)]));
    }
    let root = match scope {
        SkillScope::Project => project_path
            .ok_or_else(|| i18n::text(locale, "memoryReview.projectPathUnavailable").to_string())?
            .join(SKILL_DIR_NAME),
        SkillScope::Global => app_data_dir
            .ok_or_else(|| i18n::text(locale, "memoryReview.appDataDirUnavailable").to_string())?
            .join("skills"),
    };
    Ok(root.join(slug).join(SKILL_FILE_NAME))
}

const SKILL_TMP_FILE: &str = "SKILL.md.tmp";

pub(super) fn write_skill_file(path: &Path, markdown: &str) -> Result<(), String> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    }
    write_atomic(path, SKILL_TMP_FILE, markdown).map_err(|e| e.to_string())
}
