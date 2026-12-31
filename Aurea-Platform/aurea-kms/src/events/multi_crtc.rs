// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Aggregates exact-token page-flip completions for one multi-CRTC atomic commit.

use std::collections::{HashMap, HashSet};

use crate::{
    KmsGenerationAuthority, KmsGenerationError, KmsKernelEvent, KmsPendingSubmission,
    KmsSubmissionToken, KmsTokenPageFlipCompletion,
};

/// Errors raised while admitting or completing a multi-CRTC submission.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum KmsMultiCrtcRouteError {
    EmptySubmission,
    DuplicateToken,
    DuplicateCrtc { crtc_id: u32 },
    CrtcAlreadyPending { crtc_id: u32 },
    UnknownToken,
    UnexpectedCrtc { crtc_id: u32 },
    DuplicateCrtcEvent { crtc_id: u32 },
    CannotCancelSubmittedTransaction,
    TransactionNotSubmitted,
    TransactionAlreadySubmitted,
    ZeroToken,
    MixedTokens,
    MixedDeviceGenerations,
    Generation(KmsGenerationError),
}

/// Progress returned after accepting one exact CRTC completion.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct KmsMultiCrtcPageFlipProgress {
    pub completion: KmsTokenPageFlipCompletion,
    pub expected_crtcs: usize,
    pub completed_crtcs: usize,
    pub transaction_complete: bool,
}

#[derive(Debug)]
struct PendingTransaction {
    submissions: HashMap<u32, KmsPendingSubmission>,
    completed_crtcs: HashSet<u32>,
    submitted: bool,
}

/// Correlates all per-CRTC events from one multi-CRTC atomic ioctl.
///
/// One token identifies the whole transaction. CRTC membership is retained
/// separately, so a shared kernel user_data value is never mistaken for
/// several independent single-output submissions.
#[derive(Debug, Default)]
pub struct KmsMultiCrtcPageFlipRouter {
    pending: HashMap<KmsSubmissionToken, PendingTransaction>,
    by_crtc: HashMap<u32, KmsSubmissionToken>,
}

impl KmsMultiCrtcPageFlipRouter {
    pub fn new() -> Self {
        Self::default()
    }

    /// Reserves one transaction before ioctl submission.
    ///
    /// All submissions must carry the same token and device generation.
    /// Every output generation is checked before any router state is changed.
    pub fn register_transaction(
        &mut self,
        submissions: &[KmsPendingSubmission],
        generations: &KmsGenerationAuthority,
    ) -> Result<(), KmsMultiCrtcRouteError> {
        let first = submissions
            .first()
            .ok_or(KmsMultiCrtcRouteError::EmptySubmission)?;
        let token = first.token;
        let device_generation = first.device_generation;

        if self.pending.contains_key(&token) {
            return Err(KmsMultiCrtcRouteError::DuplicateToken);
        }

        let mut by_crtc = HashMap::with_capacity(submissions.len());
        for submission in submissions.iter().copied() {
            if submission.token != token {
                return Err(KmsMultiCrtcRouteError::MixedTokens);
            }
            if submission.device_generation != device_generation {
                return Err(KmsMultiCrtcRouteError::MixedDeviceGenerations);
            }
            if by_crtc.insert(submission.crtc_id, submission).is_some() {
                return Err(KmsMultiCrtcRouteError::DuplicateCrtc {
                    crtc_id: submission.crtc_id,
                });
            }
            if self.by_crtc.contains_key(&submission.crtc_id) {
                return Err(KmsMultiCrtcRouteError::CrtcAlreadyPending {
                    crtc_id: submission.crtc_id,
                });
            }
            generations
                .validate_submission(&submission)
                .map_err(KmsMultiCrtcRouteError::Generation)?;
        }

        for crtc_id in by_crtc.keys().copied() {
            self.by_crtc.insert(crtc_id, token);
        }
        self.pending.insert(
            token,
            PendingTransaction {
                submissions: by_crtc,
                completed_crtcs: HashSet::new(),
                submitted: false,
            },
        );
        Ok(())
    }

