// SPDX-License-Identifier: GPL-3.0-or-later
// AureaOS — Color Management

//! Concrete ICC catalog coordinator.
//!
//! Profile bytes remain in the content-addressed store. This module owns
//! descriptors, per-display assignments and change notifications.

use std::{
    collections::{BTreeMap, BTreeSet},
    path::Path,
    sync::{
        Mutex,
        mpsc::{self, Receiver, Sender},
    },
};

use aurea_desktop_api::display::{
    DisplayIccProfileAssignment, DisplayId, IccProfileCatalogSnapshot, IccProfileClass,
    IccProfileDescriptor, IccProfileFormat, IccProfileId, IccProfileImport, IccProfileManager,
    IccProfileManagerError, IccProfileOrigin, IccProfileProvider, MAX_ICC_PROFILE_BYTES,
};

use crate::{IccProfileFingerprint, IccProfileStore, ProfileStoreError};

struct CatalogEntry {
    descriptor: IccProfileDescriptor,
    fingerprint: IccProfileFingerprint,
}

#[derive(Default)]
struct CatalogState {
    profiles: BTreeMap<String, CatalogEntry>,
    assignments: BTreeMap<DisplayId, IccProfileId>,
    automatic_assignments: BTreeSet<DisplayId>,
    connected_displays: BTreeSet<DisplayId>,
    subscribers: Vec<Sender<IccProfileCatalogSnapshot>>,
}

/// Coordinates validated ICC profiles, output assignments and catalog events.
pub struct IccProfileCatalog {
    store: IccProfileStore,
    state: Mutex<CatalogState>,
}

impl IccProfileCatalog {
    /// Opens the content-addressed profile store and an empty in-memory catalog.
    ///
    /// Existing profile files are intentionally not guessed into descriptors:
    /// catalog metadata must be restored from a trusted manifest in a later
    /// persistence layer rather than inferred from filenames.
    pub fn open(root: impl AsRef<Path>) -> Result<Self, ProfileStoreError> {
        Ok(Self {
            store: IccProfileStore::open(root)?,
            state: Mutex::new(CatalogState::default()),
        })
    }

    /// Installs a profile supplied by the trusted AureaOS system image.
    ///
    /// This entry point is for system provisioning only, never for user imports.
    /// System profiles are marked read-only and cannot be removed through the
    /// regular profile manager interface.
    pub fn install_system_profile(
        &self,
        profile: IccProfileImport,
    ) -> Result<IccProfileDescriptor, IccProfileManagerError> {
        self.install(profile, IccProfileOrigin::System)
    }

    /// Registers a display discovered by the active output backend.
    pub fn register_display(&self, display_id: DisplayId) -> Result<(), IccProfileManagerError> {
        let mut state = self.lock_state()?;
        state.connected_displays.insert(display_id);
        Ok(())
    }

    /// Registers a display and chooses its automatic ICC display profile.
    ///
    /// Selection order is: an explicitly recognized monitor-specific profile,
    /// the installed AureaOS display profile, then Adobe RGB if installed.
    /// Only validated display-class profiles are eligible. A user-selected
    /// assignment is never overwritten by automatic discovery.
    ///
    /// The caller must pass a monitor profile only after matching the physical
    /// monitor reliably (for example through a trusted EDID-to-profile mapping).
    pub fn register_display_with_default_profile(
        &self,
        display_id: DisplayId,
        recognized_monitor_profile: Option<&IccProfileId>,
        aurea_default_profile: Option<&IccProfileId>,
        adobe_rgb_profile: Option<&IccProfileId>,
    ) -> Result<Option<IccProfileId>, IccProfileManagerError> {
        let mut state = self.lock_state()?;
        state.connected_displays.insert(display_id);

        if state.assignments.contains_key(&display_id)
            && !state.automatic_assignments.contains(&display_id)
        {
            return Ok(state.assignments.get(&display_id).cloned());
        }

        let candidates = [
            recognized_monitor_profile,
            aurea_default_profile,
            adobe_rgb_profile,
        ];
        let selected = candidates.into_iter().flatten().find_map(|profile_id| {
            state.profiles.get(profile_id.as_str()).and_then(|entry| {
                (entry.descriptor.profile_class == IccProfileClass::Display)
                    .then(|| entry.descriptor.id.clone())
            })
        });

        match &selected {
            Some(profile_id) => {
                state.assignments.insert(display_id, profile_id.clone());
                state.automatic_assignments.insert(display_id);
            }
            None => {
                state.assignments.remove(&display_id);
                state.automatic_assignments.remove(&display_id);
            }
        }
        Self::publish(&mut state);
        Ok(selected)
    }

