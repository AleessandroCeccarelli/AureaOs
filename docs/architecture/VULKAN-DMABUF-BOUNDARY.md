# AureaOS Vulkan and DMA-BUF boundary

Status: accepted architecture direction; implementation and hardware validation are in progress.

## Scope

AureaOS owns its scene-rendering policy and renderer resources, but it does not own a parallel Linux graphics stack. Fedora/Mesa and the kernel provide device drivers and graphics infrastructure; Smithay is the preferred integration layer for Wayland and DRM/backend operations. Custom code is justified only for a compositor-specific gap not covered by a suitable maintained abstraction.

The boundary is:

- Fedora/Linux and Smithay own platform device discovery, DRM/KMS integration, session access and backend lifecycle through their supported interfaces.
- The AureaOS renderer owns its Vulkan rendering device/context only to the extent required to render its scene, plus its own command/resource lifetime.
- DMA-BUF interoperability is an optional adapter for client-buffer import or efficient presentation. It is not a mandatory platform foundation.
- Smithay adapters translate between public Smithay types and the narrow AureaOS renderer contract. They must not expose internal implementation details through product APIs.

## Smithay Vulkan allocator assessment

Smithay 0.7's Vulkan allocator is a useful reference and a possible transitional adapter, but it is not the target owner of AureaOS render targets. It creates and owns its own Vulkan logical device and does not expose its internal raw image as an AureaOS renderer resource.

The earlier adapter around Smithay's allocator may remain temporarily for compatibility experiments and comparison tests. It must not be treated as the production allocator for the AureaOS renderer.

AureaOS may own Vulkan images and memory that are genuinely renderer-owned, but it must first evaluate Fedora/Mesa and Smithay allocation/import abstractions for the pinned version. Do not create a custom allocator solely to own DRM/KMS or client-buffer lifecycle. Any remaining native allocator must be minimal, isolated and justified by a documented renderer requirement.

Smithay remains useful for DRM, Wayland and public DMA-BUF integration types. If a Smithay abstraction prevents AureaOS from meeting a documented requirement, the compositor may use a narrower adapter or a native implementation behind the same internal interface.

## Device identity

The Vulkan physical device used for capability discovery and allocation must correspond to the DRM device used for scan-out. Query both primary and render node identities through VK_EXT_physical_device_drm. A missing extension or unavailable identity is a reason to reject the direct path, not to guess.

When selecting a device for a known DRM node, match either its primary node or render node. The exact node used for KMS operations remains the primary DRM node owned by the DRM device manager.

The extension plan is specific to the renderer path being used. Failure of an optional DMA-BUF/direct-scanout extension must disable that optimization, not the entire desktop, if a validated non-DMA-BUF presentation path exists.

## Format and layout contract

DMA-BUF is an optional interoperability path, not the default definition of a graphics buffer. When it is used, the importer must preserve and validate:

- FourCC format and DRM modifier;
- width and height;
- number of memory planes;
- each plane's FD handle, offset and stride;
- Y-inversion and other relevant buffer flags.

Never infer the Vulkan DRM modifier layout from FourCC alone. Never silently replace an explicit modifier with linear or implicit layout. Reject unsupported layouts explicitly. Multi-plane formats must be handled according to their Vulkan DRM modifier memory-plane binding rules, not by assuming one FD equals one Vulkan image plane.

## Synchronization contract

The full producer-to-consumer chain must use a consistent synchronization model. AureaOS will implement explicit synchronization where supported, with a documented and capability-checked fallback only when the complete producer/consumer path supports implicit synchronization.

Do not mix explicit and implicit synchronization assumptions. Buffer reuse and destruction must wait for all relevant GPU and KMS consumers to finish.

## Presentation sequence

The planned path is:

1. Discover DRM device and output capabilities.
2. Select the Vulkan physical device associated with that DRM node.
3. Negotiate required device extensions and intersect exact FourCC/modifier pairs.
4. Verify image-format properties and the requested usage for the intended dimensions.
5. Allocate a render target with the AureaOS-owned allocator and export its DMA-BUF.
6. Render using AureaOS-owned Vulkan resources and synchronization.
7. Import the DMA-BUF into DRM/KMS, create a framebuffer, and issue an atomic test-only commit.
8. Only after a successful test-only commit, schedule a real atomic commit/page flip.
9. Retire and recycle buffers only after GPU and KMS completion.

## Validation policy

Static capability intersection is not proof of successful allocation, import, framebuffer creation, atomic commit or presentation. Each stage needs its own error path and test.

Unit tests cover deterministic metadata and policy validation. Hardware tests cover Vulkan allocation, DMA-BUF export/import, synchronization, KMS framebuffer creation, atomic test-only commit, page flips, hotplug and device loss.

No renderer API may claim presentation support until the hardware path has been exercised on supported devices.
