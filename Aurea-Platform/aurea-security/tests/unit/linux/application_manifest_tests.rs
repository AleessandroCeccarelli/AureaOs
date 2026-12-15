// SPDX-License-Identifier: GPL-3.0-or-later
// Migrated test module from Aurea-Platform/aurea-security/src/linux/application_manifest.rs.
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
