// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Conspectus
// Copyright (C) 2026 Alessandro Ceccarelli

use lopdf::{Dictionary, Object, ObjectId};

use crate::{PageEditor, PagesError};

/// Page attributes a page may inherit from its ancestors in the page tree.
const INHERITED: [&[u8]; 4] = [b"Resources", b"MediaBox", b"CropBox", b"Rotate"];

impl PageEditor {
    /// The page objects in reading order.
    pub(crate) fn page_ids(&self) -> Vec<ObjectId> {
        self.document.get_pages().into_values().collect()
    }

    /// Gives every page its own copy of the attributes it inherits, so the
    /// page tree can be rebuilt without changing how any page looks.
    pub(crate) fn make_pages_self_contained(&mut self) {
        for id in self.page_ids() {
            let mut found: Vec<(&[u8], Object)> = Vec::new();
            let mut current = self.dictionary(id).cloned();
            let mut guard = 0;
            while let Some(dictionary) = current {
                for key in INHERITED {
                    if !found.iter().any(|(name, _)| *name == key)
                        && let Ok(value) = dictionary.get(key)
                    {
                        found.push((key, value.clone()));
                    }
                }
                guard += 1;
                current = match dictionary.get(b"Parent").and_then(Object::as_reference) {
                    Ok(parent) if guard < 64 => self.dictionary(parent).cloned(),
                    _ => None,
                };
            }
            if let Ok(Object::Dictionary(page)) = self.document.get_object_mut(id) {
                for (key, value) in found {
                    if !page.has(key) {
                        page.set(key, value);
                    }
                }
            }
        }
    }

    pub(crate) fn dictionary(&self, id: ObjectId) -> Option<&Dictionary> {
        self.document.get_object(id).ok()?.as_dict().ok()
    }

    /// Replaces the page tree by one flat list of pages.
    pub(crate) fn set_page_order(&mut self, order: &[ObjectId]) -> Result<(), PagesError> {
        let root = self
            .document
            .catalog()
            .and_then(|catalog| catalog.get(b"Pages"))
            .and_then(Object::as_reference)
            .map_err(|_| PagesError::Write)?;
        for id in order {
            if let Ok(Object::Dictionary(page)) = self.document.get_object_mut(*id) {
                page.set("Parent", Object::Reference(root));
            }
        }
        let kids = order.iter().map(|id| Object::Reference(*id)).collect();
        if let Ok(Object::Dictionary(pages)) = self.document.get_object_mut(root) {
            pages.set("Kids", Object::Array(kids));
            pages.set("Count", Object::Integer(order.len() as i64));
            for key in INHERITED {
                pages.remove(key);
            }
        }
        Ok(())
    }
}
