// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — strict installed application manifest parser
// Copyright (C) 2026 Alessandro Ceccarelli

//! Parses the versioned on-disk application manifest contract.
//!
//! Parsing validates syntax and semantic declarations only. It does not
//! authenticate RPM ownership, signatures, installer provenance or files.

use std::collections::BTreeSet;
use std::path::Path;

use serde::Deserializer;
use serde::de::{DeserializeSeed, MapAccess, SeqAccess, Visitor};
use std::fmt;

use aurea_desktop_api::application::{ApplicationManifest, ManifestError};

const MAX_MANIFEST_BYTES: usize = 64 * 1024;
const MAX_EXECUTABLES: usize = 64;
const MAX_EXECUTABLE_ID_BYTES: usize = 64;
const MAX_EXECUTABLE_PATH_BYTES: usize = 1024;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ApplicationExecutable {
    pub id: String,
    /// Normalized path relative to the verified package payload root.
    pub path: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ParsedApplicationInstallManifest {
    pub application: ApplicationManifest,
    pub executables: Vec<ApplicationExecutable>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ApplicationInstallManifestError {
    Empty,
    TooLarge,
    InvalidUtf8,
    InvalidJson,
    UnsupportedSchemaVersion,
    InvalidApplication(ManifestError),
    MissingExecutables,
    TooManyExecutables,
    InvalidExecutableId,
    DuplicateExecutableId,
    InvalidExecutablePath,
}

#[derive(serde::Deserialize)]
#[serde(deny_unknown_fields)]
struct InstallManifestDocument {
    schema_version: u32,
    application: ApplicationManifest,
    executables: Vec<ExecutableDocument>,
}

#[derive(serde::Deserialize)]
#[serde(deny_unknown_fields)]
struct ExecutableDocument {
    id: String,
    path: String,
}

/// Maximum number of nested JSON arrays/objects accepted by security metadata.
const MAX_JSON_CONTAINER_DEPTH: usize = 16;

/// Validates JSON without first materializing it into a map, so duplicate keys
/// (including differently escaped spellings of the same key) cannot disappear.
pub(super) fn validate_json_structure(bytes: &[u8]) -> Result<(), serde_json::Error> {
    let mut deserializer = serde_json::Deserializer::from_slice(bytes);
    JsonStructureSeed { depth: 0 }.deserialize(&mut deserializer)?;
    deserializer.end()
}

struct JsonStructureSeed {
    depth: usize,
}

impl<'de> DeserializeSeed<'de> for JsonStructureSeed {
    type Value = ();

    fn deserialize<D>(self, deserializer: D) -> Result<Self::Value, D::Error>
    where
        D: Deserializer<'de>,
    {
        deserializer.deserialize_any(JsonStructureVisitor { depth: self.depth })
    }
}

struct JsonStructureVisitor {
    depth: usize,
}

impl<'de> Visitor<'de> for JsonStructureVisitor {
    type Value = ();

    fn expecting(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("a JSON value with unique object keys and bounded nesting")
    }

    fn visit_bool<E>(self, _: bool) -> Result<(), E> {
        Ok(())
    }
    fn visit_i64<E>(self, _: i64) -> Result<(), E> {
        Ok(())
    }
    fn visit_u64<E>(self, _: u64) -> Result<(), E> {
        Ok(())
    }
    fn visit_f64<E>(self, _: f64) -> Result<(), E> {
        Ok(())
    }
    fn visit_str<E>(self, _: &str) -> Result<(), E> {
        Ok(())
    }
    fn visit_borrowed_str<E>(self, _: &'de str) -> Result<(), E> {
        Ok(())
    }
    fn visit_string<E>(self, _: String) -> Result<(), E> {
        Ok(())
    }
    fn visit_unit<E>(self) -> Result<(), E> {
        Ok(())
    }
    fn visit_none<E>(self) -> Result<(), E> {
        Ok(())
    }
    fn visit_some<D>(self, deserializer: D) -> Result<(), D::Error>
    where
        D: Deserializer<'de>,
    {
        JsonStructureSeed { depth: self.depth }.deserialize(deserializer)
    }

    fn visit_seq<A>(self, mut sequence: A) -> Result<(), A::Error>
    where
        A: SeqAccess<'de>,
    {
        if self.depth >= MAX_JSON_CONTAINER_DEPTH {
            return Err(serde::de::Error::custom("JSON nesting limit exceeded"));
        }
        while sequence
            .next_element_seed(JsonStructureSeed {
                depth: self.depth + 1,
            })?
            .is_some()
        {}
        Ok(())
    }

    fn visit_map<A>(self, mut map: A) -> Result<(), A::Error>
    where
        A: MapAccess<'de>,
    {
        if self.depth >= MAX_JSON_CONTAINER_DEPTH {
            return Err(serde::de::Error::custom("JSON nesting limit exceeded"));
        }
        let mut keys = BTreeSet::new();
        while let Some(key) = map.next_key::<String>()? {
            if !keys.insert(key) {
                return Err(serde::de::Error::custom("duplicate JSON object key"));
            }
            map.next_value_seed(JsonStructureSeed {
                depth: self.depth + 1,
            })?;
        }
        Ok(())
    }
}

/// Parses a version-1 application installation manifest.
///
/// Struct deserialization rejects duplicate known fields; deny_unknown_fields
/// rejects unrecognized fields at the envelope and application levels.
pub fn parse_application_install_manifest(
    bytes: &[u8],
) -> Result<ParsedApplicationInstallManifest, ApplicationInstallManifestError> {
    if bytes.is_empty() {
        return Err(ApplicationInstallManifestError::Empty);
    }
    if bytes.len() > MAX_MANIFEST_BYTES {
        return Err(ApplicationInstallManifestError::TooLarge);
    }
    std::str::from_utf8(bytes).map_err(|_| ApplicationInstallManifestError::InvalidUtf8)?;

    validate_json_structure(bytes).map_err(|_| ApplicationInstallManifestError::InvalidJson)?;

    let document: InstallManifestDocument =
        serde_json::from_slice(bytes).map_err(|_| ApplicationInstallManifestError::InvalidJson)?;

    if document.schema_version != 1 {
        return Err(ApplicationInstallManifestError::UnsupportedSchemaVersion);
    }
    document
        .application
        .validate()
        .map_err(ApplicationInstallManifestError::InvalidApplication)?;

    if document.executables.is_empty() {
        return Err(ApplicationInstallManifestError::MissingExecutables);
    }
    if document.executables.len() > MAX_EXECUTABLES {
        return Err(ApplicationInstallManifestError::TooManyExecutables);
    }

    let mut executables = Vec::with_capacity(document.executables.len());
    for entry in document.executables {
        if !valid_executable_id(&entry.id) {
            return Err(ApplicationInstallManifestError::InvalidExecutableId);
        }
        if executables
            .iter()
            .any(|existing: &ApplicationExecutable| existing.id == entry.id)
        {
            return Err(ApplicationInstallManifestError::DuplicateExecutableId);
        }
        if !valid_package_relative_path(&entry.path) {
            return Err(ApplicationInstallManifestError::InvalidExecutablePath);
        }
        executables.push(ApplicationExecutable {
            id: entry.id,
            path: entry.path,
        });
    }

    Ok(ParsedApplicationInstallManifest {
        application: document.application,
        executables,
    })
}

fn valid_executable_id(value: &str) -> bool {
    !value.is_empty()
        && value.len() <= MAX_EXECUTABLE_ID_BYTES
        && (value.as_bytes()[0].is_ascii_lowercase() || value.as_bytes()[0].is_ascii_digit())
        && value.bytes().all(|byte| {
            byte.is_ascii_lowercase() || byte.is_ascii_digit() || matches!(byte, b'.' | b'_' | b'-')
        })
}

fn valid_package_relative_path(value: &str) -> bool {
    if value.is_empty()
        || value.len() > MAX_EXECUTABLE_PATH_BYTES
        || value.starts_with('/')
        || value.contains('\\')
        || value.chars().any(char::is_control)
        || value.contains('\0')
    {
        return false;
    }
    let path = Path::new(value);
    let mut components = path.components();
    components
        .next()
        .is_some_and(|component| matches!(component, std::path::Component::Normal(_)))
        && path
            .components()
            .all(|component| matches!(component, std::path::Component::Normal(_)))
        && !value
            .split('/')
            .any(|part| part.is_empty() || part == "." || part == "..")
}

#[cfg(test)]
mod tests {
    use super::*;

    const VALID: &[u8] = br#"{
      "schema_version": 1,
      "application": {
        "id": "org.aureaos.example",
        "name": "Example",
        "version": "1.0.0",
        "api_version": { "major": 1, "minor": 2 },
        "capabilities": ["notifications"]
      },
      "executables": [{ "id": "main", "path": "usr/bin/aurea-example" }]
    }"#;

    #[test]
    fn parses_valid_manifest() {
        let parsed = parse_application_install_manifest(VALID).unwrap();
        assert_eq!(parsed.application.id.as_str(), "org.aureaos.example");
        assert_eq!(parsed.executables[0].path, "usr/bin/aurea-example");
    }

    #[test]
    fn rejects_unknown_top_level_fields() {
        let input = std::str::from_utf8(VALID).unwrap().replace(
            "\"schema_version\": 1,",
            "\"schema_version\": 1, \"unexpected\": true,",
        );
        assert_eq!(
            parse_application_install_manifest(input.as_bytes()),
            Err(ApplicationInstallManifestError::InvalidJson)
        );
    }

    #[test]
    fn rejects_duplicate_keys_in_nested_unknown_objects() {
        let input = br#"{"schema_version":1,"application":{"id":"org.aureaos.example","name":"Example","version":"1.0.0","api_version":{"major":1,"minor":2},"capabilities":["notifications"]},"executables":[{"id":"main","path":"usr/bin/example"}],"metadata":{"x":1,"x":2}}"#;
        assert_eq!(
            parse_application_install_manifest(input),
            Err(ApplicationInstallManifestError::InvalidJson)
        );
    }

    #[test]
    fn rejects_duplicate_keys_with_equivalent_escapes() {
        let input = br#"{"schema_version":1,"application":{"id":"org.aureaos.example","name":"Example","version":"1.0.0","api_version":{"major":1,"minor":2},"capabilities":["notifications"]},"executables":[{"id":"main","path":"usr/bin/example"}],"metadata":{"x":1,"\u0078":2}}"#;
        assert_eq!(
            parse_application_install_manifest(input),
            Err(ApplicationInstallManifestError::InvalidJson)
        );
    }

    #[test]
    fn rejects_nesting_deeper_than_sixteen_containers() {
        let nested = format!(
            r#"{{"schema_version":1,"application":{{"id":"org.aureaos.example","name":"Example","version":"1.0.0","api_version":{{"major":1,"minor":2}},"capabilities":["notifications"]}},"executables":[{{"id":"main","path":"usr/bin/example"}}],"metadata":{}}}"#,
            format!("{}0{}", "[".repeat(16), "]".repeat(16))
        );
        assert_eq!(
            parse_application_install_manifest(nested.as_bytes()),
            Err(ApplicationInstallManifestError::InvalidJson)
        );
    }

    #[test]
    fn accepts_manifest_with_at_most_sixteen_container_levels() {
        assert!(validate_json_structure(VALID).is_ok());
    }

    #[test]
    fn rejects_duplicate_application_fields() {
        let input = std::str::from_utf8(VALID).unwrap().replace(
            "\"name\": \"Example\",",
            "\"name\": \"Example\", \"name\": \"Impostor\",",
        );
        assert_eq!(
            parse_application_install_manifest(input.as_bytes()),
            Err(ApplicationInstallManifestError::InvalidJson)
        );
    }

    #[test]
    fn rejects_unsupported_schema_version() {
        let input = std::str::from_utf8(VALID)
            .unwrap()
            .replace("\"schema_version\": 1", "\"schema_version\": 2");
        assert_eq!(
            parse_application_install_manifest(input.as_bytes()),
            Err(ApplicationInstallManifestError::UnsupportedSchemaVersion)
        );
    }

    #[test]
    fn rejects_path_traversal_and_absolute_paths() {
        for path in [
            "/usr/bin/example",
            "../bin/example",
            "usr/../bin/example",
            "usr//bin/example",
        ] {
            assert!(!valid_package_relative_path(path), "accepted {path}");
        }
    }

    #[test]
    fn accepts_only_normalized_relative_paths() {
        assert!(valid_package_relative_path("usr/bin/aurea-example"));
        assert!(!valid_package_relative_path("usr\\bin\\aurea-example"));
        assert!(!valid_package_relative_path("usr/bin/./example"));
    }
}
