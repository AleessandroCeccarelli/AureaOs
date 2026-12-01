# Diario di bordo AureaOS

Ultimo aggiornamento: 29 novembre 2026  
Branch di lavoro: `main`  
Base di sistema: Fedora Linux 45, x86_64  
Image factory: KIWI NG

## Stato attuale

AureaOS è una distribuzione Linux con livello desktop proprietario. Il sistema base fornisce kernel, firmware, servizi e pacchetti; l'esperienza desktop e le applicazioni di sistema sono sviluppate dal progetto.

Vincoli tecnici:
- Rust.
- Wayland esclusivo.
- OpenGL ES tramite EGL come percorso grafico esclusivo.
- Smithay come base del compositor.
- Nessun server X11, XWayland, backend OpenGL, GNOME, KDE o Xfce.
- Flatpak e Flathub per le applicazioni di terze parti.
- Architettura modulare e responsabilità separate.

## Cambio della strategia ISO — 29 novembre 2026

È stata adottata Fedora Linux 45 come base di AureaOS Roma 1.0 e KIWI NG come unica image factory iniziale.

La nuova catena è:
1. Descrizione immagine in `tools/iso/fedora/config.xml`.
2. Bootstrap root tree tramite `kiwi-ng system prepare`.
3. Hook `config.sh` per compilare il desktop Rust, generare asset e configurare la sessione.
4. Creazione ISO tramite `kiwi-ng system create`.
5. Validazione della voce El Torito UEFI, SquashFS Live e payload AureaOS.
6. Prova QEMU e prova fisica Ventoy sul Lenovo.

Bootloader: GRUB2. Live initramfs: dracut con modulo `dracut-kiwi-live`. Filesystem Live: SquashFS con overlay. Secure Boot non rientra nella prima verifica di Roma 1.0.

## Implementazione pubblicata

- `tools/iso/fedora/config.xml`: Fedora 45, DNF5, repository firmati, pacchetti runtime/build, KIWI Live, GRUB2 UEFI.
- `tools/iso/fedora/config.sh`: compilazione desktop, HEIF, asset cursore/menu, sessione systemd/PAM, controllo librerie e rimozione degli strumenti di build.
- `tools/build/bootstrap-fedora.sh`: fase KIWI prepare.
- `tools/iso/build-live-iso.sh`: snapshot Git immutabile, workspace persistente, prepare/create separati, ripresa controllata e pubblicazione artefatti.
- `tools/iso/tests/validate-live-image.sh`: controlli strutturali ISO e payload desktop.
- `.github/workflows/iso-build.yml`: build automatica Fedora 45 su GitHub Actions.
- Documentazione aggiornata in italiano e inglese.

## Stato delle verifiche

La prima esecuzione GitHub Actions del 29 novembre ha raggiunto il container Fedora 45 e installato i prerequisiti, ma il build script è terminato prima del bootstrap perché il checkout montato nel container privilegiato non era marcato come directory Git sicura.

Correzione: aggiunto il passaggio `git config --global --add safe.directory "$GITHUB_WORKSPACE"` nel workflow.

La nuova esecuzione è in corso o da verificare. Non sono ancora dichiarati riusciti:
- KIWI prepare;
- compilazione del desktop nel root tree;
- KIWI create;
- validazione ISO;
- boot QEMU/OVMF;
- boot fisico Ventoy sul Lenovo.

## Priorità successive

1. Ottenere la prima ISO Fedora/KIWI completa e strutturalmente validata.
2. Correggere eventuali errori reali del bootstrap o della composizione immagine.
3. Avviare la stessa ISO in QEMU e poi da Ventoy.
4. Solo dopo la prova di boot, completare il blocco puntatore, touchpad, touchscreen, tablet, DRM/KMS ed EGL/OpenGL ES su hardware.
5. Continuare con le rifiniture della UI.

## Regola di consegna

Non dichiarare una build, un test o un boot riuscito senza output verificabile. Conservare workspace, log, checksum e ISO candidate delle esecuzioni fallite.

### Correzioni Fedora 45 emerse dal primo prepare

Il primo tentativo KIWI ha identificato due problemi concreti: i nomi dei pacchetti Wayland runtime erano errati (ora `libwayland-client` e `libwayland-server`) e il backend DNF5 di KIWI passava nomi di plugin legacy non disponibili in Fedora 45. È stato aggiunto uno shim Python locale e limitato al processo che rimuove soltanto quell'argomento obsoleto. È stata inoltre disattivata la verifica delle firme dei metadati repository, mantenendo la verifica delle firme dei pacchetti RPM.


### Primo avanzamento reale della build Fedora 45

La build successiva ha superato la risoluzione pacchetti e l'installazione del root tree KIWI, arrivando alla compilazione Rust del desktop nativo. La compilazione si è fermata per un riferimento errato alla variabile `_format` nel ramo AVIF del decoder. La correzione è stata pubblicata; il nuovo run deve verificare compilazione, completamento prepare/create e validazione strutturale ISO.
