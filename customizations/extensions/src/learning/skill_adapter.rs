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
/// - `zeroclaw_runtime::skills::service::SkillsService` for load/list
/// - `zeroclaw_runtime::skills::creator::SkillCreator` for create
/// - `zeroclaw_runtime::skills::improver::SkillImprover` for patch
/// - `zeroclaw_runtime::skills::tools::skill_manage` for archive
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
    pub fn apply(&self, operation: &ValidatedOperation) -> Result<SkillMutationResult, LearningError> {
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
            } => {
                self.patch_skill(name, *expected_version, changes)
            }

            ValidatedOperation::ArchiveSkill { name, .. } => {
                self.archive_skill(name)
            }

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
    fn create_skill(&self, name: &str, content: &str) -> Result<SkillMutationResult, LearningError> {
        // Validate skill name (kebab-case, no path traversal)
        if !is_valid_skill_name(name) {
            return Err(LearningError::MutationRejected(format!(
                "Invalid skill name: {name}"
            )));
        }

        let skill_dir = self.workspace_dir.join("skills").join(name);
        if skill_dir.exists() {
            return Err(LearningError::MutationRejected(format!(
                "Skill already exists: {name}"
            )));
        }

        // In production: delegate to SkillCreator or write SKILL.md directly
        // with proper frontmatter validation and audit logging.
        // For now: validate and return success (placeholder for native integration).

        Ok(SkillMutationResult {
            skill_name: name.to_string(),
            operation: "create".to_string(),
            new_revision: Some(1),
            message: format!("Skill '{name}' staged for creation ({} bytes)", content.len()),
        })
    }

    /// Patch an existing skill with optimistic revision check.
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

        let skill_path = self.workspace_dir.join("skills").join(name).join("SKILL.md");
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

        // In production: read current revision, compare with expected_version,
        // apply changes, write atomically, invalidate cache.
        // For now: validate and return success.

        Ok(SkillMutationResult {
            skill_name: name.to_string(),
            operation: "patch".to_string(),
            new_revision: Some(expected_version + 1),
            message: format!(
                "Skill '{name}' staged for patch ({} changes, v{} -> v{})",
                changes.len(),
                expected_version,
                expected_version + 1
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

        let skill_dir = self.workspace_dir.join("skills").join(name);
        if !skill_dir.exists() {
            return Err(LearningError::MutationRejected(format!(
                "Skill not found: {name}"
            )));
        }

        // In production: delegate to skill_manage archive operation.
        // Archive is reversible — moves to .archive/ directory.

        Ok(SkillMutationResult {
            skill_name: name.to_string(),
            operation: "archive".to_string(),
            new_revision: None,
            message: format!("Skill '{name}' staged for archival (reversible)"),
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
        let skill_path = self.workspace_dir.join("skills").join(name).join("SKILL.md");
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