    /// Unregisters a disconnected display but preserves its profile assignment.
    pub fn unregister_display(&self, display_id: DisplayId) -> Result<(), IccProfileManagerError> {
        let mut state = self.lock_state()?;
        state.connected_displays.remove(&display_id);
        Ok(())
    }

    fn lock_state(
        &self,
    ) -> Result<std::sync::MutexGuard<'_, CatalogState>, IccProfileManagerError> {
        self.state
            .lock()
            .map_err(|_| IccProfileManagerError::StorageFailure)
    }

    fn publish(state: &mut CatalogState) {
        let snapshot = snapshot_from(state);
        state
            .subscribers
            .retain(|subscriber| subscriber.send(snapshot.clone()).is_ok());
    }

    fn install(
        &self,
        profile: IccProfileImport,
        origin: IccProfileOrigin,
    ) -> Result<IccProfileDescriptor, IccProfileManagerError> {
        if profile.bytes.is_empty() {
            return Err(IccProfileManagerError::EmptyProfile);
        }
        if profile.bytes.len() > MAX_ICC_PROFILE_BYTES {
            return Err(IccProfileManagerError::ProfileTooLarge {
                maximum_bytes: MAX_ICC_PROFILE_BYTES,
            });
        }

        let stored = self.store.store(&profile.bytes).map_err(map_store_error)?;
        let id = IccProfileId::new(format!("sha256:{}", stored.fingerprint.to_hex()))
            .ok_or(IccProfileManagerError::InvalidProfile)?;
        let key = id.as_str().to_owned();
        let descriptor = descriptor_for(id, &stored.summary, profile.format, origin);

        let mut state = self.lock_state()?;
        if let Some(existing) = state.profiles.get(&key) {
            return Ok(existing.descriptor.clone());
        }
        state.profiles.insert(
            key,
            CatalogEntry {
                descriptor: descriptor.clone(),
                fingerprint: stored.fingerprint,
            },
        );
        Self::publish(&mut state);
        Ok(descriptor)
    }
}

impl IccProfileProvider for IccProfileCatalog {
    fn snapshot(&self) -> IccProfileCatalogSnapshot {
        self.state
            .lock()
            .map(|state| snapshot_from(&state))
            .unwrap_or_default()
    }

    fn subscribe(&self) -> Receiver<IccProfileCatalogSnapshot> {
        let (sender, receiver) = mpsc::channel();
        if let Ok(mut state) = self.state.lock() {
            let _ = sender.send(snapshot_from(&state));
            state.subscribers.push(sender);
        }
        receiver
    }
}

impl IccProfileManager for IccProfileCatalog {
    fn import_profile(
        &self,
        profile: IccProfileImport,
    ) -> Result<IccProfileDescriptor, IccProfileManagerError> {
        self.install(profile, IccProfileOrigin::Imported)
    }

    fn install_downloaded_profile(
        &self,
        profile: IccProfileImport,
    ) -> Result<IccProfileDescriptor, IccProfileManagerError> {
        self.install(profile, IccProfileOrigin::Downloaded)
    }

