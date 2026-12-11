<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# Aurea Image

Aurea Image is an optional, standalone Linux desktop utility for preparing Aurea Adaptive Icon Bundles (AAIB). It is deliberately located outside the Cargo workspace and is not included in the AureaOS ISO build.

## English

### Purpose

Aurea Image lets application developers, maintainers and users who have the necessary artwork rights prepare an AAIB bundle from their own Light and Dark SVG symbol artwork. AAIB adoption is voluntary for third-party applications.

The utility:
- Imports two SVG masters (Light and Dark).
- Checks the SVG root, the canonical 1024 × 1024 viewBox and a small set of unsafe SVG constructs.
- Creates a normalized bundle containing `icon.toml`, `light.svg` and `dark.svg`.
- Never edits the source artwork or an installed application package.
- Refuses to overwrite an existing output bundle.

It does not automatically remove backgrounds, trace raster artwork, invent a Dark design, recolor brand marks, rasterize images, install icons system-wide or modify Desktop Entry files. Artwork preparation and rights clearance remain the user's responsibility.

### Requirements

- Linux desktop session
- Python 3.11+
- Tkinter (on Fedora, install the `python3-tkinter` package if it is not present)

No Cargo build, workspace dependency or AureaOS runtime service is required.

### Run

From the repository root:

```bash
python3 tools/aurea-image/aurea_image.py
```

Choose the Light SVG, Dark SVG, application Desktop Entry ID, display name and output directory. The generated directory can be reviewed and then supplied to the AAIB packaging/installation workflow.

## Italiano

### Scopo

Aurea Image è una piccola applicazione Linux autonoma e facoltativa per preparare bundle Aurea Adaptive Icon Bundle (AAIB). Si trova intenzionalmente fuori dal workspace Cargo e non viene inclusa nella compilazione della ISO AureaOS.

Permette a sviluppatori, manutentori e utenti in possesso dei necessari diritti sulle immagini di preparare un bundle AAIB partendo dalle proprie opere SVG per tema chiaro e scuro. L'adesione AAIB è volontaria per le applicazioni di terze parti.

L'applicazione:
- Importa due master SVG (chiaro e scuro).
- Controlla l'elemento radice SVG, il viewBox canonico 1024 × 1024 e alcuni costrutti SVG non sicuri.
- Crea un bundle normalizzato con `icon.toml`, `light.svg` e `dark.svg`.
- Non modifica le immagini sorgenti né i pacchetti applicativi installati.
- Non sovrascrive un bundle già esistente.

Non rimuove automaticamente gli sfondi, non vettorializza immagini raster, non inventa una variante scura, non ricolora i marchi, non rasterizza, non installa icone nel sistema e non modifica i Desktop Entry. La preparazione delle immagini e la verifica dei diritti restano responsabilità dell'utente.

### Requisiti

- Sessione desktop Linux
- Python 3.11 o successivo
- Tkinter (su Fedora, installare il pacchetto `python3-tkinter` se non disponibile)

Non richiede compilazione Cargo, dipendenze del workspace o servizi runtime AureaOS.

### Avvio

Dalla radice del repository:

```bash
python3 tools/aurea-image/aurea_image.py
```

Selezionare SVG chiaro, SVG scuro, Desktop Entry ID dell'applicazione, nome visualizzato e directory di destinazione. La directory generata può essere revisionata e successivamente passata al flusso di confezionamento/installazione AAIB.
