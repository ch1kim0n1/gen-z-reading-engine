use serde::{Deserialize, Serialize};
use uuid::Uuid;

macro_rules! typed_id {
    ($name:ident) => {
        #[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
        #[serde(try_from = "String")]
        pub struct $name(String);

        impl TryFrom<String> for $name {
            type Error = uuid::Error;

            fn try_from(value: String) -> Result<Self, Self::Error> {
                Self::parse(value)
            }
        }

        impl $name {
            pub fn new() -> Self {
                Self(Uuid::new_v4().to_string())
            }

            pub fn parse(value: impl Into<String>) -> Result<Self, uuid::Error> {
                let value = value.into();
                Uuid::parse_str(&value)?;
                Ok(Self(value))
            }

            pub fn as_str(&self) -> &str {
                &self.0
            }
        }

        impl Default for $name {
            fn default() -> Self {
                Self::new()
            }
        }

        impl std::fmt::Display for $name {
            fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
                f.write_str(&self.0)
            }
        }
    };
}

typed_id!(BookId);
typed_id!(EditionId);
typed_id!(RecordId);
typed_id!(JobId);
typed_id!(ModelId);

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct ProviderId(String);

impl ProviderId {
    pub fn new() -> Self {
        Self(Uuid::new_v4().to_string())
    }

    pub fn parse(value: impl Into<String>) -> Result<Self, ProviderIdError> {
        let value = value.into();
        if valid_provider_id(&value) {
            Ok(Self(value))
        } else {
            Err(ProviderIdError)
        }
    }

    pub fn local_llamacpp() -> Self {
        Self("local-llamacpp".to_string())
    }

    pub fn openai_compatible() -> Self {
        Self("openai-compatible".to_string())
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl Default for ProviderId {
    fn default() -> Self {
        Self::new()
    }
}

impl std::fmt::Display for ProviderId {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}

impl Serialize for ProviderId {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: serde::Serializer,
    {
        serializer.serialize_str(&self.0)
    }
}

impl<'de> Deserialize<'de> for ProviderId {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: serde::Deserializer<'de>,
    {
        let value = String::deserialize(deserializer)?;
        Self::parse(value).map_err(serde::de::Error::custom)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
#[error("provider id must be 3-64 lowercase ASCII alphanumeric characters, hyphens or underscores")]
pub struct ProviderIdError;

fn valid_provider_id(value: &str) -> bool {
    (3..=64).contains(&value.len())
        && value
            .chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-' || c == '_')
}

#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct AssetDigest(String);

impl AssetDigest {
    pub fn from_sha256_hex(value: impl Into<String>) -> Result<Self, hex::FromHexError> {
        let value = value.into();
        let bytes = hex::decode(&value)?;
        if bytes.len() != 32 {
            return Err(hex::FromHexError::InvalidStringLength);
        }
        Ok(Self(value.to_ascii_lowercase()))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl std::fmt::Display for AssetDigest {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stable_provider_slugs_are_valid() {
        assert_eq!(ProviderId::local_llamacpp().as_str(), "local-llamacpp");
        assert!(ProviderId::parse("openai-compatible").is_ok());
    }

    #[test]
    fn an_id_that_is_read_must_be_an_id() {
        use serde::de::{IntoDeserializer, value::Error};
        let read = |s: &str| RecordId::deserialize(IntoDeserializer::<Error>::into_deserializer(s));
        let id = RecordId::new();
        assert_eq!(read(id.as_str()).unwrap(), id);
        assert!(read("not-an-id").is_err());
    }

    #[test]
    fn provider_slug_rejects_unsafe_or_empty_values() {
        assert!(ProviderId::parse("").is_err());
        assert!(ProviderId::parse("OpenAI").is_err());
        assert!(ProviderId::parse("bad slash/value").is_err());
    }
}