    fn remove_profile(&self, profile_id: &IccProfileId) -> Result<(), IccProfileManagerError> {
        let mut state = self.lock_state()?;
        let Some(entry) = state.profiles.get(profile_id.as_str()) else {
            return Err(IccProfileManagerError::ProfileNotFound);
        };
        if entry.descriptor.read_only || entry.descriptor.origin == IccProfileOrigin::System {
            return Err(IccProfileManagerError::SystemProfileProtected);
        }
        if state
            .assignments
            .values()
            .any(|assigned| assigned == profile_id)
        {
            return Err(IccProfileManagerError::AssignmentRejected);
        }
        let fingerprint = entry.fingerprint.clone();
        self.store.remove(&fingerprint).map_err(map_store_error)?;
        state.profiles.remove(profile_id.as_str());
        Self::publish(&mut state);
        Ok(())
    }

    fn create_editable_copy(
        &self,
        _source_profile_id: &IccProfileId,
        _new_name: String,
    ) -> Result<IccProfileDescriptor, IccProfileManagerError> {
        // ICC editing must generate new profile bytes. Copying the original
        // bytes would retain the same content identity and falsely imply edits.
        Err(IccProfileManagerError::UnsupportedOperation)
    }

    fn export_profile(&self, profile_id: &IccProfileId) -> Result<Vec<u8>, IccProfileManagerError> {
        let fingerprint = {
            let state = self.lock_state()?;
            state
                .profiles
                .get(profile_id.as_str())
                .map(|entry| entry.fingerprint.clone())
                .ok_or(IccProfileManagerError::ProfileNotFound)?
        };
        self.store.read_bytes(&fingerprint).map_err(map_store_error)
    }

    fn assign_profile(
        &self,
        assignment: DisplayIccProfileAssignment,
    ) -> Result<(), IccProfileManagerError> {
        let mut state = self.lock_state()?;
        if !state.connected_displays.contains(&assignment.display_id) {
            return Err(IccProfileManagerError::DisplayNotFound);
        }
        if let Some(profile_id) = &assignment.profile_id {
            let entry = state
                .profiles
                .get(profile_id.as_str())
                .ok_or(IccProfileManagerError::ProfileNotFound)?;
            if entry.descriptor.profile_class != IccProfileClass::Display {
                return Err(IccProfileManagerError::UnsupportedProfileClass);
            }
            state
                .assignments
                .insert(assignment.display_id, profile_id.clone());
            state.automatic_assignments.remove(&assignment.display_id);
        } else {
            state.assignments.remove(&assignment.display_id);
            state.automatic_assignments.remove(&assignment.display_id);
        }
        Self::publish(&mut state);
        Ok(())
    }

    fn clear_assignment(&self, display_id: DisplayId) -> Result<(), IccProfileManagerError> {
        let mut state = self.lock_state()?;
        state.assignments.remove(&display_id);
        state.automatic_assignments.remove(&display_id);
        Self::publish(&mut state);
        Ok(())
    }
}

fn snapshot_from(state: &CatalogState) -> IccProfileCatalogSnapshot {
    let mut profiles = state
        .profiles
        .values()
        .map(|entry| entry.descriptor.clone())
        .collect::<Vec<_>>();
    profiles.sort_by(|left, right| left.id.as_str().cmp(right.id.as_str()));
    let assignments = state
        .assignments
        .iter()
        .map(|(display_id, profile_id)| DisplayIccProfileAssignment {
            display_id: *display_id,
            profile_id: Some(profile_id.clone()),
        })
        .collect();
    IccProfileCatalogSnapshot {
        profiles,
        assignments,
    }
}

fn descriptor_for(
    id: IccProfileId,
    summary: &crate::IccProfileSummary,
    format: IccProfileFormat,
    origin: IccProfileOrigin,
) -> IccProfileDescriptor {
    let profile_class = match &summary.device_class {
        b"scnr" => IccProfileClass::Input,
        b"mntr" => IccProfileClass::Display,
        b"prtr" => IccProfileClass::Output,
        b"link" => IccProfileClass::DeviceLink,
        b"spac" => IccProfileClass::ColorSpace,
        b"abst" => IccProfileClass::Abstract,
        b"nmcl" => IccProfileClass::NamedColor,
        _ => IccProfileClass::Unknown,
    };
    let short_id = id.as_str()[7..19.min(id.as_str().len())].to_owned();
    IccProfileDescriptor {
        id,
        name: format!("ICC profile {short_id}"),
        description: None,
        manufacturer: signature_text(&summary.manufacturer),
        model: signature_text(&summary.model),
        copyright: None,
        profile_class,
        origin,
        format,
        parent_profile_id: None,
        read_only: origin == IccProfileOrigin::System,
    }
}

