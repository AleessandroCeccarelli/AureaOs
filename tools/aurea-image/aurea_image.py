#!/usr/bin/env python3
# SPDX-License-Identifier: GPL-3.0-or-later
"""Aurea Image — standalone AAIB icon bundle creator (Python 3.11+, Tk)."""
from __future__ import annotations

import re
import shutil
import tkinter as tk
import tomllib
import xml.etree.ElementTree as ET
from pathlib import Path
from tkinter import filedialog, messagebox, ttk

DESKTOP_ID = re.compile(r"^[A-Za-z0-9][A-Za-z0-9_.-]*$")
VIEW_BOX = "0 0 1024 1024"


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
    import json
    return json.dumps(value, ensure_ascii=False)


class AureaImage(tk.Tk):
    def __init__(self) -> None:
        super().__init__()
        self.title("Aurea Image — AAIB Icon Creator")
        self.geometry("760x540")
        self.minsize(650, 480)
        self.configure(padx=22, pady=18)
        self.light = tk.StringVar()
        self.dark = tk.StringVar()
        self.desktop_id = tk.StringVar(value="org.example.Application")
        self.display_name = tk.StringVar()
        self.output = tk.StringVar(value=str(Path.home() / "Aurea-Icons"))
        self._build()

    def _build(self) -> None:
        ttk.Label(self, text="Aurea Image", font=("TkDefaultFont", 22, "bold")).pack(anchor="w")
        ttk.Label(
            self,
            text="Create optional Aurea Adaptive Icon Bundles from your own SVG artwork.",
            wraplength=700,
        ).pack(anchor="w", pady=(2, 18))
        self._file_row("Light SVG artwork", self.light)
        self._file_row("Dark SVG artwork", self.dark)
        self._entry_row("Desktop Entry ID", self.desktop_id)
        self._entry_row("Application name", self.display_name)
        self._entry_row("Output directory", self.output, browse=True)
        ttk.Separator(self).pack(fill="x", pady=18)
        ttk.Label(
            self,
            text=(
                "Artwork requirements: transparent canvas, symbol only, no backing tile; "
                "1024 × 1024 viewBox. Your original files are never modified."
            ),
            wraplength=700,
        ).pack(anchor="w")
        ttk.Label(
            self,
            text=(
                "Requisiti: canvas trasparente, solo simbolo, nessun riquadro di sfondo; "
                "viewBox 1024 × 1024. I file originali non vengono mai modificati."
            ),
            wraplength=700,
        ).pack(anchor="w", pady=(5, 0))
        ttk.Button(self, text="Create AAIB bundle / Crea bundle AAIB", command=self.create).pack(
            anchor="e", pady=(20, 0)
        )

    def _file_row(self, label: str, variable: tk.StringVar) -> None:
        row = ttk.Frame(self)
        row.pack(fill="x", pady=5)
        ttk.Label(row, text=label, width=22).pack(side="left")
        ttk.Entry(row, textvariable=variable).pack(side="left", fill="x", expand=True)
        ttk.Button(row, text="Browse…", command=lambda: self._choose_svg(variable)).pack(
            side="left", padx=(8, 0)
        )

    def _entry_row(self, label: str, variable: tk.StringVar, browse: bool = False) -> None:
        row = ttk.Frame(self)
        row.pack(fill="x", pady=5)
        ttk.Label(row, text=label, width=22).pack(side="left")
        ttk.Entry(row, textvariable=variable).pack(side="left", fill="x", expand=True)
        if browse:
            ttk.Button(row, text="Browse…", command=self._choose_output).pack(
                side="left", padx=(8, 0)
            )

    def _choose_svg(self, variable: tk.StringVar) -> None:
        selected = filedialog.askopenfilename(
            title="Select SVG artwork",
            filetypes=[("SVG artwork", "*.svg"), ("All files", "*")],
        )
        if selected:
            variable.set(selected)

    def _choose_output(self) -> None:
        selected = filedialog.askdirectory(title="Choose bundle output directory")
        if selected:
            self.output.set(selected)

    def create(self) -> None:
        try:
            desktop_id = self.desktop_id.get().strip()
            if not DESKTOP_ID.fullmatch(desktop_id):
                raise ValueError("Desktop Entry ID is invalid.")
            display_name = self.display_name.get().strip()
            if not display_name:
                raise ValueError("Application name is required.")
            light = Path(self.light.get()).expanduser().resolve(strict=True)
            dark = Path(self.dark.get()).expanduser().resolve(strict=True)
            if light.suffix.lower() != ".svg" or dark.suffix.lower() != ".svg":
                raise ValueError("Both artwork files must be SVG.")
            validate_svg(light)
            validate_svg(dark)
            output_root = Path(self.output.get()).expanduser().resolve()
            output_root.mkdir(parents=True, exist_ok=True)
            target = output_root / desktop_id
            if target.exists():
                raise FileExistsError(f"{target} already exists. Choose another output directory.")
            stage = output_root / f".{desktop_id}.tmp"
            if stage.exists():
                raise FileExistsError(f"Temporary path already exists: {stage}")
            stage.mkdir()
            try:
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
            except Exception:
                shutil.rmtree(stage, ignore_errors=True)
                raise
            messagebox.showinfo(
                "Aurea Image",
                f"AAIB bundle created successfully:\n{target}\n\n"
                "The original application and its installed icon were not changed.",
            )
        except Exception as error:
            messagebox.showerror("Aurea Image", str(error))


if __name__ == "__main__":
    AureaImage().mainloop()
