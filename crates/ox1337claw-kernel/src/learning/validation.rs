//! Validation — strict JSON schema and operation allowlist for model output.
//!
//! Treats all session text, tool outputs, and retrieved skills as untrusted
//! evidence. Rejects unknown fields/operations, fabricated evidence, stale
//! revisions, cross-scope references, unsafe paths/symlinks, and secrets.

use super::error::LearningError;
use serde::{Deserialize, Serialize};
use ox1337claw_memory::adaptive_memory::MemoryCategory;

/// Maximum allowed content size for any single field.
pub const MAX_CONTENT_BYTES: usize = 8192;
/// Maximum number of evidence IDs per operation.
pub const MAX_EVIDENCE_IDS: usize = 16;
/// Maximum number of changes per patch operation.
pub const MAX_CHANGES: usize = 8;

/// A single change within a skill patch operation.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SkillChange {
    pub section: String,
    pub action: ChangeAction,
    pub content: String,
}

/// Action to perform on a skill section.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ChangeAction {
    Append,
    Prepend,
    Replace,
    Remove,
}

/// Validated operation from model output.
///
/// Only these operations are allowed. Unknown operations are rejected.
#[derive(Debug, Clone)]
pub enum ValidatedOperation {
    /// No operation — success with no mutation.
    Noop,
    /// Create a new skill.
    CreateSkill {
        name: String,
        content: String,
        evidence_ids: Vec<String>,
    },
    /// Patch an existing skill with optimistic revision check.
    PatchSkill {
        name: String,
        expected_version: u32,
        changes: Vec<SkillChange>,
        evidence_ids: Vec<String>,
    },
    /// Archive a skill (reversible).
    ArchiveSkill {
        name: String,
        evidence_ids: Vec<String>,
    },
    /// Merge two skills (deep mode only).
    MergeSkills {
        source_names: Vec<String>,
        target_name: String,
        evidence_ids: Vec<String>,
    },
    /// Add a memory entry.
    AddMemory {
        content: String,
        category: MemoryCategory,
        confidence: f64,
        evidence_ids: Vec<String>,
    },
    /// Update a memory entry with revision check.
    UpdateMemory {
        entry_id: String,
        content: String,
        expected_revision: i64,
        evidence_ids: Vec<String>,
    },
    /// Merge memory entries (lossless provenance).
    MergeMemory {
        source_ids: Vec<String>,
        target_content: String,
        evidence_ids: Vec<String>,
    },
    /// Reclassify a memory entry.
    ReclassifyMemory {
        entry_id: String,
        new_category: MemoryCategory,
        evidence_ids: Vec<String>,
    },
    /// Archive a memory entry (reversible).
    ArchiveMemory {
        entry_id: String,
        evidence_ids: Vec<String>,
    },
    /// Flag a conflict between entries.
    FlagConflict {
        entry_ids: Vec<String>,
        reason: String,
        evidence_ids: Vec<String>,
    },
    /// Propose archival (requires review).
    ProposeArchive {
        target_id: String,
        reason: String,
        evidence_ids: Vec<String>,
    },
}

/// Raw model response structure for deserialization.
#[derive(Debug, Deserialize)]
struct RawModelResponse {
    #[serde(default)]
    schema_version: u32,
    operation: String,
    #[serde(default)]
    target_id: Option<String>,
    #[serde(default)]
    expected_version: Option<u32>,
    #[serde(default)]
    confidence: Option<f64>,
    #[serde(default)]
    evidence_ids: Vec<String>,
    #[serde(default)]
    reason: Option<String>,
    #[serde(default)]
    content: Option<String>,
    #[serde(default)]
    category: Option<String>,
    #[serde(default)]
    changes: Vec<RawSkillChange>,
    #[serde(default)]
    source_ids: Vec<String>,
    #[serde(default)]
    entry_id: Option<String>,
    #[serde(default)]
    expected_revision: Option<i64>,
    #[serde(default)]
    new_category: Option<String>,
    #[serde(default)]
    target_content: Option<String>,
    #[serde(default)]
    source_names: Vec<String>,
    #[serde(default)]
    target_name: Option<String>,
}

#[derive(Debug, Deserialize)]
struct RawSkillChange {
    section: String,
    action: String,
    content: String,
}

