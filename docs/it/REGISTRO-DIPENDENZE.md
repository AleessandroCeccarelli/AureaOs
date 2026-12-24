<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# Registro delle dipendenze AureaOS

## Scopo e autorità

Questo registro è la fonte ingegneristica per librerie, pacchetti di sistema, crate Rust, strumenti e servizi runtime usati o valutati da AureaOS.

**Fedora Linux 45, x86_64, è sia la piattaforma di destinazione sia l'ambiente di build previsto per Roma 1.0.** Il desktop sviluppato da AureaOS resta Rust e Wayland-only, con AURORA come architettura operativa dei servizi e OpenGL ES 2 tramite EGL come percorso di rendering e presentazione; non è previsto un fallback software. Non sono previsti server X11, XWayland, GNOME, KDE o Xfce.

Il registro distingue una scelta architetturale da un pacchetto effettivamente risolto, compilato, installato o testato. I valori non noti sono indicati come **Non verificato**.

## Identità del prodotto e marchi Fedora

| Scopo | Pacchetto Fedora 45 | Stato / regola |
|---|---|---|
| Base dei file di release | `generic-release` | Selezionato nel bootstrap e nel profilo KIWI come alternativa rispettosa dei marchi a `fedora-release`; l'hook applica poi l'identità AureaOS |
| Provider dei loghi generici | `generic-logos` | Selezionato esplicitamente nel profilo immagine per soddisfare le dipendenze generiche `system-logos` senza installare il provider con marchio Fedora; il tema Plymouth AureaOS fornisce la grafica di avvio visibile |
| Pacchetto release con marchio Fedora | `fedora-release` | Non deve essere installato nell'immagine AureaOS con marchio proprio |
| Loghi e note di rilascio Fedora | `fedora-logos`, `fedora-release-notes` | Non devono essere installati o ridistribuiti nell'immagine AureaOS; si usano risorse e documentazione proprietarie |
| Repository e chiavi Fedora | `fedora-repos`, `fedora-gpg-keys` | Mantenuti solo per scaricare pacchetti Fedora e verificarne le firme; nessun branding grafico Fedora |

AureaOS usa nome, grafica e identità di release propri. Non viene presentata come Fedora Spin ufficiale né come Fedora Remix. Riferimenti: https://fedoraproject.org/wiki/Remix e https://fedoraproject.org/wiki/Legal:Secondary_trademark_usage_guidelines.

## Dipendenze della ISO Factory

| Scopo | Pacchetto Fedora 45 | Stato |
|---|---|---|
| Image builder | `kiwi-cli` | Disponibile nei repository Fedora 45. In questo registro non è documentato un artefatto KIWI associato al commit sorgente e al checksum correnti; vedere i gate probatori della ISO Factory. |
| Modulo Live initramfs | `dracut-kiwi-live` | Disponibile nei repository Fedora 45. Il desktop è stato osservato su Lenovo il 7–8 dicembre, ma non sono stati registrati checksum ISO e commit sorgente esatti; l'accettazione di una candidata corrente resta da dimostrare. |
| Creazione ISO | `xorriso` | Dipendenza host prevista |
| Verifica SquashFS | `squashfs-tools` | Dipendenza host prevista |
| Chiavi di firma Fedora | `distribution-gpg-keys` | Dipendenza richiesta dalla descrizione di build immagine |

Fonti:
- https://packages.fedoraproject.org/pkgs/kiwi/kiwi-cli/fedora-45.html
- https://packages.fedoraproject.org/pkgs/kiwi/dracut-kiwi-live/fedora-45.html

## Dipendenze desktop native

