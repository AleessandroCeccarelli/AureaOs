#!/usr/bin/env python3
# SPDX-License-Identifier: GPL-3.0-or-later
"""Aurea Image — standalone AAIB icon authoring utility (Python 3.11+, Tk)."""
from __future__ import annotations

import io
import json
import re
import shutil
import tkinter as tk
import tomllib
import xml.etree.ElementTree as ET
from pathlib import Path
from tkinter import filedialog, messagebox, ttk

DESKTOP_ID = re.compile(r"^[A-Za-z0-9][A-Za-z0-9_.-]*$")
VIEW_BOX = "0 0 1024 1024"
PREVIEW_SIZE = 176


def validate_svg(path: Path) -> None:
    root = ET.parse(path).getroot()
    if root.tag.rsplit("}", 1)[-1] != "svg":
        raise ValueError(f"{path.name}: root element must be <svg>")
    if root.attrib.get("viewBox") != VIEW_BOX:
        raise ValueError(f"{path.name}: viewBox must be {VIEW_BOX!r}")
    for node in root.iter():
        name = node.tag.rsplit("}", 1)[-1]
        if name in {"script", "foreignObject", "image"}:
            raise ValueError(f"{path.name}: forbidden SVG element <{name}>")
        for key, value in node.attrib.items():
            local = key.rsplit("}", 1)[-1].lower()
            if local.startswith("on") or local == "href":
                raise ValueError(f"{path.name}: event or external reference is not allowed")
            if "url(" in value.lower() and not re.fullmatch(
                r".*url\(#[A-Za-z_][A-Za-z0-9_.:-]*\).*", value
            ):
                raise ValueError(f"{path.name}: external CSS URL is not allowed")


def toml_quote(value: str) -> str:
    return json.dumps(value, ensure_ascii=False)


