<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# AURORA Contracts and Events

## Public contract location
Shared technology-independent contracts belong in
`Aurea-APIs/aurea-desktop-api`. Domain implementations belong in their
owning service crates. Platform-specific types remain private to adapters.

A public contract defines domain identity, request inputs, validation,
typed results and errors, events and ordering, capability discovery,
cancellation, authorization, lifecycle and compatibility expectations.

## API design
- Prefer domain types where meaning matters.
- Distinguish physical, runtime, protocol and persistent identities.
- Do not expose file descriptors, device handles or renderer objects as
  domain contracts.
- Avoid catch-all command enums when separate services own operations.
- Validate external data at ingress.
- Make compatibility and breaking changes deliberate.

## Events
Events describe facts that happened. Commands request actions. Queries return
snapshots without mutating state.

Specify producer, identity/generation, ordering scope, monotonic timestamp
semantics, delivery guarantees, queue bounds, backpressure and cancellation.
High-frequency input/render data must not be forced through an unbounded
global queue. Use bounded channels, batching or direct calls according to the
latency contract.

## Direct-touch example
The public contract is
`aurea_desktop_api::input::touchscreen`. It defines contact identity,
completion classification, updates and the `TouchContactService` trait.
The implementation currently resides in
`aurea_input::TouchContactManager`.

Protocol slot numbers are not contact identities. A protocol adapter maps
AureaOS contact IDs to client-facing slot numbers and removes the mapping when
the contact ends or is cancelled. This is the reference pattern: public
contract, owning implementation, narrow adapter.
