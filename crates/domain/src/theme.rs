use serde::{Deserialize, Serialize};

use crate::{BookId, EditionId};

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum VisualContext {
    #[default]
    Global,
    Book {
        book_id: BookId,
        edition_id: Option<EditionId>,
    },
}

/// Data-only semantic theme contract. Color values are semantic roles, not final design tokens.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SemanticTheme {
    pub schema_version: i64,
    pub surface: String,
    pub surface_raised: String,
    pub text_primary: String,
    pub text_secondary: String,
    pub accent: String,
    pub focus: String,
    pub error: String,
    pub warning: String,
    pub success: String,
    pub motion_enabled: bool,
    pub density: String,
}

impl SemanticTheme {
    pub fn provisional_cosmic() -> Self {
        Self {
            schema_version: 1,
            surface: "cosmic.deep".to_string(),
            surface_raised: "cosmic.raised".to_string(),
            text_primary: "neutral.primary".to_string(),
            text_secondary: "neutral.secondary".to_string(),
            accent: "cosmic.accent".to_string(),
            focus: "accessibility.focus".to_string(),
            error: "semantic.error".to_string(),
            warning: "semantic.warning".to_string(),
            success: "semantic.success".to_string(),
            motion_enabled: true,
            density: "compact-shell".to_string(),
        }
    }

    pub fn reduced_motion(mut self) -> Self {
        self.motion_enabled = false;
        self
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct BookVisualProfile {
    pub schema_version: i64,
    pub book_id: BookId,
    pub edition_id: Option<EditionId>,
    pub palette_roles: Vec<String>,
    pub typography_roles: Vec<String>,
    pub motif: Option<String>,
    pub asset_digests: Vec<String>,
    pub provenance: String,
    pub revision: i64,
}

impl BookVisualProfile {
    pub fn validate(&self) -> Result<(), VisualProfileError> {
        if self.schema_version != 1 {
            return Err(VisualProfileError::UnsupportedSchema(self.schema_version));
        }
        if self.palette_roles.is_empty() {
            return Err(VisualProfileError::MissingPalette);
        }
        if self.revision < 1 {
            return Err(VisualProfileError::InvalidRevision);
        }
        if self.provenance.trim().is_empty() {
            return Err(VisualProfileError::MissingProvenance);
        }
        Ok(())
    }
}

#[derive(Debug, thiserror::Error, PartialEq, Eq)]
pub enum VisualProfileError {
    #[error("unsupported visual profile schema {0}")]
    UnsupportedSchema(i64),
    #[error("visual profile has no palette roles")]
    MissingPalette,
    #[error("visual profile revision must be positive")]
    InvalidRevision,
    #[error("visual profile provenance is required")]
    MissingProvenance,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn profile_validation_rejects_bad_schema() {
        let profile = BookVisualProfile {
            schema_version: 99,
            book_id: BookId::new(),
            edition_id: None,
            palette_roles: vec!["surface".into()],
            typography_roles: vec![],
            motif: None,
            asset_digests: vec![],
            provenance: "test".into(),
            revision: 1,
        };
        assert_eq!(
            profile.validate(),
            Err(VisualProfileError::UnsupportedSchema(99))
        );
    }

    #[test]
    fn global_context_is_default() {
        assert_eq!(VisualContext::default(), VisualContext::Global);
    }
}
