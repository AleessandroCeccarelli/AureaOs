<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# AureaOS ISO Factory

**Stato documentale:** la procedura descrive il flusso di produzione KIWI NG per Fedora 45. I riferimenti CI del 4 dicembre sono snapshot storici. Il desktop è stato osservato in esecuzione su Lenovo il 7–8 dicembre 2026, ma la documentazione disponibile non associa quella sessione a una ISO corrente identificata da checksum né dimostra una nuova build KIWI e validazione strutturale. Non confondere l'osservazione del desktop con l'accettazione dell'artefatto di rilascio.
**Ultima revisione dello stato:** 10 dicembre 2026  
**Repository:** `AleessandroCeccarelli/AureaOs`  
**Ramo di lavoro unico:** `main`. Tutto lo sviluppo, la documentazione, le correzioni e la preparazione delle release avvengono direttamente su questo ramo. Non creare o utilizzare branch alternativi.  
**Piattaforma prevista:** Fedora Linux 45, x86_64

Questo documento descrive la procedura operativa per trasformare uno snapshot pulito e committato di AureaOS in una ISO Live. La fonte di verità della composizione è `tools/iso/fedora/config.xml`; architettura e pacchetti sono descritti in [Base Fedora](../architecture/FEDORA-BASE.md).

## 1. Architettura scelta

- Fedora Linux 45 Stable e DNF5.
- KIWI NG come generatore delle immagini.
- KIWI `system prepare` per creare e configurare il root tree.
- KIWI `system create` per generare la ISO Live.
- dracut con `dracut-kiwi-live` e percorso Live KIWI `flags="overlay"`.
- SquashFS per il filesystem Live in sola lettura.
- GRUB2 generato da KIWI nel layout UEFI standard (`firmware="efi"`; Secure Boot disabilitato per Roma 1.0), con `gfxterm`, modalità video preferita dal firmware e risoluzioni di ripiego.
- Nessuna UKI personalizzata, nessuna EFI image dimensionata manualmente, nessun catalogo El Torito scritto a mano e nessuna fase separata di mastering ISO.
- Identità della shell: `config.sh` scrive `/etc/hostname` (`aureaos`) e `/etc/profile.d/aurea-prompt.sh` (prompt interattivo di bash `[utente@AureaOS cartella]$`, più i marcatori OSC 133 usati da Aurea Terminal per la navigazione tra prompt e le notifiche di comando lungo). `validate-live-image.sh` verifica entrambi. Sono modifiche di sorgente e validatore; non è stata prodotta né avviata un'immagine ricostruita che le confermi.

L'ambiente di build e la destinazione sono entrambi Fedora Linux 45 x86_64. Il coordinatore ISO rifiuta un host con una release differente. Nell'immagine destinazione non viene installato un desktop environment: la sessione grafica è AureaOS.

## 2. Dipendenze dell'ambiente Fedora

Se `kiwi-ng` non è disponibile, lo script installa i pacchetti ufficiali:

```bash
sudo dnf install kiwi-cli kiwi-systemdeps kiwi-systemdeps-iso-media \
  kiwi-systemdeps-bootloaders distribution-gpg-keys xorriso squashfs-tools mtools dracut
```

Servono spazio libero sufficiente per il root tree Fedora, la compilazione Cargo e la SquashFS/ISO finale. Il workspace deve restare fuori dal repository Git.

## 3. Generazione della ISO

Per una build, partire da un checkout pulito e committato su `main`. Se il checkout non è già su `main`, interrompere la procedura: non cambiare ramo e non trasferire modifiche tramite merge o cherry-pick:

```bash
test "$(git branch --show-current)" = "main" || { echo "AureaOS deve essere compilato esclusivamente da main" >&2; exit 1; }
git status --short --branch
git pull --ff-only origin main
git status --short --branch
git rev-parse HEAD

bash tools/iso/build-live-iso.sh
```

La procedura rifiuta modifiche locali o file non tracciati. Crea uno snapshot immutabile del commit esatto, prepara una descrizione KIWI temporanea, crea il root tree Fedora, compila il desktop AureaOS, genera la ISO Live e ne verifica il contenuto.

