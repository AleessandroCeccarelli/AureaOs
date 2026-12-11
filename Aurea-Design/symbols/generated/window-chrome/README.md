# Window chrome Fluent raster assets

The canonical source symbols are retained in the Microsoft Fluent UI System Icons collection (MIT):

| AureaOS semantic name | Fluent source |
| --- | --- |
| `minimize` | `Subtract/SVG/ic_fluent_subtract_24_regular.svg` |
| `maximize` | `Maximize/SVG/ic_fluent_maximize_24_regular.svg` |
| `restore` | `Window/SVG/ic_fluent_window_24_regular.svg` |
| `close` | `Dismiss/SVG/ic_fluent_dismiss_24_regular.svg` |

Generate light and dark 24×24 premultiplied RGBA8 runtime assets from the repository root:

```bash
bash tools/assets/render-window-chrome-symbols.sh
```

On Fedora Linux 45, the host-side SVG renderer is provided by:

```bash
sudo dnf5 install librsvg2-tools
```

The exporter uses the repository's bounded PNG-to-RGBA converter. It writes raw, tightly packed RGBA8 files and a manifest. No SVG renderer, Cairo, or GLib dependency is added to the compositor runtime. The generated payloads are build/runtime assets and should be regenerated from the retained SVG sources, never edited manually.

The GLES caption renderer currently has a provisional vector-like fallback. Loading these generated payloads into the renderer cache is the next integration step; the presence of exported files alone does not mean the runtime has switched to the Fluent artwork.