fn signature_text(value: &[u8; 4]) -> Option<String> {
    if value
        .iter()
        .all(|byte| *byte == 0 || byte.is_ascii_graphic() || *byte == b' ')
    {
        let text = String::from_utf8_lossy(value).trim().to_owned();
        if text.is_empty() { None } else { Some(text) }
    } else {
        None
    }
}

fn map_store_error(error: ProfileStoreError) -> IccProfileManagerError {
    match error {
        ProfileStoreError::InvalidProfile => IccProfileManagerError::InvalidProfile,
        ProfileStoreError::ProfileTooLarge => IccProfileManagerError::ProfileTooLarge {
            maximum_bytes: MAX_ICC_PROFILE_BYTES,
        },
        ProfileStoreError::ProfileNotFound => IccProfileManagerError::ProfileNotFound,
        ProfileStoreError::UnsafeStorageEntry | ProfileStoreError::Io(_) => {
            IccProfileManagerError::StorageFailure
        }
    }
}

#[cfg(test)]
#[path = "profile_catalog/tests.rs"]
mod tests;


#[cfg(test)]
mod tests {
    use super::IccProfileCatalog;
    use aurea_desktop_api::display::{
        DisplayIccProfileAssignment, DisplayId, IccProfileFormat, IccProfileId,
        IccProfileImport, IccProfileManager, IccProfileManagerError, IccProfileOrigin,
        IccProfileProvider,
    };
    use std::{
        fs,
        path::PathBuf,
        sync::atomic::{AtomicU64, Ordering},
        time::Duration,
    };

    static NEXT_DIRECTORY: AtomicU64 = AtomicU64::new(0);

    struct TestDirectory(PathBuf);

    impl TestDirectory {
        fn new() -> Self {
            let sequence = NEXT_DIRECTORY.fetch_add(1, Ordering::Relaxed);
            let path = std::env::temp_dir().join(format!(
                "aurea-profile-catalog-test-{}-{sequence}",
                std::process::id()
            ));
            let _ = fs::remove_dir_all(&path);
            fs::create_dir_all(&path).unwrap();
            Self(path)
        }

        fn path(&self) -> &std::path::Path {
            &self.0
        }
    }

    impl Drop for TestDirectory {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    fn profile(device_class: &[u8; 4], marker: u8) -> IccProfileImport {
        let mut bytes = vec![0_u8; 132];
        bytes[0..4].copy_from_slice(&132_u32.to_be_bytes());
        bytes[8..12].copy_from_slice(&[4, 0x30, 0, 0]);
        bytes[12..16].copy_from_slice(device_class);
        bytes[16..20].copy_from_slice(b"RGB ");
        bytes[20..24].copy_from_slice(b"XYZ ");
        bytes[36..40].copy_from_slice(b"acsp");
        bytes[48] = marker;
        IccProfileImport {
            format: IccProfileFormat::Icc,
            bytes,
        }
    }

    fn catalog(directory: &TestDirectory) -> IccProfileCatalog {
        IccProfileCatalog::open(directory.path()).unwrap()
    }

    fn display(value: u128) -> DisplayId {
        DisplayId(value)
    }

