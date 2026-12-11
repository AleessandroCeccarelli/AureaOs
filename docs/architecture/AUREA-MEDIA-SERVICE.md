# Aurea Media Service — architecture and Fedora 45 integration

- SPDX-License-Identifier: GPL-3.0-or-later
- Last reviewed: 2026-12-02
- Status: image-decoding foundation exists; system-wide media runtime selection is being integrated; Visio and professional media workflows remain planned.

## Purpose

AureaOS must provide a strong first-party multimedia foundation for common media and creative-work formats. This policy defines the formats the platform aims to read, write, import or export. It does not imply that every application or every encoder is already implemented. Third-party end-user applications are not part of the current image scope.

AureaOS starts exclusively with packages shipped by Fedora's official repositories. It develops its own integration, capability discovery, stable APIs and user experience on top of maintained Linux libraries rather than adding third-party repositories or creating a parallel codec stack:

- **GStreamer** is the selected multimedia framework. The current image selects its Base, Good and Ugly Free plugin packages; application-facing playback, capture, processing, synchronization, demuxing, decoding, encoding and muxing integrations remain future work.
- **PipeWire/WirePlumber** provide system audio routing in the current image. Shared audio/video session integration remains future work.
- **FFmpeg is neither selected nor installed in the current image.** It is not available as an image runtime or as a promised source of codecs, command-line conversion or GStreamer libav integration.
- **VA-API or vendor-supported Linux video acceleration** may be used when the GPU and driver expose a compatible interface. Hardware decode/encode is an optional runtime capability, not a requirement for the OpenGL ES compositor.
- The compositor remains exclusively OpenGL ES 2 through EGL. Video decode acceleration and desktop composition are separate subsystems; Vulkan is not part of the compositor graphics path.

## Future compatibility goals (not installed-image capabilities)

The lists below are future interoperability targets, not a statement that the current image can read or write these formats. The current image selects GStreamer Base, Good and Ugly Free plus PipeWire/WirePlumber, but no FFmpeg package. Fedora's official codec builds intentionally omit some formats; AureaOS must report the capabilities actually present and must not silently add external repositories to fill gaps.

## Compatibility tiers

### Core video codecs

| Codec | Expected use |
|---|---|
| H.264 / AVC | Common camera, phone, web, MP4 and editing interchange |
| H.265 / HEVC | Modern phones, cameras, UHD and delivery files |
| AV1 | Modern web streaming and efficient distribution |
| VP9 | Web video and WebM |
| VP8 | WebM and legacy web content |
| MPEG-1 / MPEG-2 Video | Legacy media, broadcast and DVD-derived content |
| MPEG-4 Part 2 | Older camera and archive files |
| ProRes (decode; encode when a suitable encoder is available) | Professional editing interchange |
| DNxHD / DNxHR (decode; encode when a suitable encoder is available) | Professional editing interchange |
| Motion JPEG | Cameras, capture and editing workflows |

### Core audio codecs

AAC / HE-AAC, MP3, Opus, Vorbis, FLAC, ALAC, WAV/PCM, AIFF/PCM, AC-3, E-AC-3 and common ADPCM variants. DTS-family decoding is an extended capability where a compatible plugin is available and redistribution is approved.

### Containers, streaming and interchange

MP4/MOV (ISO Base Media), Matroska (MKV), WebM, AVI, MPEG program/transport streams, Ogg, WAV, AIFF, FLV, MXF and common image-sequence workflows. Network and adaptive-streaming support should include HTTP(S), HLS and MPEG-DASH where the installed GStreamer plugins support them.

A container is not a codec: the ability to parse MP4, MOV, MKV or MXF does not guarantee that every codec or profile inside it is supported. Applications must query runtime capabilities and report missing decoders/encoders clearly.

### Subtitles and captions

SRT/SubRip, WebVTT, ASS/SSA and embedded text subtitles are core targets. Bitmap subtitle formats such as PGS and VobSub are extended targets subject to plugin availability.

### Image, photography and design formats

