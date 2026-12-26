//! Skill mutation adapter — delegates to native ZeroClaw skill APIs.
//!
//! Wraps existing skill search, load, audit, create/patch/archive and
//! cache invalidation. Does NOT duplicate the skill registry.
//! Protects manual/built-in skills from automatic modification.

use super::error::LearningError;
use super::validation::ValidatedOperation;
use std::path::Path;

/// Result of a skill mutation operation.
#[derive(Debug, Clone)]
pub struct SkillMutationResult {
    pub skill_name: String,
    pub operation: String,
    pub new_revision: Option<u32>,
    pub message: String,
}

/// Skill adapter — bridges learning operations to native skill APIs.
///
/// In production, this delegates to:
/// - `ox1337claw_runtime::skills::service::SkillsService` for load/list
/// - `ox1337claw_runtime::skills::creator::SkillCreator` for create
/// - `ox1337claw_runtime::skills::improver::SkillImprover` for patch
/// - `ox1337claw_runtime::skills::tools::skill_manage` for archive
///
/// For now, this provides the interface and validation framework.
pub struct SkillAdapter {
    workspace_dir: std::path::PathBuf,
    protect_manual_skills: bool,
}

impl SkillAdapter {
    /// Create a new skill adapter.
    pub fn new(workspace_dir: &Path, protect_manual_skills: bool) -> Self {
        Self {
            workspace_dir: workspace_dir.to_path_buf(),
            protect_manual_skills,
        }
    }

    /// Apply a validated skill operation.
    ///
    /// Supports: CREATE_SKILL, PATCH_SKILL, ARCHIVE_SKILL, NOOP.
    /// MERGE_SKILLS is deep-mode only.
    pub fn apply(
        &self,
        operation: &ValidatedOperation,
    ) -> Result<SkillMutationResult, LearningError> {
        match operation {
            ValidatedOperation::Noop => Ok(SkillMutationResult {
                skill_name: String::new(),
                operation: "noop".to_string(),
                new_revision: None,
                message: "No operation performed".to_string(),
            }),

            ValidatedOperation::CreateSkill { name, content, .. } => {
                self.create_skill(name, content)
            }

            ValidatedOperation::PatchSkill {
                name,
                expected_version,
                changes,
                ..
            } => self.patch_skill(name, *expected_version, changes),

            ValidatedOperation::ArchiveSkill { name, .. } => self.archive_skill(name),

            ValidatedOperation::MergeSkills { .. } => {
                // Deep mode only — reject in REM/light modes
                Err(LearningError::MutationRejected(
                    "MERGE_SKILLS is only allowed in deep mode".to_string(),
                ))
            }

            _ => Err(LearningError::MutationRejected(format!(
                "Operation not supported by skill adapter: {:?}",
                operation
            ))),
        }
    }

    /// Create a new skill from validated content.
    ///
    /// Writes SKILL.md atomically (temp file + rename) and creates the
    /// skill directory structure. The content should already include
    /// proper YAML frontmatter.
    fn create_skill(
        &self,
        name: &str,
        content: &str,
    ) -> Result<SkillMutationResult, LearningError> {
        // Validate skill name (kebab-case, no path traversal)
        if !is_valid_skill_name(name) {
            return Err(LearningError::MutationRejected(format!(
                "Invalid skill name: {name}"
            )));
        }

        let skills_root = self.workspace_dir.join("skills");
        let skill_dir = skills_root.join(name);
        if skill_dir.exists() {
            return Err(LearningError::MutationRejected(format!(
                "Skill already exists: {name}"
            )));
        }

        // Ensure the skills root exists
        std::fs::create_dir_all(&skills_root).map_err(|e| {
            LearningError::MutationRejected(format!("Failed to create skills dir: {e}"))
        })?;

        // Create the skill directory
        std::fs::create_dir_all(&skill_dir).map_err(|e| {
            LearningError::MutationRejected(format!("Failed to create skill dir: {e}"))
        })?;

        // Write SKILL.md atomically (temp file + rename)
        let skill_path = skill_dir.join("SKILL.md");
        let temp_path = skill_dir.join(".SKILL.md.tmp");

        std::fs::write(&temp_path, content).map_err(|e| {
            LearningError::MutationRejected(format!("Failed to write temp file: {e}"))
        })?;

        std::fs::rename(&temp_path, &skill_path).map_err(|e| {
            let _ = std::fs::remove_file(&temp_path);
            LearningError::MutationRejected(format!("Failed to rename skill file: {e}"))
        })?;

        Ok(SkillMutationResult {
            skill_name: name.to_string(),
            operation: "create".to_string(),
            new_revision: Some(1),
            message: format!("Skill '{name}' created ({} bytes)", content.len()),
        })
    }