Directory di output predefinita: `~/Documenti`.

Dopo una build riuscita vengono pubblicati:

- `AureaOS-<build-id>.iso` — candidata immutabile.
- `AureaOS-<build-id>.iso.sha256` — checksum della candidata.
- `AureaOS-<build-id>.manifest.json` — metadati di sorgente e validazione.
- `AureaOS.iso` — alias stabile.
- `AureaOS.iso.sha256` — checksum dell'alias stabile.

## 4. Fasi prepare e create

Il coordinatore separa deliberatamente le due fasi KIWI:

1. `tools/build/bootstrap-fedora.sh` esegue `kiwi-ng system prepare`.
2. L'hook KIWI `config.sh` compila e installa il desktop Rust AureaOS, genera i cursori e le risorse del menu contestuale, configura la sessione systemd/PAM e rimuove gli strumenti di compilazione.
3. Dopo la creazione del marker di prepare completato, `kiwi-ng system create` genera la ISO.

Se fallisce la fase prepare, il workspace viene conservato ma il root tree non può essere riutilizzato come valido. Per un nuovo tentativo scegliere un nuovo `BUILD_ROOT`.

Se prepare è terminato correttamente e fallisce soltanto create, si può riutilizzare il root preparato:

```bash
RESUME=1 bash tools/iso/build-live-iso.sh
```

La ripresa controlla il commit esatto e il marker di prepare riuscito. Ogni tentativo create usa una directory risultati distinta, così log e artefatti parziali precedenti restano disponibili.

## 5. Validazione automatica

Il validatore di produzione è `tools/iso/validate-live-image.sh`; il coordinatore ISO lo esegue dopo KIWI `system create` e prima di pubblicare la candidata o l'alias stabile. È uno strumento di integrità dell'immagine, non una suite di test del codice.

Il validatore controlla:

- L'immagine FAT UEFI estratta dal catalogo El Torito e `EFI/BOOT/BOOTX64.EFI`.
- La catena EFI `/EFI/BOOT/grub.cfg` verso il menu GRUB generato.
- `/boot/grub2/grub.cfg`, terminale grafico e modalità video configurate.
- La riga di comando del kernel, inclusa la console fisica `tty0` e i parametri KIWI Live.
- L'etichetta ISO rispetto a `root=live:CDLABEL=CDROM`.
- I file kernel/initramfs reali, inclusa la presenza del modulo dracut `kiwi-live`. Il validatore non presume percorsi interni esatti degli script che non siano stati verificati nell'initramfs generato da Fedora 45.
- Entry El Torito per UEFI.
- Payload SquashFS Live generato da KIWI.
- Eseguibile desktop e launcher di sessione AureaOS.
- Unit systemd della sessione AureaOS.
- Metadati dei temi cursore chiaro e scuro.
- Identità prodotto AureaOS e compatibilità Fedora.

Se un controllo fallisce, l'alias stabile `AureaOS.iso` non viene pubblicato.

## 6. Identità prodotto e risorse desktop

L'hook KIWI `config.sh` installa il desktop nativo e i temi Xcursor chiaro/scuro generati. Lo sfondo predefinito AureaOS è incorporato nel binario del compositor in fase di compilazione da `Aurea-Design/resources/wallpapers/aureaos-blue-flow.jpg`: non richiede una copia separata a runtime. L'hook scrive `/usr/lib/os-release` con `ID=aureaos`, `ID_LIKE=fedora` e il nome visualizzato AureaOS Roma 1.0. L'immagine si identifica quindi come AureaOS mantenendo la compatibilità con Fedora tramite `ID_LIKE`.

## 7. Prove di avvio obbligatorie

La validazione strutturale è soltanto il primo livello. Prima di dichiarare avviabile la ISO:

1. Verificare il checksum della candidata.
2. Scrivere quella precisa ISO direttamente su una chiavetta con Fedora Media Writer.
3. Avviarla sul Lenovo in modalità UEFI; non usare Ventoy per la prova primaria di accettazione.
4. Nel menu GRUB premere `c`, eseguire `videoinfo` e annotare le modalità esposte dal firmware. Verificare che il menu usi la migliore modalità disponibile a schermo intero.
5. Se la voce normale si blocca, provare la voce failsafe generata da KIWI soltanto come avvio diagnostico da console. KIWI aggiunge `nomodeset` e il runlevel `3`: disabilita il normale modesetting del kernel e avvia in modalità testuale. **Non** equivale alla modalità grafica di compatibilità di Fedora e non dimostra che il desktop AureaOS possa funzionare senza il percorso DRM/GBM/EGL nativo. Annotare se kernel e filesystem Live arrivano alla console di recupero.
6. Se l'avvio Live si blocca ancora, modificare la riga del kernel per un solo avvio diagnostico e aggiungere `rd.shell rd.debug rd.kiwi.debug=1 log_buf_len=1M`. Salvare `/run/initramfs/rdsosreport.txt`, `/run/initramfs/init.log`, `/run/initramfs/log/boot.kiwi`, `journalctl -b`, `dmesg` e `/proc/cmdline`.
7. Verificare che appaia il desktop AureaOS e registrare il risultato completo.
8. Proseguire con i test di puntatore/input, DRM/KMS, EGL/GLES e hardware.
9. Provare Ventoy separatamente, soltanto come ulteriore verifica di compatibilità.

Una build KIWI riuscita o un report strutturale positivo non dimostrano il boot fisico.

## 8. Conservazione delle prove

- Conservare workspace e log delle build fallite.
- Conservare ISO candidate e manifest precedenti.
- Non sovrascrivere una candidata con lo stesso build ID.
- Non eliminare o pulire workspace senza richiesta esplicita.
- Registrare commit sorgente esatto e versione degli strumenti per ogni candidata.
- Lavorare esclusivamente su `main`. Se il checkout non è su `main`, interrompere e segnalare; non creare o utilizzare branch alternativi.

## 9. Stato attuale

La descrizione KIWI Fedora 45, il bootstrap del root tree, l'hook di integrazione desktop, il coordinatore ISO e il validatore strutturale sono pubblicati. La CI sorgente più recente, run `47328768897`, ha superato tutti e quattro i job sul commit `9c71839c4fd82d2fac84e8f2348053c8d2be449b`. Il controllo aggiuntivo sul getty tty2 e la correzione ShellCheck sono nel commit `1dfb8c700addd4fecfef518c03973146d32f5c8f`, verificato nel run `47344433370`. Questi risultati non equivalgono a una build ISO. Il workflow `.github/workflows/iso-build.yml` è manuale e riservato a build diagnostiche remote; la produzione della ISO resta nativa sulla workstation Fedora 45 e salva gli artefatti in `~/Documenti`. Non risulta ancora una nuova esecuzione KIWI sul codice corrente: prepare, create e validazione strutturale restano da eseguire. Una prova diretta con Fedora Media Writer del 29 novembre 2026 aveva superato la fase iniziale del bootloader, ma si era bloccata con messaggi di avvio ripetuti; inoltre GRUB2 appariva ridotto e non a schermo intero. Un precedente tentativo con Ventoy aveva mostrato un errore initramfs distinto relativo a `/scripts/live`. Le modifiche attuali alla modalità video di GRUB e alla console fisica non sono ancora state verificate con una nuova ISO. Restano obbligatori una build KIWI riuscita, la validazione strutturale e l'avvio fisico diretto sul Lenovo.

### Compatibilità Fedora 45

Il coordinatore passa `tools/iso/kiwi-compat` come `PYTHONPATH` a KIWI. Il file `sitecustomize.py` rimuove dal vettore argomenti DNF5 di KIWI il selettore obsoleto `--disable-plugin=priorities,versionlock`. Fedora 45 DNF5 non fornisce questi nomi di plugin legacy e rifiuta la disattivazione di plugin inesistenti. La correzione è limitata al processo, non modifica il pacchetto KIWI installato e diventa un'operazione nulla quando upstream rimuoverà l'argomento.

I repository Fedora via metalink mantengono attiva la verifica delle firme RPM. La verifica della firma dei metadati repository non è attivata perché gli endpoint metalink selezionati non pubblicano file `repomd.xml.asc` firmati.