class AureaImage(tk.Tk):
    def __init__(self) -> None:
        super().__init__()
        self.title("Aurea Image")
        self.geometry("900x760")
        self.minsize(760, 650)
        self.configure(padx=22, pady=18)
        self.light = tk.StringVar()
        self.dark = tk.StringVar()
        self.desktop_id = tk.StringVar(value="org.example.Application")
        self.display_name = tk.StringVar()
        self.output = tk.StringVar(value=str(Path.home() / "Aurea-Icons"))
        self.preview_images: list[tk.PhotoImage] = []
        self.status = tk.StringVar(value="Select your Light and Dark SVG artwork to preview it.")
        self._build()

    def _build(self) -> None:
        header = ttk.Frame(self)
        header.pack(fill="x")
        ttk.Label(header, text="Aurea Image", font=("TkDefaultFont", 24, "bold")).pack(anchor="w")
        ttk.Label(
            header,
            text="Aurea Adaptive Icon Bundle creator · Creatore di icone AAIB",
        ).pack(anchor="w", pady=(2, 14))

        previews = ttk.Frame(self)
        previews.pack(fill="x", pady=(0, 12))
        self.light_preview = self._preview_panel(previews, "LIGHT · TEMA CHIARO")
        self.dark_preview = self._preview_panel(previews, "DARK · TEMA SCURO")

        self._file_row("Light SVG · SVG chiaro", self.light, self.light_preview)
        self._file_row("Dark SVG · SVG scuro", self.dark, self.dark_preview)

        details = ttk.LabelFrame(self, text="Application · Applicazione")
        details.pack(fill="x", pady=(14, 0))
        self._entry_row(details, "Desktop Entry ID", self.desktop_id)
        self._entry_row(details, "Application name · Nome", self.display_name)
        self._entry_row(details, "Output directory · Destinazione", self.output, browse=True)

        guidance = ttk.LabelFrame(self, text="Artwork guidance · Requisiti grafici")
        guidance.pack(fill="x", pady=(14, 0))
        ttk.Label(
            guidance,
            text=(
                "Use the authentic app symbol only: transparent canvas, no tile or backing shape. "
                "Keep the same silhouette and geometry in both variants. The Dark artwork is "
                "authored separately; Aurea Image never inverts or recolors it automatically.\n"
                "Usa soltanto il simbolo autentico: canvas trasparente, senza riquadri. "
                "Mantieni silhouette e geometria nelle due varianti. La versione scura si prepara "
                "separatamente: Aurea Image non inverte né ricolora automaticamente."
            ),
            wraplength=820,
            justify="left",
        ).pack(anchor="w", padx=10, pady=10)

        footer = ttk.Frame(self)
        footer.pack(fill="x", pady=(16, 0))
        ttk.Label(footer, textvariable=self.status, wraplength=580).pack(
            side="left", fill="x", expand=True
        )
        ttk.Button(
            footer,
            text="Create AAIB bundle · Crea bundle",
            command=self.create,
        ).pack(side="right")

    def _preview_panel(self, parent: ttk.Frame, title: str) -> ttk.Label:
        panel = ttk.LabelFrame(parent, text=title)
        panel.pack(side="left", fill="both", expand=True, padx=5)
        preview = ttk.Label(panel, text="No artwork\nNessuna icona", anchor="center")
        preview.pack(fill="both", expand=True, padx=8, pady=8, ipady=36)
        return preview

    def _file_row(
        self, label: str, variable: tk.StringVar, preview: ttk.Label
    ) -> None:
        row = ttk.Frame(self)
        row.pack(fill="x", pady=4)
        ttk.Label(row, text=label, width=25).pack(side="left")
        ttk.Entry(row, textvariable=variable).pack(side="left", fill="x", expand=True)
        ttk.Button(
            row,
            text="Choose… · Scegli",
            command=lambda: self._choose_svg(variable, preview),
        ).pack(side="left", padx=(8, 0))

    def _entry_row(
        self, parent: ttk.LabelFrame, label: str, variable: tk.StringVar,
        browse: bool = False,
    ) -> None:
        row = ttk.Frame(parent)
        row.pack(fill="x", padx=8, pady=5)
        ttk.Label(row, text=label, width=27).pack(side="left")
        ttk.Entry(row, textvariable=variable).pack(side="left", fill="x", expand=True)
        if browse:
            ttk.Button(
                row, text="Choose…",
                command=self._choose_output,
            ).pack(side="left", padx=(8, 0))

    def _choose_svg(self, variable: tk.StringVar, preview: ttk.Label) -> None:
        selected = filedialog.askopenfilename(
            title="Select SVG artwork · Seleziona SVG",
            filetypes=[("SVG artwork", "*.svg"), ("All files", "*")],
        )
        if not selected:
            return
        variable.set(selected)
        self._show_preview(Path(selected), preview)

    def _show_preview(self, path: Path, target: ttk.Label) -> None:
        try:
            validate_svg(path)
            try:
                import cairosvg
            except ImportError as error:
                raise RuntimeError(
                    "SVG preview requires CairoSVG. Install it with: "
                    "python3 -m pip install --user cairosvg"
                ) from error
            png = cairosvg.svg2png(
                url=str(path), output_width=PREVIEW_SIZE, output_height=PREVIEW_SIZE
            )
            image = tk.PhotoImage(data=png.hex() if False else self._png_data(png))
            target.configure(image=image, text="")
            target.image = image
            self.preview_images.append(image)
            self.status.set(f"Preview loaded · Anteprima caricata: {path.name}")
        except Exception as error:
            target.configure(image="", text="Preview unavailable\nAnteprima non disponibile")
            target.image = None
            self.status.set(str(error))

    @staticmethod
    def _png_data(png: bytes) -> str:
        import base64
        return base64.b64encode(png).decode("ascii")

    def _choose_output(self) -> None:
        selected = filedialog.askdirectory(title="Choose bundle output directory")
        if selected:
            self.output.set(selected)

    def create(self) -> None:
        stage: Path | None = None
        try:
            desktop_id = self.desktop_id.get().strip()
            if not DESKTOP_ID.fullmatch(desktop_id):
                raise ValueError("Desktop Entry ID is invalid · Identificativo non valido.")
            display_name = self.display_name.get().strip()
            if not display_name:
                raise ValueError("Application name is required · Il nome è obbligatorio.")
            light = Path(self.light.get()).expanduser().resolve(strict=True)
            dark = Path(self.dark.get()).expanduser().resolve(strict=True)
            if light.suffix.lower() != ".svg" or dark.suffix.lower() != ".svg":
                raise ValueError("Both artwork files must be SVG · Entrambi i file devono essere SVG.")
            validate_svg(light)
            validate_svg(dark)
            output_root = Path(self.output.get()).expanduser().resolve()
            output_root.mkdir(parents=True, exist_ok=True)
            target = output_root / desktop_id
            if target.exists():
                raise FileExistsError(
                    f"{target} already exists. Choose another output directory."
                )
            stage = output_root / f".{desktop_id}.tmp"
            if stage.exists():
                raise FileExistsError(f"Temporary path already exists: {stage}")
            stage.mkdir()
            shutil.copyfile(light, stage / "light.svg")
            shutil.copyfile(dark, stage / "dark.svg")
            manifest = (
                "# SPDX-License-Identifier: GPL-3.0-or-later\n"
                "# Generated by Aurea Image. Edit the source artwork, not this file.\n"
                'format = "aurea-icon"\nversion = 1\n'
                f"desktop_id = {toml_quote(desktop_id)}\n"
                f"display_name = {toml_quote(display_name)}\n"
                "logical_size = 64\nview_box = \"0 0 1024 1024\"\n\n"
                "[artwork]\nkind = \"application-symbol\"\n"
                "symbol_only = true\ntransparent_canvas = true\n"
                "preserve_alpha = true\ncontainer = \"none\"\n"
                "preserve_brand_colors = true\n\n"
                "[variants]\nlight = \"light.svg\"\ndark = \"dark.svg\"\n\n"
                "[export]\nsource_format = \"svg\"\n"
                "runtime_format = \"rgba8-premultiplied\"\n"
                "pixel_sizes = [64, 96, 128, 192]\n"
            )
            (stage / "icon.toml").write_text(manifest, encoding="utf-8")
            parsed = tomllib.loads(manifest)
            if parsed.get("desktop_id") != desktop_id:
                raise ValueError("Generated AAIB manifest did not validate.")
            stage.rename(target)
            stage = None
            self.status.set(f"Bundle created · Bundle creato: {target}")
            messagebox.showinfo(
                "Aurea Image",
                f"AAIB bundle created successfully:\n{target}\n\n"
                "The original application and its installed icon were not changed.",
            )
        except Exception as error:
            if stage is not None:
                shutil.rmtree(stage, ignore_errors=True)
            messagebox.showerror("Aurea Image", str(error))
            self.status.set(f"Error · Errore: {error}")


if __name__ == "__main__":
    AureaImage().mainloop()
