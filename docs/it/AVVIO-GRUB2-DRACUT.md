<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# Architettura di avvio GRUB2 e dracut Live

## Percorso di avvio scelto

AureaOS Roma 1.0 utilizza KIWI NG per generare una ISO Live ibrida con GRUB2 e il modulo Live dracut di KIWI NG.

La catena di avvio è:

1. Il firmware UEFI x86_64 avvia l'applicazione GRUB2 EFI generata da KIWI NG.
2. GRUB2 carica il kernel Fedora e il relativo initramfs.
3. Il modulo Live KIWI di dracut individua il supporto Live e monta il root SquashFS compresso.
4. Il livello overlay fornisce un ambiente scrivibile durante la sessione Live.
5. systemd avvia il servizio della sessione desktop nativa AureaOS su tty1.

La descrizione immagine imposta `firmware="efi"` (UEFI standard senza Secure Boot), `flags="overlay"`, `filesystem="squashfs"` e il bootloader GRUB2. Secure Boot è esplicitamente fuori dall’ambito di accettazione di Roma 1.0: non selezionare `firmware="uefi"` di KIWI, che richiede il layout Secure Boot. KIWI NG gestisce installazione del bootloader EFI, immagine di avvio UEFI, catalogo El Torito e creazione ISO. Il supporto Legacy BIOS/CSM non è un obiettivo di Roma 1.0.

## Perché sostituisce il generatore di boot personalizzato

Il precedente percorso assemblava manualmente filesystem Live, immagine EFI, installazione systemd-boot, generazione UKI e mastering xorriso. Questo duplicava responsabilità già implementate da un image builder di distribuzione e introduceva assunzioni personalizzate sulla geometria delle partizioni, sul formato initramfs e sulla ricerca della ISO.

Il nuovo percorso affida queste responsabilità a KIWI NG e dracut. AureaOS descrive l'immagine desiderata e fornisce soltanto l'hook di integrazione del desktop.

## Secure Boot e firmware

Secure Boot non rientra nell'obiettivo di validazione iniziale di Roma 1.0. Il primo obiettivo è l'avvio UEFI x86_64 con GRUB2 generato. Firma Secure Boot e registrazione delle chiavi richiedono una fase di progettazione e verifica separata.

La configurazione GRUB2 usa `gfxterm`, tastiera e una lista di modalità video che inizia da `auto` (modalità preferita dal firmware), seguita da risoluzioni UEFI comuni di ripiego.

## Verifiche obbligatorie

- Estrarre e leggere l’immagine FAT UEFI effettiva del catalogo El Torito, inclusi `EFI/BOOT/BOOTX64.EFI` e la configurazione di avvio iniziale.
- Ispezionare `/boot/grub2/grub.cfg`, la riga di comando del kernel, i file kernel/initramfs e verificare che l’initramfs contenga `kiwi-live`.
- Verificare che l’etichetta ISO coincida con `root=live:CDLABEL=CDROM`.
- Ispezionare il catalogo El Torito e confermare la voce UEFI; Legacy BIOS/CSM non è supportato nella prima release.
- Verificare che il payload Live SquashFS sia presente e non vuoto.
- Avviare la candidata esatta in QEMU/OVMF.
- Scrivere la stessa candidata, verificata tramite checksum, su USB con Fedora Media Writer e avviarla direttamente in UEFI sull'hardware fisico. Ventoy resta una prova di compatibilità aggiuntiva, non il percorso di accettazione primario.
- Verificare che systemd avvii il servizio desktop AureaOS e che la sessione grafica sia visibile.

Il validatore strutturale deve ispezionare l’immagine FAT EFI, il menu GRUB generato, la riga di comando del kernel, l’etichetta ISO e l’initramfs KIWI Live, non soltanto il catalogo El Torito e il payload SquashFS. Una ISO strutturalmente valida non è considerata verificata al boot finché non è stata avviata con successo sull’hardware fisico di destinazione.

## Riferimenti

- KIWI NG Live ISO: https://osinside.github.io/kiwi/example_use_cases/build_live_iso.html
- Schema bootloader KIWI NG: https://osinside.github.io/kiwi/image_description/elements.html
- Script e configurazione root tree KIWI NG: https://osinside.github.io/kiwi/building_images/scripts.html
- Modulo Live dracut KIWI per Fedora 45: https://packages.fedoraproject.org/pkgs/kiwi/dracut-kiwi-live/fedora-45.html
