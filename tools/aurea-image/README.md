<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# Aurea Image

Aurea Image is an optional, standalone Linux desktop utility for preparing Aurea Adaptive Icon Bundles (AAIB). It is deliberately located outside the Cargo workspace and is not included in the AureaOS ISO build.

## English

### What it does

- Imports separate Light and Dark SVG masters.
- Shows side-by-side previews on the current desktop theme background.
- Validates the SVG root, canonical `0 0 1024 1024` viewBox and a set of unsafe SVG constructs.
- Collects the application Desktop Entry ID, display name and output directory.
- Creates a normalized bundle containing `icon.toml`, `light.svg` and `dark.svg`.
- Never edits source artwork or an installed application package.
- Refuses to overwrite an existing output bundle.

Aurea Image is currently an AAIB authoring utility, not a full vector drawing application. It does not yet draw symbols, remove backgrounds, trace raster images, crop artwork, invent a Dark variant, recolor brand marks, rasterize or install icons system-wide. Prepare and review the SVG masters in a graphics editor first. The preview is optional and requires CairoSVG.

### Requirements

- Linux desktop session
- Python 3.11+
- Tkinter
- Optional preview dependency: CairoSVG

On Fedora:

```bash
sudo dnf install python3 python3-tkinter
python3 -m pip install --user cairosvg
```

CairoSVG is only needed for previews; bundle creation and SVG structural validation use the Python standard library.

### Run

From the repository root:

```bash
python3 tools/aurea-image/aurea_image.py
```

Choose the Light SVG and Dark SVG, enter the exact application Desktop Entry ID (for example `org.example.Editor`), provide a display name and choose an output directory. Review the two previews and create the bundle. The output directory contains:

```text
org.example.Editor/
├── icon.toml
├── light.svg
└── dark.svg
```

The generated bundle is not installed automatically. It can be reviewed and supplied to the AAIB packaging/installation workflow. AAIB adoption is voluntary for third-party applications, and users must have the rights to modify and redistribute imported artwork.

## Italiano

### Cosa fa

- Importa due master SVG distinti per tema chiaro e scuro.
- Mostra le anteprime affiancate sullo sfondo del tema desktop corrente.
- Verifica l'elemento radice SVG, il viewBox canonico `0 0 1024 1024` e alcuni costrutti SVG non sicuri.
- Raccoglie Desktop Entry ID, nome visualizzato e directory di destinazione.
- Crea un bundle normalizzato con `icon.toml`, `light.svg` e `dark.svg`.
- Non modifica le immagini sorgenti né i pacchetti applicativi installati.
- Non sovrascrive un bundle già esistente.

Attualmente Aurea Image è uno strumento per preparare bundle AAIB, non un'applicazione completa di disegno vettoriale. Non disegna ancora simboli, non rimuove sfondi, non vettorializza immagini raster, non ritaglia le opere, non inventa la variante scura, non ricolora i marchi, non rasterizza e non installa icone nel sistema. Preparare e revisionare prima i master SVG con un editor grafico. L'anteprima è facoltativa e richiede CairoSVG.

### Requisiti

- Sessione desktop Linux
- Python 3.11 o successivo
- Tkinter
- Dipendenza facoltativa per le anteprime: CairoSVG

Su Fedora:

```bash
sudo dnf install python3 python3-tkinter
python3 -m pip install --user cairosvg
```

CairoSVG serve soltanto per visualizzare le anteprime; la creazione del bundle e la verifica strutturale SVG utilizzano la libreria standard di Python.

### Avvio

Dalla radice del repository:

```bash
python3 tools/aurea-image/aurea_image.py
```

Selezionare SVG chiaro e SVG scuro, inserire il Desktop Entry ID esatto dell'applicazione (per esempio `org.example.Editor`), indicare il nome visualizzato e scegliere la directory di destinazione. Controllare le due anteprime e creare il bundle. La directory generata contiene:

```text
org.example.Editor/
├── icon.toml
├── light.svg
└── dark.svg
```

Il bundle generato non viene installato automaticamente. Può essere revisionato e poi fornito al flusso di confezionamento/installazione AAIB. L'adesione AAIB è facoltativa per le applicazioni di terze parti e l'utente deve possedere i diritti necessari per modificare e ridistribuire le immagini importate.
