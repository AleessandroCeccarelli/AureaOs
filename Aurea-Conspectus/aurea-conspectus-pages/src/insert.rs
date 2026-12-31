// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Conspectus
// Copyright (C) 2026 Alessandro Ceccarelli

use crate::arrange::check_unique;
use crate::{PageEditor, PagesError};

impl PageEditor {
    /// Adds pages of another document before position `at` (use
    /// `page_count()` to add at the end). The other document is not changed.
    pub fn insert_pages(
        &mut self,
        other: &PageEditor,
        pages: &[usize],
        at: usize,
    ) -> Result<(), PagesError> {
        let own = self.page_ids();
        if at > own.len() {
            return Err(PagesError::PageOutOfRange {
                page: at,
                count: own.len(),
            });
        }
        let other_count = other.page_count();
        check_unique(pages, other_count)?;
        if pages.is_empty() {
            return Err(PagesError::NoPagesLeft);
        }

        let mut incoming = PageEditor {
            document: other.document.clone(),
        };
        incoming.make_pages_self_contained();
        incoming
            .document
            .renumber_objects_with(self.document.max_id + 1);
        let incoming_ids = incoming.page_ids();
        self.document.max_id = incoming.document.max_id;
        self.document.objects.append(&mut incoming.document.objects);

        self.make_pages_self_contained();
        let mut order = own;
        let added: Vec<_> = pages.iter().map(|&page| incoming_ids[page]).collect();
        order.splice(at..at, added);
        self.set_page_order(&order)
    }

    /// Adds every page of another document at the end.
    pub fn append(&mut self, other: &PageEditor) -> Result<(), PagesError> {
        let pages: Vec<usize> = (0..other.page_count()).collect();
        self.insert_pages(other, &pages, self.page_count())
    }
}