JPEG, PNG, GIF, WebP, AVIF, HEIF/HEIC, TIFF, BMP, SVG and ICO are common image targets. Professional photography workflows should cover camera RAW through maintained system libraries (for example LibRaw-compatible applications), with formats and camera support discovered from the installed backend. Animated WebP/AVIF and multi-page TIFF are distinct from static-image decoding and must not be claimed until implemented.

Vector/design interchange should include SVG and PDF; layered project formats remain application-specific and require the corresponding editor.

## Cross-platform document and office formats — future first-party scope

AureaOS may develop its own document, spreadsheet and presentation applications in a later phase. No third-party office suite is selected, bundled or installed in the current image.

The following formats are useful future interoperability targets for AureaOS-developed applications. No office application is bundled now; these formats guide future native AureaOS tools:

| Work type | Open formats | Microsoft / common interchange |
|---|---|---|
| Text documents | ODT, OTT, FODT, TXT, RTF, HTML | DOC, DOCX, DOCM, DOT, DOTX, DOTM |
| Spreadsheets | ODS, OTS, FODS, CSV, TSV | XLS, XLSX, XLSM, XLSB, XLTX, XLTM |
| Presentations | ODP, OTP, FODP | PPT, PPTX, PPTM, PPS, PPSX, POTX |
| Fixed-layout documents | PDF, PDF/A | PDF |
| Drawings / diagrams | SVG, PDF | VSD/VSDX and other formats subject to future importer support |
| E-books / publishing | EPUB, HTML | Application-dependent |

These are format goals, not current system capabilities. ODF is a sensible open-format target; DOCX/XLSX/PPTX interoperability and PDF support must be implemented and validated by future AureaOS applications. No office application or document viewer is included in the current multimedia package selection.

## Professional video and creative workflows

The platform format stack should support common ingest and delivery workflows, not claim that a codec package is a complete nonlinear editor. Only Fedora-shipped codecs and libraries are enabled initially; additional formats are considered only through an explicit first-party implementation and distribution review.

- **Ingest and playback:** camera and phone files, H.264/H.265/AV1/VP9, ProRes and DNx families when compatible plugins are installed.
- **Editing intermediates:** ProRes, DNxHR, image sequences, PCM/WAV and lossless intermediates where suitable encoders exist.
- **Delivery:** H.264/AAC MP4 as a broad compatibility target; H.265/HEVC, AV1, VP9 and WebM as additional targets when encoders and licensing permit.
- **Audio post-production:** PCM/WAV, FLAC, AIFF, AAC, MP3 and Opus; multichannel layouts and sample-rate conversion through the media pipeline.
- **Capture/streaming:** future PipeWire capture and GStreamer pipelines; OBS-class applications remain application choices, not part of the codec service itself.

Visio is the planned default video player. It must use the installed shared media stack, show available tracks/subtitles, support seeking and playlists, integrate with desktop media controls, and share AureaOS Human Interfaces themes, typography, icons and accessibility. It is not yet implemented.

## Fedora 45 image package policy

AureaOS uses Fedora's official repositories only. No RPM Fusion, third-party codec repository or external end-user application is added. FFmpeg is not selected or installed in the current image. The image explicitly selects:
- `gstreamer1-plugins-base`, `gstreamer1-plugins-good` and `gstreamer1-plugins-ugly-free`;
- `7zip`, `unar`, `libarchive`, `zip` and `unzip` for archive interoperability.

The `gstreamer1-plugins-bad-free` family remains deliberately excluded: Fedora's `bad-free-libs` subpackage bundles GStreamer Vulkan and CUDA runtime interfaces and introduces Vulkan loader dependencies. This is incompatible with AureaOS's strict OpenGL ES/EGL graphics policy. The selected Base, Good and Ugly Free plugin families remain; codec availability must be measured from the resulting image rather than assumed. Do not infer codec support from FFmpeg or promise any codec that has not been verified in the image.

These package names are present in Fedora 45 package metadata. The exact transaction must still succeed in the Fedora 45 KIWI build. Fedora's codec builds intentionally omit some proprietary or patent-encumbered formats; the installed runtime's actual capabilities must be queried rather than inferred from a broad format wish list.

The selected plugin families can provide demuxers, parsers, decoders, encoders, muxers, filters and sinks according to Fedora's build configuration. Applications must query the installed GStreamer registry and use only capabilities actually present; AureaOS must not silently add an external repository to fill gaps.