    /// Patch an existing skill with optimistic revision check.
    ///
    /// Reads the current SKILL.md, verifies the revision, applies changes,
    /// and writes atomically. Manual/built-in skills are protected.
    fn patch_skill(
        &self,
        name: &str,
        expected_version: u32,
        changes: &[super::validation::SkillChange],
    ) -> Result<SkillMutationResult, LearningError> {
        if !is_valid_skill_name(name) {
            return Err(LearningError::MutationRejected(format!(
                "Invalid skill name: {name}"
            )));
        }

        let skill_path = self
            .workspace_dir
            .join("skills")
            .join(name)
            .join("SKILL.md");
        if !skill_path.exists() {
            return Err(LearningError::MutationRejected(format!(
                "Skill not found: {name}"
            )));
        }

        // Check if this is a manual/built-in skill
        if self.protect_manual_skills && is_protected_skill(&skill_path) {
            return Err(LearningError::MutationRejected(format!(
                "Skill '{name}' is protected (manual or built-in)"
            )));
        }

        // Read current content
        let current_content = std::fs::read_to_string(&skill_path)
            .map_err(|e| LearningError::MutationRejected(format!("Failed to read skill: {e}")))?;

        // Check current revision
        let current_revision = extract_revision(&current_content).unwrap_or(1);
        if current_revision != expected_version {
            return Err(LearningError::MutationRejected(format!(
                "Revision mismatch: expected v{expected_version}, actual v{current_revision}"
            )));
        }

        // Apply changes to the content
        let new_content = apply_skill_changes(&current_content, changes)?;

        // Bump revision in frontmatter
        let new_revision = expected_version + 1;
        let new_content = bump_revision(&new_content, new_revision);

        // Write atomically (temp file + rename)
        let temp_path = skill_path.with_extension("md.tmp");
        std::fs::write(&temp_path, &new_content).map_err(|e| {
            LearningError::MutationRejected(format!("Failed to write temp file: {e}"))
        })?;

        std::fs::rename(&temp_path, &skill_path).map_err(|e| {
            let _ = std::fs::remove_file(&temp_path);
            LearningError::MutationRejected(format!("Failed to rename skill file: {e}"))
        })?;

        Ok(SkillMutationResult {
            skill_name: name.to_string(),
            operation: "patch".to_string(),
            new_revision: Some(new_revision),
            message: format!(
                "Skill '{name}' patched ({} changes, v{} -> v{})",
                changes.len(),
                expected_version,
                new_revision
            ),
        })
    }

    /// Archive a skill (reversible — moves to .archive directory).
    fn archive_skill(&self, name: &str) -> Result<SkillMutationResult, LearningError> {
        if !is_valid_skill_name(name) {
            return Err(LearningError::MutationRejected(format!(
                "Invalid skill name: {name}"
            )));
        }

        let skills_root = self.workspace_dir.join("skills");
        let skill_dir = skills_root.join(name);
        if !skill_dir.exists() {
            return Err(LearningError::MutationRejected(format!(
                "Skill not found: {name}"
            )));
        }

        // Check if protected
        let skill_path = skill_dir.join("SKILL.md");
        if self.protect_manual_skills && is_protected_skill(&skill_path) {
            return Err(LearningError::MutationRejected(format!(
                "Skill '{name}' is protected (manual or built-in)"
            )));
        }

        // Create archive directory if needed
        let archive_dir = skills_root.join(".archive");
        std::fs::create_dir_all(&archive_dir).map_err(|e| {
            LearningError::MutationRejected(format!("Failed to create archive dir: {e}"))
        })?;

        // Move skill directory to archive (reversible)
        let archived_path = archive_dir.join(name);
        if archived_path.exists() {
            return Err(LearningError::MutationRejected(format!(
                "Skill '{name}' already archived"
            )));
        }

        std::fs::rename(&skill_dir, &archived_path).map_err(|e| {
            LearningError::MutationRejected(format!("Failed to archive skill: {e}"))
        })?;

        Ok(SkillMutationResult {
            skill_name: name.to_string(),
            operation: "archive".to_string(),
            new_revision: None,
            message: format!("Skill '{name}' archived (reversible)"),
        })
    }

    /// Check if a skill exists.
    pub fn skill_exists(&self, name: &str) -> bool {
        is_valid_skill_name(name)
            && self
                .workspace_dir
                .join("skills")
                .join(name)
                .join("SKILL.md")
                .exists()
    }

    /// Get the current revision of a skill.
    pub fn get_revision(&self, name: &str) -> Option<u32> {
        let skill_path = self
            .workspace_dir
            .join("skills")
            .join(name)
            .join("SKILL.md");
        let content = std::fs::read_to_string(&skill_path).ok()?;
        extract_revision(&content)
    }
}

/// Validate a skill name (kebab-case, no path traversal).
fn is_valid_skill_name(name: &str) -> bool {
    !name.is_empty()
        && name.len() <= 64
        && !name.contains("..")
        && !name.contains('/')
        && !name.contains('\\')
        && !name.starts_with('.')
        && name
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
}