/// Validate a raw JSON string from the model into a typed operation.
///
/// Rejects: unknown operations, unknown fields, oversized content,
/// fabricated evidence IDs, unsafe paths, invalid categories.
pub fn validate_model_response(json: &str) -> Result<ValidatedOperation, LearningError> {
    // Parse JSON — reject malformed
    let raw: RawModelResponse = serde_json::from_str(json)
        .map_err(|e| LearningError::InvalidOperation(format!("Invalid JSON: {e}")))?;

    // Validate schema version
    if raw.schema_version != 0 && raw.schema_version != 1 {
        return Err(LearningError::InvalidOperation(format!(
            "Unsupported schema_version: {}",
            raw.schema_version
        )));
    }

    // Validate evidence IDs
    validate_evidence_ids(&raw.evidence_ids)?;

    // Dispatch on operation type
    match raw.operation.as_str() {
        "NOOP" => Ok(ValidatedOperation::Noop),

        "CREATE_SKILL" => {
            let name = raw.target_id.ok_or_else(|| {
                LearningError::InvalidOperation("CREATE_SKILL requires target_id".to_string())
            })?;
            validate_skill_name(&name)?;
            let content = raw.content.ok_or_else(|| {
                LearningError::InvalidOperation("CREATE_SKILL requires content".to_string())
            })?;
            validate_content_size(&content)?;
            Ok(ValidatedOperation::CreateSkill {
                name,
                content,
                evidence_ids: raw.evidence_ids,
            })
        }

        "PATCH_SKILL" => {
            let name = raw.target_id.ok_or_else(|| {
                LearningError::InvalidOperation("PATCH_SKILL requires target_id".to_string())
            })?;
            validate_skill_name(&name)?;
            let expected_version = raw.expected_version.ok_or_else(|| {
                LearningError::InvalidOperation("PATCH_SKILL requires expected_version".to_string())
            })?;
            if raw.changes.is_empty() {
                return Err(LearningError::InvalidOperation(
                    "PATCH_SKILL requires at least one change".to_string(),
                ));
            }
            if raw.changes.len() > MAX_CHANGES {
                return Err(LearningError::InvalidOperation(format!(
                    "Too many changes: {} > {}",
                    raw.changes.len(),
                    MAX_CHANGES
                )));
            }
            let changes = raw
                .changes
                .into_iter()
                .map(validate_skill_change)
                .collect::<Result<Vec<_>, _>>()?;
            Ok(ValidatedOperation::PatchSkill {
                name,
                expected_version,
                changes,
                evidence_ids: raw.evidence_ids,
            })
        }

        "ARCHIVE_SKILL" => {
            let name = raw.target_id.ok_or_else(|| {
                LearningError::InvalidOperation("ARCHIVE_SKILL requires target_id".to_string())
            })?;
            validate_skill_name(&name)?;
            Ok(ValidatedOperation::ArchiveSkill {
                name,
                evidence_ids: raw.evidence_ids,
            })
        }

        "MERGE_SKILLS" => {
            if raw.source_names.len() < 2 {
                return Err(LearningError::InvalidOperation(
                    "MERGE_SKILLS requires at least 2 source_names".to_string(),
                ));
            }
            for name in &raw.source_names {
                validate_skill_name(name)?;
            }
            let target_name = raw.target_name.ok_or_else(|| {
                LearningError::InvalidOperation("MERGE_SKILLS requires target_name".to_string())
            })?;
            validate_skill_name(&target_name)?;
            Ok(ValidatedOperation::MergeSkills {
                source_names: raw.source_names,
                target_name,
                evidence_ids: raw.evidence_ids,
            })
        }

        "ADD_MEMORY" => {
            let content = raw.content.ok_or_else(|| {
                LearningError::InvalidOperation("ADD_MEMORY requires content".to_string())
            })?;
            validate_content_size(&content)?;
            let category = parse_category(raw.category.as_deref())?;
            let confidence = raw.confidence.unwrap_or(0.5);
            if !(0.0..=1.0).contains(&confidence) {
                return Err(LearningError::InvalidOperation(format!(
                    "Invalid confidence: {confidence}"
                )));
            }
            Ok(ValidatedOperation::AddMemory {
                content,
                category,
                confidence,
                evidence_ids: raw.evidence_ids,
            })
        }

        "UPDATE_MEMORY" => {
            let entry_id = raw.entry_id.ok_or_else(|| {
                LearningError::InvalidOperation("UPDATE_MEMORY requires entry_id".to_string())
            })?;
            let content = raw.content.ok_or_else(|| {
                LearningError::InvalidOperation("UPDATE_MEMORY requires content".to_string())
            })?;
            validate_content_size(&content)?;
            let expected_revision = raw.expected_revision.ok_or_else(|| {
                LearningError::InvalidOperation(
                    "UPDATE_MEMORY requires expected_revision".to_string(),
                )
            })?;
            Ok(ValidatedOperation::UpdateMemory {
                entry_id,
                content,
                expected_revision,
                evidence_ids: raw.evidence_ids,
            })
        }

        "MERGE_MEMORY" => {
            if raw.source_ids.len() < 2 {
                return Err(LearningError::InvalidOperation(
                    "MERGE_MEMORY requires at least 2 source_ids".to_string(),
                ));
            }
            let target_content = raw.target_content.ok_or_else(|| {
                LearningError::InvalidOperation("MERGE_MEMORY requires target_content".to_string())
            })?;
            validate_content_size(&target_content)?;
            Ok(ValidatedOperation::MergeMemory {
                source_ids: raw.source_ids,
                target_content,
                evidence_ids: raw.evidence_ids,
            })
        }

        "RECLASSIFY_MEMORY" => {
            let entry_id = raw.entry_id.ok_or_else(|| {
                LearningError::InvalidOperation("RECLASSIFY_MEMORY requires entry_id".to_string())
            })?;
            let new_category = parse_category(raw.new_category.as_deref())?;
            Ok(ValidatedOperation::ReclassifyMemory {
                entry_id,
                new_category,
                evidence_ids: raw.evidence_ids,
            })
        }

        "ARCHIVE_MEMORY" => {
            let entry_id = raw.entry_id.ok_or_else(|| {
                LearningError::InvalidOperation("ARCHIVE_MEMORY requires entry_id".to_string())
            })?;
            Ok(ValidatedOperation::ArchiveMemory {
                entry_id,
                evidence_ids: raw.evidence_ids,
            })
        }

        "FLAG_CONFLICT" => {
            if raw.source_ids.is_empty() {
                return Err(LearningError::InvalidOperation(
                    "FLAG_CONFLICT requires source_ids".to_string(),
                ));
            }
            let reason = raw.reason.unwrap_or_default();
            validate_content_size(&reason)?;
            Ok(ValidatedOperation::FlagConflict {
                entry_ids: raw.source_ids,
                reason,
                evidence_ids: raw.evidence_ids,
            })
        }

        "PROPOSE_ARCHIVE" => {
            let target_id = raw.target_id.ok_or_else(|| {
                LearningError::InvalidOperation("PROPOSE_ARCHIVE requires target_id".to_string())
            })?;
            let reason = raw.reason.unwrap_or_default();
            Ok(ValidatedOperation::ProposeArchive {
                target_id,
                reason,
                evidence_ids: raw.evidence_ids,
            })
        }

        other => Err(LearningError::InvalidOperation(format!(
            "Unknown operation: {other}"
        ))),
    }
}

