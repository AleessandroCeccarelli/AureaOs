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


## AppImage distribution / Distribuzione AppImage

### English

The intended end-user deliverable is a **standalone Type 2 AppImage**, not a Python script. It bundles the application executable and its Python/Tk runtime dependencies into one distributable file. It is built outside the Cargo workspace and is not included in the AureaOS ISO.

Build on the target architecture (x86_64 or aarch64) using a Linux environment with a compatible glibc baseline. Install the build requirements in an isolated virtual environment and provide the official AppImageKit `appimagetool` executable:

```bash
python3 -m venv .venv
. .venv/bin/activate
pip install -r tools/aurea-image/requirements-build.txt
```

Then run:

```bash
APPIMAGETOOL=/absolute/path/to/appimagetool ARCH=x86_64 \
  tools/aurea-image/build-appimage.sh
```

The output is `tools/aurea-image/dist/Aurea-Image-x86_64.AppImage`. Build an aarch64 image on a native aarch64 builder with `ARCH=aarch64`. Do not assume cross-architecture execution.

To run it, download the file, mark it executable if the browser/file manager did not preserve that permission, then launch it:

```bash
chmod +x Aurea-Image-x86_64.AppImage
./Aurea-Image-x86_64.AppImage
```

Most desktop file managers can launch an executable AppImage on double-click, subject to their executable-file/security preferences. AppImage Type 2 normally uses FUSE to mount its embedded SquashFS image; systems without a working FUSE setup may need the distribution's FUSE compatibility package or the AppImage extraction fallback. Therefore AppImage is broadly portable, but no single binary can be promised to run on literally every Linux distribution, CPU architecture or desktop policy without compatibility checks.

### Italiano

Il prodotto destinato agli utenti finali deve essere una **AppImage autonoma di tipo 2**, non uno script Python. Il pacchetto contiene l'eseguibile dell'applicazione e le dipendenze Python/Tk necessarie in un unico file distribuibile. Viene creato fuori dal workspace Cargo e non viene incluso nella ISO AureaOS.

La compilazione va eseguita per l'architettura di destinazione (x86_64 o aarch64), in un ambiente Linux con una versione di glibc sufficientemente compatibile. Le dipendenze di compilazione vengono installate in un ambiente virtuale isolato; serve inoltre l'eseguibile ufficiale `appimagetool` di AppImageKit:

```bash
python3 -m venv .venv
. .venv/bin/activate
pip install -r tools/aurea-image/requirements-build.txt
```

Poi eseguire:

```bash
APPIMAGETOOL=/percorso/assoluto/appimagetool ARCH=x86_64 \
  tools/aurea-image/build-appimage.sh
```

Il risultato è `tools/aurea-image/dist/Aurea-Image-x86_64.AppImage`. Per aarch64 occorre compilare su un builder aarch64 nativo impostando `ARCH=aarch64`. Non va data per scontata l'esecuzione cross-architecture.

Per utilizzarla, scaricare il file, assegnargli il permesso di esecuzione se il browser o il file manager non lo hanno conservato, quindi avviarlo:

```bash
chmod +x Aurea-Image-x86_64.AppImage
./Aurea-Image-x86_64.AppImage
```

La maggior parte dei file manager desktop può avviare un'AppImage eseguibile con doppio clic, in base alle proprie impostazioni di sicurezza e di esecuzione dei file. AppImage Type 2 utilizza normalmente FUSE per montare il filesystem SquashFS incorporato; sui sistemi senza FUSE funzionante può essere necessario il pacchetto di compatibilità FUSE della distribuzione oppure la modalità alternativa di estrazione. AppImage offre quindi ampia portabilità, ma non è corretto promettere che un singolo binario funzioni senza verifiche su letteralmente ogni distribuzione Linux, architettura CPU e configurazione desktop.
