pub mod ids;
pub mod theme;

pub use ids::{AssetDigest, BookId, EditionId, JobId, ModelId, ProviderId, RecordId};
pub use theme::{BookVisualProfile, SemanticTheme, VisualContext, VisualProfileError};

/// Version of the database. An older app refuses a library with a higher one.
pub const SCHEMA_VERSION: i64 = 2;
/// Version of what a record holds. It also travels in library copies, where an
/// older app refuses a higher one, so it only rises when records change.
pub const RECORD_VERSION: i64 = 1;

pub fn utc_now_iso() -> String {
    time::OffsetDateTime::now_utc()
        .format(&time::format_description::well_known::Rfc3339)
        .unwrap_or_else(|_| "1970-01-01T00:00:00Z".to_string())
}