| Scopo | Pacchetto Fedora | Ambito | Stato |
|---|---|---|---|
| Compilatore Rust | `rust` | Build | Selezionato; versione NEVRA da registrare al primo build |
| Cargo | `cargo` | Build | Selezionato; versione NEVRA da registrare al primo build |
| Toolchain C | `gcc`, `make`, `pkgconf-pkg-config` | Build | Selezionati |
| Wayland runtime | `libwayland-client`, `libwayland-server` | Runtime | Pacchetti Fedora 45 confermati |
| Wayland sviluppo | `wayland-devel`, `wayland-protocols-devel` | Build | Selezionati; risoluzione pacchetti da verificare |
| Input | `libinput`, `libinput-devel` | Runtime / build | Selezionati |
| Seat | `libseat`, `libseat-devel` | Runtime / build | Disponibile Fedora 45; versione osservata 0.9.3-2.fc45 |
| DRM | `libdrm`, `libdrm-devel` | Runtime / build | Selezionati |
| GBM | `mesa-libgbm`, `mesa-libgbm-devel` | Runtime / build | Selezionati |
| XKB | `libxkbcommon`, `libxkbcommon-devel` | Runtime / build | Selezionati |
| systemd/PAM | `systemd`, `systemd-pam`, `systemd-devel` | Runtime / build | Modulo PAM Fedora 45 disponibile in `/usr/lib64/security/pam_systemd.so` |
| HEIF/AVIF | `libheif`, `libheif-devel` | Runtime / build | Fedora 45 updates: libheif 1.23.7; build nativa ancora da eseguire |
| TurboJPEG | `turbojpeg`, `turbojpeg-devel` | Runtime / build | Fedora 45: versione osservata 3.1.4.1-2.fc45; probe ABI CI riuscita |
| Generazione cursori | `librsvg2-tools`, `xcursorgen` | Build | Disponibili Fedora 45; rimossi dall'immagine finale |
| Helper asset | `python3` | Build | Usa libreria standard |

Fonti:
- https://packages.fedoraproject.org/pkgs/seatd/libseat/fedora-45.html
- https://packages.fedoraproject.org/pkgs/systemd/systemd-pam/fedora-45.html
- https://packages.fedoraproject.org/pkgs/libheif/libheif/fedora-45-updates.html
- https://packages.fedoraproject.org/pkgs/libjpeg-turbo/turbojpeg/fedora-45.html
- https://packages.fedoraproject.org/pkgs/libjpeg-turbo/turbojpeg-devel/fedora-45.html
- https://packages.fedoraproject.org/pkgs/librsvg2/librsvg2-tools/fedora-45.html
- https://packages.fedoraproject.org/pkgs/xcursorgen/xcursorgen/fedora-45.html

## Decisione HEIF / AVIF

Il decoder selezionato è `libheif`, tramite `libheif-rs 3.0.0`. Il profilo KIWI include `libheif` e `libheif-devel`, e la compilazione desktop abilita la feature Rust `heif`.

Fedora 45 distribuisce i moduli decoder libheif nel pacchetto runtime sotto `/usr/lib64/libheif/`; il profilo iniziale non richiede un pacchetto separato per ogni codec. Il pacchetto di sviluppo viene rimosso dopo la compilazione, mentre runtime e plugin restano.

La decodifica deve rifiutare sequenze e contenitori multi-immagine, applicare limiti input/pixel/memoria, validare stride e dimensioni con aritmetica controllata e restituire RGBA8 posseduto. La feature è selezionata nel profilo. Un'immagine Fedora KIWI Live è stata generata e il desktop è stato osservato sul Lenovo il 7–8 dicembre 2026, ma le informazioni disponibili non identificano checksum e commit dell'immagine né dimostrano la decodifica AVIF su quell'artefatto. La verifica runtime AVIF sull'immagine finale resta quindi aperta.

## Decisione TurboJPEG

Il target usa `turbojpeg` per runtime e `turbojpeg-devel` per compilazione. Fedora 45 metadata conferma la libreria `libturbojpeg.so.0` e la capability `pkgconfig(libturbojpeg)`. La workflow ABI su container Fedora 45 ha compilato il probe C, verificato il linking e decodificato lo sfondo del progetto. Questo prova soltanto il probe e il file JPEG testato, non l'intero adapter Rust.

## Regole di approvazione e validazione

- La disponibilità di un pacchetto non dimostra che il linking Rust o il caricamento runtime funzionino.
- Ogni dipendenza nativa deve essere verificata nei repository Fedora 45 usati dalla KIWI image.
- Registrare le versioni NEVRA esatte nel manifest dopo una build reale.
- Verificare le librerie runtime con `ldd` dentro il root tree preparato.
- Non installare server X o desktop environment per generare cursori. `xcursorgen` è uno strumento build-time; Xcursor è un formato di asset.
- Se un pacchetto non è disponibile nei repository Fedora 45 ufficiali, fermarsi e rivedere la selezione prima di aggiungere repository di terze parti.