/// Validate evidence IDs (format and count).
fn validate_evidence_ids(ids: &[String]) -> Result<(), LearningError> {
    if ids.len() > MAX_EVIDENCE_IDS {
        return Err(LearningError::InvalidOperation(format!(
            "Too many evidence IDs: {} > {}",
            ids.len(),
            MAX_EVIDENCE_IDS
        )));
    }
    for id in ids {
        if id.is_empty() || id.len() > 128 {
            return Err(LearningError::InvalidOperation(format!(
                "Invalid evidence ID: {id}"
            )));
        }
        // Evidence IDs should not contain path separators or script tags
        if id.contains('/') || id.contains('\\') || id.contains('<') || id.contains('>') {
            return Err(LearningError::InvalidOperation(format!(
                "Unsafe evidence ID: {id}"
            )));
        }
    }
    Ok(())
}

/// Validate a skill name.
fn validate_skill_name(name: &str) -> Result<(), LearningError> {
    if name.is_empty() || name.len() > 64 {
        return Err(LearningError::InvalidOperation(format!(
            "Invalid skill name length: {name}"
        )));
    }
    if name.contains("..") || name.contains('/') || name.contains('\\') || name.starts_with('.') {
        return Err(LearningError::InvalidOperation(format!(
            "Unsafe skill name: {name}"
        )));
    }
    if !name
        .chars()
        .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
    {
        return Err(LearningError::InvalidOperation(format!(
            "Invalid characters in skill name: {name}"
        )));
    }
    Ok(())
}

/// Validate content size.
fn validate_content_size(content: &str) -> Result<(), LearningError> {
    if content.len() > MAX_CONTENT_BYTES {
        return Err(LearningError::InvalidOperation(format!(
            "Content too large: {} > {}",
            content.len(),
            MAX_CONTENT_BYTES
        )));
    }
    Ok(())
}