/// Check if a skill is protected (manual or built-in).
fn is_protected_skill(skill_path: &Path) -> bool {
    // Built-in skills are embedded in the binary, not on disk.
    // Manual skills have a `.manual` marker or are in a protected directory.
    let manual_marker = skill_path.parent().map(|p| p.join(".manual"));
    manual_marker.is_some_and(|p| p.exists())
}

/// Extract revision from SKILL.md frontmatter.
fn extract_revision(content: &str) -> Option<u32> {
    // Look for `revision: N` in frontmatter
    for line in content.lines() {
        if let Some(value) = line.strip_prefix("revision:") {
            return value.trim().parse().ok();
        }
    }
    None
}

/// Apply a list of changes to skill content.
fn apply_skill_changes(
    content: &str,
    changes: &[super::validation::SkillChange],
) -> Result<String, LearningError> {
    let mut result = content.to_string();

    for change in changes {
        result = match change.action {
            super::validation::ChangeAction::Append => {
                format!(
                    "{}\n\n## {}\n\n{}",
                    result.trim_end(),
                    change.section,
                    change.content
                )
            }
            super::validation::ChangeAction::Prepend => {
                format!("## {}\n\n{}\n\n{}", change.section, change.content, result)
            }
            super::validation::ChangeAction::Replace => {
                // Replace the section content
                replace_section(&result, &change.section, &change.content)
            }
            super::validation::ChangeAction::Remove => remove_section(&result, &change.section),
        };
    }

    Ok(result)
}

/// Replace a section's content in markdown.
fn replace_section(content: &str, section: &str, new_content: &str) -> String {
    let header = format!("## {section}");
    let mut result = String::new();
    let mut in_section = false;
    let mut section_replaced = false;

    for line in content.lines() {
        if line.starts_with("## ") {
            if in_section && !section_replaced {
                // Write the replacement before the next section
                result.push_str(new_content);
                result.push('\n');
                section_replaced = true;
            }
            in_section = line.trim() == header;
            if in_section {
                result.push_str(line);
                result.push('\n');
                result.push_str(new_content);
                result.push('\n');
                section_replaced = true;
                continue;
            }
        }
        if !in_section || section_replaced {
            if !(in_section && section_replaced) {
                result.push_str(line);
                result.push('\n');
            }
        }
    }

    result
}

/// Remove a section from markdown.
fn remove_section(content: &str, section: &str) -> String {
    let header = format!("## {section}");
    let mut result = String::new();
    let mut in_section = false;

    for line in content.lines() {
        if line.starts_with("## ") {
            in_section = line.trim() == header;
            if in_section {
                continue;
            }
        }
        if !in_section {
            result.push_str(line);
            result.push('\n');
        }
    }

    result
}

/// Bump the revision number in SKILL.md frontmatter.
fn bump_revision(content: &str, new_revision: u32) -> String {
    let mut result = String::new();
    let mut in_frontmatter = false;
    let mut revision_updated = false;

    for line in content.lines() {
        if line.trim() == "---" {
            in_frontmatter = !in_frontmatter;
            result.push_str(line);
            result.push('\n');
            continue;
        }

        if in_frontmatter && line.starts_with("revision:") && !revision_updated {
            result.push_str(&format!("revision: {new_revision}\n"));
            revision_updated = true;
            continue;
        }

        result.push_str(line);
        result.push('\n');
    }

    // If no revision field existed, add one before the closing ---
    if !revision_updated && content.starts_with("---") {
        // Find the closing --- and insert revision before it
        let parts: Vec<&str> = content.splitn(3, "---").collect();
        if parts.len() >= 3 {
            return format!("---{}revision: {}\n---{}", parts[1], new_revision, parts[2]);
        }
    }

    result
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn valid_skill_names() {
        assert!(is_valid_skill_name("docker-deployment"));
        assert!(is_valid_skill_name("rust-debugging"));
        assert!(is_valid_skill_name("my_skill"));
    }

    #[test]
    fn invalid_skill_names() {
        assert!(!is_valid_skill_name("../etc/passwd"));
        assert!(!is_valid_skill_name("foo/bar"));
        assert!(!is_valid_skill_name(".hidden"));
        assert!(!is_valid_skill_name(""));
        assert!(!is_valid_skill_name(&"a".repeat(65)));
    }

    #[test]
    fn extract_revision_from_frontmatter() {
        let content = "---\nname: test\nrevision: 3\n---\nBody";
        assert_eq!(extract_revision(content), Some(3));
    }

    #[test]
    fn noop_operation_succeeds() {
        let dir = std::env::temp_dir();
        let adapter = SkillAdapter::new(&dir, true);
        let result = adapter.apply(&ValidatedOperation::Noop).unwrap();
        assert_eq!(result.operation, "noop");
    }
}