    #[test]
    fn imports_valid_profile_and_exposes_its_metadata() {
        let directory = TestDirectory::new();
        let catalog = catalog(&directory);
        let descriptor = catalog.import_profile(profile(b"mntr", 1)).unwrap();

        assert_eq!(descriptor.profile_class, aurea_desktop_api::display::IccProfileClass::Display);
        assert_eq!(descriptor.origin, IccProfileOrigin::Imported);
        assert!(!descriptor.read_only);
        assert!(descriptor.id.as_str().starts_with("sha256:"));
        assert_eq!(catalog.snapshot().profiles, vec![descriptor]);
    }

    #[test]
    fn repeated_import_is_idempotent_and_does_not_duplicate_catalog_entries() {
        let directory = TestDirectory::new();
        let catalog = catalog(&directory);
        let first = catalog.import_profile(profile(b"mntr", 2)).unwrap();
        let second = catalog.import_profile(profile(b"mntr", 2)).unwrap();

        assert_eq!(first.id, second.id);
        assert_eq!(catalog.snapshot().profiles.len(), 1);
    }

    #[test]
    fn rejects_empty_invalid_and_oversized_imports() {
        let directory = TestDirectory::new();
        let catalog = catalog(&directory);

        assert_eq!(
            catalog.import_profile(IccProfileImport {
                format: IccProfileFormat::Icc,
                bytes: Vec::new(),
            }),
            Err(IccProfileManagerError::EmptyProfile)
        );
        assert_eq!(
            catalog.import_profile(IccProfileImport {
                format: IccProfileFormat::Icc,
                bytes: b"bad".to_vec(),
            }),
            Err(IccProfileManagerError::InvalidProfile)
        );
        assert_eq!(
            catalog.import_profile(IccProfileImport {
                format: IccProfileFormat::Icc,
                bytes: vec![0; aurea_desktop_api::display::MAX_ICC_PROFILE_BYTES + 1],
            }),
            Err(IccProfileManagerError::ProfileTooLarge {
                maximum_bytes: aurea_desktop_api::display::MAX_ICC_PROFILE_BYTES,
            })
        );
    }

    #[test]
    fn system_profiles_are_read_only_and_cannot_be_removed() {
        let directory = TestDirectory::new();
        let catalog = catalog(&directory);
        let descriptor = catalog.install_system_profile(profile(b"mntr", 3)).unwrap();

        assert!(descriptor.read_only);
        assert_eq!(descriptor.origin, IccProfileOrigin::System);
        assert_eq!(
            catalog.remove_profile(&descriptor.id),
            Err(IccProfileManagerError::SystemProfileProtected)
        );
        assert_eq!(catalog.snapshot().profiles.len(), 1);
    }

    #[test]
    fn export_returns_the_original_profile_bytes() {
        let directory = TestDirectory::new();
        let catalog = catalog(&directory);
        let imported = profile(b"mntr", 4);
        let expected = imported.bytes.clone();
        let descriptor = catalog.import_profile(imported).unwrap();

        assert_eq!(catalog.export_profile(&descriptor.id).unwrap(), expected);
        assert_eq!(
            catalog.export_profile(&IccProfileId::new("missing").unwrap()),
            Err(IccProfileManagerError::ProfileNotFound)
        );
    }

    #[test]
    fn assignment_requires_connected_display_and_display_class_profile() {
        let directory = TestDirectory::new();
        let catalog = catalog(&directory);
        let descriptor = catalog.import_profile(profile(b"mntr", 5)).unwrap();

        assert_eq!(
            catalog.assign_profile(DisplayIccProfileAssignment {
                display_id: display(1),
                profile_id: Some(descriptor.id.clone()),
            }),
            Err(IccProfileManagerError::DisplayNotFound)
        );

        catalog.register_display(display(1)).unwrap();
        catalog.assign_profile(DisplayIccProfileAssignment {
            display_id: display(1),
            profile_id: Some(descriptor.id.clone()),
        }).unwrap();
        assert_eq!(catalog.snapshot().assignments[0].profile_id, Some(descriptor.id));
    }