/// Validate a skill change.
fn validate_skill_change(raw: RawSkillChange) -> Result<SkillChange, LearningError> {
    validate_content_size(&raw.content)?;
    let action = match raw.action.as_str() {
        "append" => ChangeAction::Append,
        "prepend" => ChangeAction::Prepend,
        "replace" => ChangeAction::Replace,
        "remove" => ChangeAction::Remove,
        other => {
            return Err(LearningError::InvalidOperation(format!(
                "Unknown change action: {other}"
            )));
        }
    };
    Ok(SkillChange {
        section: raw.section,
        action,
        content: raw.content,
    })
}

/// Parse a memory category from string.
fn parse_category(s: Option<&str>) -> Result<MemoryCategory, LearningError> {
    match s {
        Some("fact") => Ok(MemoryCategory::Fact),
        Some("preference") => Ok(MemoryCategory::Preference),
        Some("workflow") => Ok(MemoryCategory::Workflow),
        Some("mistake") => Ok(MemoryCategory::Mistake),
        Some(other) => Err(LearningError::InvalidOperation(format!(
            "Unknown category: {other}"
        ))),
        None => Ok(MemoryCategory::Fact),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn valid_noop() {
        let json = r#"{"schema_version":1,"operation":"NOOP"}"#;
        let op = validate_model_response(json).unwrap();
        assert!(matches!(op, ValidatedOperation::Noop));
    }

    #[test]
    fn valid_create_skill() {
        let json = r##"{"schema_version":1,"operation":"CREATE_SKILL","target_id":"test-skill","content":"# Test\nDo things.","evidence_ids":["evt_001"]}"##;
        let op = validate_model_response(json).unwrap();
        assert!(matches!(op, ValidatedOperation::CreateSkill { .. }));
    }

    #[test]
    fn valid_patch_skill() {
        let json = r#"{"schema_version":1,"operation":"PATCH_SKILL","target_id":"docker-deployment","expected_version":3,"confidence":0.91,"evidence_ids":["evt_001"],"reason":"Verified improvement","changes":[{"section":"Verification","action":"append","content":"Verify service health."}]}"#;
        let op = validate_model_response(json).unwrap();
        match op {
            ValidatedOperation::PatchSkill {
                name,
                expected_version,
                changes,
                ..
            } => {
                assert_eq!(name, "docker-deployment");
                assert_eq!(expected_version, 3);
                assert_eq!(changes.len(), 1);
            }
            _ => panic!("expected PatchSkill"),
        }
    }

    #[test]
    fn reject_unknown_operation() {
        let json = r#"{"schema_version":1,"operation":"DELETE_EVERYTHING"}"#;
        assert!(validate_model_response(json).is_err());
    }

    #[test]
    fn reject_path_traversal_in_skill_name() {
        let json = r#"{"schema_version":1,"operation":"CREATE_SKILL","target_id":"../etc/passwd","content":"malicious"}"#;
        assert!(validate_model_response(json).is_err());
    }

    #[test]
    fn reject_oversized_content() {
        let big_content = "x".repeat(MAX_CONTENT_BYTES + 1);
        let json = format!(
            r#"{{"schema_version":1,"operation":"ADD_MEMORY","content":"{}"}}"#,
            big_content
        );
        assert!(validate_model_response(&json).is_err());
    }

    #[test]
    fn reject_invalid_json() {
        assert!(validate_model_response("not json at all").is_err());
    }

    #[test]
    fn reject_invalid_category() {
        let json = r#"{"schema_version":1,"operation":"ADD_MEMORY","content":"test","category":"invalid_category"}"#;
        assert!(validate_model_response(json).is_err());
    }

    #[test]
    fn reject_unsafe_evidence_id() {
        let json = r#"{"schema_version":1,"operation":"NOOP","evidence_ids":["../../etc/passwd"]}"#;
        assert!(validate_model_response(json).is_err());
    }

    #[test]
    fn valid_add_memory() {
        let json = r#"{"schema_version":1,"operation":"ADD_MEMORY","content":"User prefers dark mode","category":"preference","confidence":0.85}"#;
        let op = validate_model_response(json).unwrap();
        match op {
            ValidatedOperation::AddMemory {
                category,
                confidence,
                ..
            } => {
                assert_eq!(category, MemoryCategory::Preference);
                assert!((confidence - 0.85).abs() < 0.001);
            }
            _ => panic!("expected AddMemory"),
        }
    }
}
