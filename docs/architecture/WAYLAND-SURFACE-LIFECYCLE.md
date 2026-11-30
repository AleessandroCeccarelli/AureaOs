# Wayland surface lifecycle

## Scope

This document records the native Wayland surface lifecycle implemented by the AureaOS compositor. AureaOS does not ship a synthetic Welcome window or a demo desktop client. The first visible desktop is composed by the compositor itself from its native desktop scene; ordinary application windows are separate Wayland clients.

## SHM validation guarantees


## Current limitations

- Popup lifecycle, interactive move/resize, and full window decorations are not part of the current surface milestone.
- The native desktop scene and its wallpaper, icons and shell layers are being integrated directly into the compositor renderer; they must not be represented by a fake application window.