    /// Marks a previously reserved transaction as accepted by the kernel.
    pub fn mark_submitted(
        &mut self,
        token: KmsSubmissionToken,
    ) -> Result<(), KmsMultiCrtcRouteError> {
        let transaction = self
            .pending
            .get_mut(&token)
            .ok_or(KmsMultiCrtcRouteError::UnknownToken)?;
        if transaction.submitted {
            return Err(KmsMultiCrtcRouteError::TransactionAlreadySubmitted);
        }
        transaction.submitted = true;
        Ok(())
    }

    /// Returns whether this router currently owns the exact submission token.
    pub fn contains_token(&self, token: KmsSubmissionToken) -> bool {
        self.pending.contains_key(&token)
    }

    pub fn is_reserved_unsubmitted(&self, token: KmsSubmissionToken) -> bool {
        self.pending
            .get(&token)
            .is_some_and(|transaction| !transaction.submitted)
    }

    /// Returns the immutable submission bound to one token and physical CRTC.
    ///
    /// The logical output identity comes from the original reservation, never
    /// from a lookup across the current output map (which may contain clone
    /// members sharing this physical target).
    pub fn pending_submission(
        &self,
        token: KmsSubmissionToken,
        crtc_id: u32,
    ) -> Option<KmsPendingSubmission> {
        self.pending
            .get(&token)
            .and_then(|transaction| transaction.submissions.get(&crtc_id))
            .copied()
    }

    /// Cancels a transaction that has been reserved but not submitted.
    ///
    /// The caller must guarantee that no ioctl using this token was accepted.
    /// Kernel-accepted transactions may only be cancelled after event-stream
    /// teardown through `cancel_after_event_stream_teardown`.
    pub fn cancel_unsubmitted_transaction(
        &mut self,
        token: KmsSubmissionToken,
    ) -> Result<Vec<KmsPendingSubmission>, KmsMultiCrtcRouteError> {
        let transaction = self
            .pending
            .remove(&token)
            .ok_or(KmsMultiCrtcRouteError::UnknownToken)?;
        if transaction.submitted || !transaction.completed_crtcs.is_empty() {
            self.pending.insert(token, transaction);
            return Err(KmsMultiCrtcRouteError::CannotCancelSubmittedTransaction);
        }
        for crtc_id in transaction.submissions.keys().copied() {
            self.by_crtc.remove(&crtc_id);
        }
        let mut submissions = transaction.submissions.into_values().collect::<Vec<_>>();
        submissions.sort_by_key(|submission| submission.crtc_id);
        Ok(submissions)
    }

    /// Accepts one event only when its token, CRTC and generation are exact.
    ///
    /// The transaction is removed only after every expected CRTC has
    /// completed. A missing event therefore retains the whole transaction.
    pub fn route_validated(
        &mut self,
        event: KmsKernelEvent,
        generations: &KmsGenerationAuthority,
    ) -> Result<Option<KmsMultiCrtcPageFlipProgress>, KmsMultiCrtcRouteError> {
        let KmsKernelEvent::PageFlip {
            user_data, crtc_id, ..
        } = &event
        else {
            return Ok(None);
        };

        let event_crtc_id = *crtc_id;
        let token = KmsSubmissionToken::from_kernel_user_data(*user_data)
            .ok_or(KmsMultiCrtcRouteError::ZeroToken)?;
        let transaction = self
            .pending
            .get(&token)
            .ok_or(KmsMultiCrtcRouteError::UnknownToken)?;
        if !transaction.submitted {
            return Err(KmsMultiCrtcRouteError::TransactionNotSubmitted);
        }

        let submission = transaction.submissions.get(&event_crtc_id).copied().ok_or(
            KmsMultiCrtcRouteError::UnexpectedCrtc {
                crtc_id: event_crtc_id,
            },
        )?;

        if transaction.completed_crtcs.contains(&event_crtc_id) {
            return Err(KmsMultiCrtcRouteError::DuplicateCrtcEvent {
                crtc_id: event_crtc_id,
            });
        }

        generations
            .validate_submission(&submission)
            .map_err(KmsMultiCrtcRouteError::Generation)?;

        let completion = match event {
            KmsKernelEvent::PageFlip {
                frame_sequence,
                timestamp,
                ..
            } => KmsTokenPageFlipCompletion {
                submission,
                kernel_frame_sequence: frame_sequence,
                timestamp,
            },
            KmsKernelEvent::Vblank { .. } | KmsKernelEvent::Unknown { .. } => unreachable!(),
        };

        let transaction = self
            .pending
            .get_mut(&token)
            .ok_or(KmsMultiCrtcRouteError::UnknownToken)?;
        transaction.completed_crtcs.insert(event_crtc_id);
        let expected_crtcs = transaction.submissions.len();
        let completed_crtcs = transaction.completed_crtcs.len();
        let transaction_complete = completed_crtcs == expected_crtcs;

        if transaction_complete {
            let finished = self
                .pending
                .remove(&token)
                .ok_or(KmsMultiCrtcRouteError::UnknownToken)?;
            for completed_crtc in finished.submissions.keys().copied() {
                self.by_crtc.remove(&completed_crtc);
            }
        }

        Ok(Some(KmsMultiCrtcPageFlipProgress {
            completion,
            expected_crtcs,
            completed_crtcs,
            transaction_complete,
        }))
    }

