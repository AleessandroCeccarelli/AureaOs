// SPDX-License-Identifier: GPL-3.0-or-later
// Migrated test module from Aurea-Platform/aurea-security/src/linux/application_registry.rs.
use super::*;

    #[test]
    fn rejects_invalid_manifest_digest_shape() {
        assert!(!valid_sha256("not-a-digest"));
        assert!(valid_sha256(&"a".repeat(64)));
    }

    #[test]
    fn registry_key_is_scoped_to_aurea_application_id() {
        let id = ApplicationId::new("org.aureaos.example").unwrap();
        let key = registry_key(&id).unwrap();
        assert_eq!(key.as_bytes(), b"application-v1/org.aureaos.example");
    }

    #[test]
    fn validates_manifest_digest_identity_and_executable_bindings() {
        let manifest = br#"{
          "schema_version": 1,
          "application": {
            "id": "org.aureaos.example",
            "name": "Example",
            "version": "1.0.0",
            "api_version": { "major": 1, "minor": 2 },
            "capabilities": []
          },
          "executables": [{ "id": "main", "path": "usr/bin/example" }]
        }"#
        .to_vec();
        let digest = Sha256::digest(&manifest)
            .iter()
            .map(|byte| format!("{byte:02x}"))
            .collect::<String>();
        let mut record = ApplicationRegistryRecord {
            schema_version: 1,
            application_id: ApplicationId::new("org.aureaos.example").unwrap(),
            manifest_sha256: digest,
            manifest_bytes: manifest,
            backend: RegistryPackageBackend::Rpm,
            package_instance: "aurea-example-1.0-1.x86_64".into(),
            transaction_id: "txn-1".into(),
            installed_unix_seconds: 1,
            executables: vec![RegistryExecutable {
                id: "main".into(),
                package_relative_path: "usr/bin/example".into(),
            }],
        };
        assert!(validate_record(&record).is_ok());

        record.manifest_sha256 = "a".repeat(64);
        assert!(matches!(
            validate_record(&record),
            Err(ApplicationRegistryError::InvalidRecord)
        ));
        record.manifest_sha256 = Sha256::digest(&record.manifest_bytes)
            .iter()
            .map(|byte| format!("{byte:02x}"))
            .collect();
        record.executables[0].package_relative_path = "usr/bin/impostor".into();
        assert!(matches!(
            validate_record(&record),
            Err(ApplicationRegistryError::InvalidRecord)
        ));
    }

    #[test]
    fn rejects_untrusted_or_incomplete_registry_records() {
        let record = ApplicationRegistryRecord {
            schema_version: 1,
            application_id: ApplicationId::new("org.aureaos.example").unwrap(),
            manifest_sha256: "x".repeat(64),
            manifest_bytes: Vec::new(),
            backend: RegistryPackageBackend::Rpm,
            package_instance: "aurea-example-1.0-1.x86_64".into(),
            transaction_id: "txn-1".into(),
            installed_unix_seconds: 1,
            executables: vec![RegistryExecutable {
                id: "main".into(),
                package_relative_path: "usr/bin/example".into(),
            }],
        };
        assert!(matches!(
            validate_record(&record),
            Err(ApplicationRegistryError::InvalidRecord)
        ));
    }
