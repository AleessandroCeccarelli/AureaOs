<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# Aurea Display — GPU hardware evidence

**Status:** read-only PCI evidence capture is implemented. Hardware role
classification, policy persistence and worker admission are not yet wired.

## Ownership

`aurea-drm-linux` owns discovery of seat-scoped DRM card candidates and
captures optional facts from each candidate's PCI parent. It does not open
DRM nodes or own Session registrations.

`aurea-desktop::composition::display::gpu_policy` owns immutable
composition-facing evidence snapshots and explicit admission intent. It does
not probe hardware itself, open descriptors, or mutate the worker owner set.

## Captured evidence

When a PCI parent is available, the discovery candidate may expose:

- PCI vendor and device identifiers;
- PCI class code and revision;
- subsystem vendor and device identifiers;
- the current PCI address (BDF) as a topology locator;
- the canonical PCI sysfs path, retained only for evidence-based joins with
  separately observed kernel transport topology.

Every field is optional. Missing sysfs attributes remain unknown; they are
never replaced with guessed values. Non-PCI DRM devices remain valid
candidates with no PCI evidence.

The kernel `boot_vga` attribute remains a separate discovery fact. It is not
a universal GPU-role classifier and must not be interpreted as a complete
primary/secondary, integrated/discrete or performance policy.

## Identity and trust boundaries

`DrmDeviceIdentity` derived from the kernel device number remains the
candidate identity for the device-node lifetime. A PCI BDF and canonical sysfs path are current topology locators: they can
change after hardware topology changes and must not be persisted as the
durable identity of a GPU. The canonical path may be compared with the
independently captured Type-C/Thunderbolt hierarchy, but a path relationship
alone does not establish authorization, active PCIe tunnelling, GPU usability
or an external-GPU role.

The inventory evidence is descriptive metadata, not proof that a device is
safe or available to open. Opening remains exclusively mediated by
`SessionOwner`; the opened descriptor identity must still be checked against
the candidate before a Display owner is constructed.

## External devices and Thunderbolt

The presence of PCI metadata does not prove that a GPU is internal or
external. A Thunderbolt-attached GPU can appear in the PCI hierarchy, and
classifying it requires validated topology evidence across the relevant
Type-C/Thunderbolt and PCI bridge relationships, including hotplug lifetime
and authorization state. Aurea KMS already captures global Type-C/Thunderbolt topology, including
kernel hierarchy, authorization and domain security observations. The composition GPU policy manager now exposes a read-only correlation
step that requires one unambiguous canonical-path ancestor classified by the
kernel topology as a connected Thunderbolt device. It preserves the exact
kernel authorization state and reports missing, unavailable, invalid and
ambiguous observations separately. The complete Display topology batch now exposes this correlation against
its exact captured transport revision, without triggering a second sysfs scan.
The worker does not yet consume that batch evidence, and the correlation does
not prove active PCIe tunnelling or graphics readiness.
`External` therefore remains an explicit policy role, not an automatically
inferred fact.

## Next integration boundary

The evidence collector currently returns a snapshot for a complete seat
inventory. The next stages must connect the read-only correlation result to the
worker's inventory/hotplug lifecycle without collapsing unknown or
unauthorized states. Renderer/GBM/EGL capability reporting belongs to the Aurea Graphics
service boundary, as defined by the GPU platform integration contract; Display
must consume that report rather than infer rendering capability from PCI
metadata. Persisted user policy can then select validated exact secondary
identities for worker reconciliation. This document does not
claim secondary GPU admission, cross-GPU rendering, workload migration,
power switching, or Thunderbolt eGPU operation.