## Licensing and distribution

Codec support is both a technical and a distribution decision. H.264, HEVC, AAC and some professional or legacy codecs may involve patent, trademark, source-availability or redistribution conditions in particular jurisdictions and use cases. AureaOS must maintain a release-time legal review of the exact binaries, repositories, territories and distribution model.

Do not silently remove useful codecs from a user's local system, but do not describe every package in the broad compatibility stack as unrestricted or universally redistributable. Keep package provenance and licensing distinctions explicit. Optional nonfree or patent-encumbered components may require a separate installation choice if release review requires it.

## Runtime capability discovery

Applications must query the installed GStreamer registry and relevant system APIs rather than rely on a hard-coded promise that every codec is present. If a format cannot be decoded or encoded, the application should explain which capability is missing and offer a sensible fallback. Hardware acceleration is selected only when a compatible device/driver path is available; software decode remains the fallback where practical.

## System control and future Aurea Intelligence integration

Audio and video capabilities must remain available through their owning AureaOS services rather than through an AI-specific media path. Future Aurea Intelligence actions may request supported media-session controls or audio/video operations only through the typed, permission-controlled [AureaOS System Control Plane](AUREA-SYSTEM-CONTROL-PLANE.md). System volume/routing, playback-session control, microphone capture, video playback, camera capture and screen capture are distinct capabilities with separate authorization. PipeWire/WirePlumber remain the audio-routing foundation; GStreamer remains the selected media framework; Aurea Capture owns approved capture coordination. The compositor must not expose raw media devices or become an AI media-processing service.

This is an architectural extension point only. Aurea Intelligence is not connected to media controls, and the media service does not currently provide the complete audio/video session API.

## Aurea Media crate boundary

The existing `aurea-media` Rust crate currently provides bounded static-image decoding and owned RGBA8 output. It does not yet provide general video playback, audio decoding, editing, encoding, muxing or PipeWire integration.

Keep the crate's stable image API and resource limits independent from GPU objects, Smithay and compositor scheduling. GStreamer integration for applications should be introduced behind a separate, explicit media-pipeline API; codec and pipeline work must never run on the compositor render thread. The compositor must not become the owner of codec logic.

## Archive and compression interoperability

The first-party archive service should provide safe listing, integrity checking, extraction and creation through Fedora libraries and command-line engines. Initial interoperability targets:

- ZIP: create and extract; primary exchange format with Windows and macOS.
- 7z: create and extract using Fedora's `7zip` package.
- TAR, GZIP, BZIP2 and XZ: create and extract; support common `.tar.gz`, `.tar.bz2` and `.tar.xz` combinations.
- RAR: extraction through Fedora's `unar` package, including common RAR5 archives where supported; do not promise RAR archive creation.
- Additional formats such as CAB, ISO and other legacy archives only when the Fedora-provided backend reports support.

AureaOS should preserve filenames, Unicode paths, permissions where meaningful, timestamps and multi-volume/encrypted archive semantics where supported. Extraction must defend against path traversal, symlinks escaping the destination, decompression bombs, oversized entry counts and resource exhaustion. Never trust filename extensions alone; inspect archive signatures and validate paths before writing.

## Implementation status

- Static-image decode foundation: present in the repository; final Fedora image/runtime verification remains required.
- Fedora-only GStreamer and archive package selection: recorded in `tools/iso/fedora/config.sh` and `config.xml`; FFmpeg is not installed. Actual KIWI resolution and build validation remain pending.
- Third-party office suite: explicitly excluded from the current image. Native AureaOS document/productivity applications are future product work.
- Visio: confirmed product direction and default-player role; application implementation remains pending.
- Professional editing/capture: media stack foundation only; no complete first-party editor is claimed.
- Codec-by-codec verification: must be performed against the built image and actual GStreamer runtime capabilities before declaring a format certified.

## References

- GStreamer plugin modules and licensing notes: https://gstreamer.freedesktop.org/modules/
- GStreamer application and pipeline overview: https://gstreamer.freedesktop.org/documentation/application-development/introduction/gstreamer.html
- Fedora 45 package metadata: https://packages.fedoraproject.org/