    #[test]
    fn rejects_color_space_profiles_as_monitor_assignments() {
        let directory = TestDirectory::new();
        let catalog = catalog(&directory);
        let descriptor = catalog.import_profile(profile(b"spac", 6)).unwrap();
        catalog.register_display(display(2)).unwrap();

        assert_eq!(
            catalog.assign_profile(DisplayIccProfileAssignment {
                display_id: display(2),
                profile_id: Some(descriptor.id),
            }),
            Err(IccProfileManagerError::UnsupportedProfileClass)
        );
    }

    #[test]
    fn user_assignment_is_not_overwritten_by_automatic_discovery() {
        let directory = TestDirectory::new();
        let catalog = catalog(&directory);
        let user = catalog.import_profile(profile(b"mntr", 7)).unwrap();
        let recognized = catalog.import_profile(profile(b"mntr", 8)).unwrap();
        catalog.register_display(display(3)).unwrap();
        catalog.assign_profile(DisplayIccProfileAssignment {
            display_id: display(3),
            profile_id: Some(user.id.clone()),
        }).unwrap();

        let selected = catalog.register_display_with_default_profile(
            display(3),
            Some(&recognized.id),
            None,
            None,
        ).unwrap();

        assert_eq!(selected, Some(user.id.clone()));
        assert_eq!(catalog.snapshot().assignments[0].profile_id, Some(user.id));
    }

    #[test]
    fn automatic_selection_prefers_recognized_monitor_then_aurea_default() {
        let directory = TestDirectory::new();
        let catalog = catalog(&directory);
        let recognized = catalog.import_profile(profile(b"mntr", 9)).unwrap();
        let aurea = catalog.install_system_profile(profile(b"mntr", 10)).unwrap();

        assert_eq!(
            catalog.register_display_with_default_profile(
                display(4),
                Some(&recognized.id),
                Some(&aurea.id),
                None,
            ).unwrap(),
            Some(recognized.id)
        );
        assert_eq!(
            catalog.register_display_with_default_profile(
                display(5),
                None,
                Some(&aurea.id),
                None,
            ).unwrap(),
            Some(aurea.id)
        );
    }

    #[test]
    fn does_not_use_adobe_rgb_as_an_automatic_monitor_fallback() {
        let directory = TestDirectory::new();
        let catalog = catalog(&directory);
        // Model an Adobe RGB file incorrectly labelled as a display-class
        // profile: a generic working space must never become monitor calibration.
        let adobe = catalog.import_profile(profile(b"mntr", 11)).unwrap();

        assert_eq!(
            catalog.register_display_with_default_profile(
                display(6),
                None,
                None,
                Some(&adobe.id),
            ).unwrap(),
            None
        );
        assert!(catalog.snapshot().assignments.is_empty());
    }

    #[test]
    fn subscriptions_receive_initial_snapshot_and_subsequent_changes() {
        let directory = TestDirectory::new();
        let catalog = catalog(&directory);
        let receiver = catalog.subscribe();
        assert!(receiver.recv_timeout(Duration::from_secs(1)).unwrap().profiles.is_empty());

        catalog.import_profile(profile(b"mntr", 12)).unwrap();
        let changed = receiver.recv_timeout(Duration::from_secs(1)).unwrap();
        assert_eq!(changed.profiles.len(), 1);
    }

    #[test]
    fn removing_an_assigned_profile_is_rejected_until_assignment_is_cleared() {
        let directory = TestDirectory::new();
        let catalog = catalog(&directory);
        let descriptor = catalog.import_profile(profile(b"mntr", 13)).unwrap();
        catalog.register_display(display(7)).unwrap();
        catalog.assign_profile(DisplayIccProfileAssignment {
            display_id: display(7),
            profile_id: Some(descriptor.id.clone()),
        }).unwrap();

        assert_eq!(
            catalog.remove_profile(&descriptor.id),
            Err(IccProfileManagerError::AssignmentRejected)
        );
        catalog.clear_assignment(display(7)).unwrap();
        catalog.remove_profile(&descriptor.id).unwrap();
        assert!(catalog.snapshot().profiles.is_empty());
    }
}
