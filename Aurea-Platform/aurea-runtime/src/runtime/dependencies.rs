// SPDX-License-Identifier: GPL-3.0-or-later
//! Dependency validation and deterministic startup ordering.

use std::collections::{BTreeMap, BTreeSet};

use crate::{RuntimeError, ServiceId};

use super::ServiceEntry;

/// Calculates a stable topological order for the registered services.
pub(super) fn startup_order(
    services: &BTreeMap<ServiceId, ServiceEntry>,
) -> Result<Vec<ServiceId>, RuntimeError> {
    let mut indegree: BTreeMap<ServiceId, usize> =
        services.keys().cloned().map(|id| (id, 0)).collect();
    let mut dependents: BTreeMap<ServiceId, BTreeSet<ServiceId>> = BTreeMap::new();

    for (id, entry) in services {
        let mut dependencies = BTreeSet::new();
        for dependency in &entry.required {
            if !services.contains_key(dependency) {
                return Err(RuntimeError::MissingRequiredDependency {
                    service: id.clone(),
                    dependency: dependency.clone(),
                });
            }
            if dependencies.insert(dependency.clone()) {
                *indegree
                    .get_mut(id)
                    .expect("registered service has indegree") += 1;
                dependents
                    .entry(dependency.clone())
                    .or_default()
                    .insert(id.clone());
            }
        }
        for dependency in &entry.optional {
            if services.contains_key(dependency)
                && dependency != id
                && dependencies.insert(dependency.clone())
            {
                *indegree
                    .get_mut(id)
                    .expect("registered service has indegree") += 1;
                dependents
                    .entry(dependency.clone())
                    .or_default()
                    .insert(id.clone());
            }
        }
    }

    let mut ready: BTreeSet<ServiceId> = indegree
        .iter()
        .filter_map(|(id, degree)| (*degree == 0).then_some(id.clone()))
        .collect();
    let mut order = Vec::with_capacity(services.len());

    while let Some(id) = ready.pop_first() {
        order.push(id.clone());
        if let Some(children) = dependents.get(&id) {
            for child in children {
                let degree = indegree.get_mut(child).expect("dependent is registered");
                *degree -= 1;
                if *degree == 0 {
                    ready.insert(child.clone());
                }
            }
        }
    }

    if order.len() != services.len() {
        let cycle = indegree
            .into_iter()
            .filter_map(|(id, degree)| (degree > 0).then_some(id))
            .collect();
        return Err(RuntimeError::DependencyCycle(cycle));
    }

    Ok(order)
}
