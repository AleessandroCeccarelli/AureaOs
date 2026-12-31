// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Conspectus
// Copyright (C) 2026 Alessandro Ceccarelli

use crate::{PageEditor, PagesError};

impl PageEditor {
    /// Keeps exactly the named pages, in the order given. This one call
    /// reorders, deletes and extracts: leave a page out to delete it, name a
    /// subset to extract it.
    pub fn arrange(&mut self, order: &[usize]) -> Result<(), PagesError> {
        let ids = self.page_ids();
        let chosen = pick(&ids, order)?;
        self.make_pages_self_contained();
        self.set_page_order(&chosen)
    }

    /// Removes the named pages.
    pub fn delete(&mut self, pages: &[usize]) -> Result<(), PagesError> {
        let count = self.page_count();
        check_unique(pages, count)?;
        let keep: Vec<usize> = (0..count).filter(|page| !pages.contains(page)).collect();
        self.arrange(&keep)
    }

    /// Moves one page to a new position.
    pub fn move_page(&mut self, from: usize, to: usize) -> Result<(), PagesError> {
        let count = self.page_count();
        check_unique(&[from, to], count).or_else(|error| match error {
            PagesError::DuplicatePage(_) => Ok(()),
            other => Err(other),
        })?;
        let mut order: Vec<usize> = (0..count).collect();
        let page = order.remove(from);
        order.insert(to, page);
        self.arrange(&order)
    }
}

pub(crate) fn check_unique(pages: &[usize], count: usize) -> Result<(), PagesError> {
    for (index, &page) in pages.iter().enumerate() {
        if page >= count {
            return Err(PagesError::PageOutOfRange { page, count });
        }
        if pages[..index].contains(&page) {
            return Err(PagesError::DuplicatePage(page));
        }
    }
    Ok(())
}

fn pick<T: Copy>(items: &[T], order: &[usize]) -> Result<Vec<T>, PagesError> {
    check_unique(order, items.len())?;
    if order.is_empty() {
        return Err(PagesError::NoPagesLeft);
    }
    Ok(order.iter().map(|&page| items[page]).collect())
}