    /// Returns a stable snapshot of all submissions still owned by
    /// incomplete multi-CRTC transactions.
    pub fn pending_submissions(&self) -> Vec<KmsPendingSubmission> {
        let mut submissions = self
            .pending
            .values()
            .flat_map(|transaction| transaction.submissions.values().copied())
            .collect::<Vec<_>>();
        submissions.sort_by_key(|submission| (submission.crtc_id, submission.token.raw()));
        submissions
    }

    /// Cancels every retained transaction after the device event stream
    /// has been quiesced and permanently detached.
    ///
    /// The returned submissions remain lifecycle-owned by the presentation
    /// coordinator. Callers must still confirm scanout disable before
    /// disconnecting targets or releasing framebuffer resources.
    pub fn cancel_all_after_event_stream_teardown(&mut self) -> Vec<KmsPendingSubmission> {
        let transactions = std::mem::take(&mut self.pending);
        self.by_crtc.clear();
        let mut submissions = transactions
            .into_values()
            .flat_map(|transaction| transaction.submissions.into_values())
            .collect::<Vec<_>>();
        submissions.sort_by_key(|submission| (submission.crtc_id, submission.token.raw()));
        submissions
    }

    /// Cancels a transaction only after its device event stream is quiesced
    /// and permanently detached. This is not a substitute for flip events.
    pub fn cancel_after_event_stream_teardown(
        &mut self,
        token: KmsSubmissionToken,
    ) -> Result<Vec<KmsPendingSubmission>, KmsMultiCrtcRouteError> {
        let transaction = self
            .pending
            .remove(&token)
            .ok_or(KmsMultiCrtcRouteError::UnknownToken)?;
        for crtc_id in transaction.submissions.keys().copied() {
            self.by_crtc.remove(&crtc_id);
        }
        let mut submissions = transaction.submissions.into_values().collect::<Vec<_>>();
        submissions.sort_by_key(|submission| submission.crtc_id);
        Ok(submissions)
    }

    pub fn pending_transaction_count(&self) -> usize {
        self.pending.len()
    }

    /// Reports whether one member CRTC has already delivered its flip event
    /// while the aggregate transaction is still incomplete.
    pub fn is_crtc_completed(&self, token: KmsSubmissionToken, crtc_id: u32) -> bool {
        self.pending
            .get(&token)
            .is_some_and(|transaction| transaction.completed_crtcs.contains(&crtc_id))
    }

    /// Returns whether a CRTC is still owned by an incomplete transaction.
    ///
    /// The CRTC remains reserved after its own flip event until every member
    /// of the shared atomic transaction has completed.
    pub fn is_crtc_pending(&self, crtc_id: u32) -> bool {
        self.by_crtc.contains_key(&crtc_id)
    }

    pub fn pending_crtc_count(&self) -> usize {
        self.by_crtc.len()
    }
}
