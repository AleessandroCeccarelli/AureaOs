<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# Architettura della piattaforma desktop AureaOS

- Stato: direzione architetturale approvata; implementazione e certificazione hardware in corso.
- Base: Fedora Linux 45, x86_64.
- Codice AureaOS: Rust.
- Desktop: Wayland esclusivamente.
- Architettura operativa e servizi: AURORA.
- Rendering nativo: OpenGL ES 2 tramite EGL, con l'implementazione grafica Fedora/Mesa.
- Rendering: OpenGL ES 2 tramite EGL è l'unico percorso grafico e di presentazione. Non è previsto un fallback Pixman o un altro renderer software; l'hardware senza un percorso GLES2/EGL + DRM/KMS funzionante non è supportato da Roma 1.0.
- Il percorso GLES2/EGL è la scelta grafica del progetto; lo stato effettivo è determinato dal codice e dalle verifiche registrate.
- Nessuna dipendenza da GNOME, KDE Plasma, Xfce o altri ambienti desktop.
- Nessun X11 o XWayland.
- Nessuna dipendenza da compositor, shell, toolkit o servizi di sessione appartenenti ad altri ambienti desktop.

## 1. Confine del prodotto

AureaOS è una distribuzione Linux basata su Fedora con un ambiente desktop originale. Fedora è la piattaforma del sistema operativo; AureaOS è l'esperienza desktop e applicativa costruita sopra di essa.

Fedora/Linux si occupa di kernel, driver, firmware, rilevamento hardware, DRM/KMS, Mesa, EGL/GLES, input, sessioni, servizi e aggiornamenti. AureaOS decide cosa mostrare, come si comporta il desktop, come rispondono i controlli, come sono disposte finestre e pannelli e quali funzioni offrire.

Il compositor deve comporre le superfici Wayland e presentare i fotogrammi, ma deve usare lo stack grafico Linux e le astrazioni mantenute. Non deve riscrivere driver, firmware, Mesa, gestione dispositivi o infrastruttura di sessione.

L'analogia del decoder è il criterio guida: il desktop deve adattare la propria interfaccia alle capacità esposte dalla piattaforma senza conoscere l'elettronica interna di ogni monitor o computer.

## 2. Fedora e repository

L'immagine AureaOS usa esclusivamente i repository ufficiali Fedora 45 e updates. RPM Fusion, COPR, Flathub e altri repository/remoti di terze parti non sono abilitati nell'immagine Live corrente. Driver proprietari e codec non vengono aggiunti implicitamente: ogni eventuale fonte futura richiede una decisione esplicita su hardware, licenze, sicurezza e ridistribuzione. Lo script `tools/iso/fedora/config.sh` aggiorna i metadati dei repository Fedora e verifica i pacchetti runtime richiesti.

## 3. Implementazione AureaOS

Tutto il codice desktop, shell, interfaccia grafica, controlli e applicazioni di sistema sviluppati da AureaOS è scritto in Rust, salvo eccezioni tecniche circoscritte, motivate e documentate.

Questo non significa riscrivere in Rust il kernel o ogni libreria di sistema. AureaOS riutilizza componenti Fedora consolidati, tra cui Mesa, EGL/GLES, PipeWire, systemd, NetworkManager, libinput, libseat e le API Linux.

Non sono ammesse dipendenze runtime da GNOME Shell, Mutter, libadwaita, KDE Plasma, KWin, KDE Frameworks, Xfce o altri framework specifici di ambienti desktop. Sono ammesse crate Rust generiche e librerie Linux di sistema che non introducano un ambiente desktop come dipendenza.

AureaOS Human Interfaces deve fornire il linguaggio visivo e la libreria condivisa di controlli nativi Rust. Il toolkit non va dichiarato completo finché layout, testo, input, accessibilità e rendering non sono realmente implementati.

## 4. Responsabilità dei livelli

### Fedora/Linux

Possiede kernel, driver, firmware, discovery hardware, DRM/KMS, Mesa, EGL/GLES, libinput, udev, libseat/logind, systemd, D-Bus e i servizi di sistema. AureaOS interroga le capacità tramite API supportate e non crea sistemi paralleli.

### Architettura operativa AURORA

È il framework Rust per l'integrazione Wayland e dei backend compositor Linux. Va riutilizzato per protocolli, superfici, input, sessione, udev, DRM/KMS e GBM nei limiti delle API della versione fissata. Se manca una singola operazione, si crea un adattatore minimo e isolato, non un backend duplicato.

### AureaOS Compositor

Possiede protocolli Wayland, superfici, finestre, focus, workspace, politica input, puntatore, composizione della scena, scheduling dei fotogrammi e integrazione OpenGL ES/EGL. Non possiede driver GPU, firmware, driver input, gestione generale dispositivi, servizi di sistema o una seconda implementazione DRM/GBM.

### AureaOS Shell e Human Interfaces

La shell possiede desktop, dock, launcher, pannelli, Quick Settings, notifiche, menu, preferenze e controlli accessibilità. Human Interfaces fornisce controlli Rust riutilizzabili, layout, temi, tipografia e semantica accessibile condivisa tra shell e applicazioni.

## 5. Grafica OpenGL ES ed EGL

Il renderer del compositor AureaOS è OpenGL ES 2 tramite EGL, usando l'implementazione Fedora/Mesa. È il percorso grafico scelto per ridurre la complessità e perseguire un'ampia compatibilità hardware. Il desktop resta esclusivamente Wayland: OpenGL ES non comporta X11 o XWayland.

Non è previsto alcun renderer software Pixman o fallback CPU. Se manca un percorso funzionante GLES2/EGL + GBM + DRM/KMS, il sistema deve segnalare l'errore e non cambiare renderer.

Il percorso GLES2/EGL è attivo e non va rimosso né sostituito. Le integrazioni DRM/KMS, GBM e DMA-BUF vanno mantenute dove necessarie al percorso di presentazione effettivamente supportato dalla piattaforma Linux.

DMA-BUF, modifier, direct scanout e sincronizzazione esplicita sono ottimizzazioni facoltative, mai prerequisiti per il primo desktop visibile. Non si duplicano gestione GPU, DRM, GBM, input o sessione già disponibili tramite le interfacce della piattaforma Linux.

## 6. Obiettivo hardware

AureaOS vuole supportare una gamma ampia di computer x86-64, inclusi sistemi di circa quindici anni fa. È un obiettivo di compatibilità, non una garanzia di accelerazione OpenGL ES per ogni GPU di quell'epoca.

Il supporto dipende da CPU, RAM, kernel Fedora, firmware, driver mantenuto, capacità EGL/GLES, formati buffer e presentazione DRM/KMS, display e input. Le macchine vanno classificate come accelerate, accelerate legacy oppure non supportate in base al percorso GLES2/EGL effettivamente disponibile e alle prestazioni misurate. Non è previsto un percorso software alternativo. Nessun computer è certificato solo in base all'anno o al nome della GPU.

Il supporto hardware dipende dalle capacità EGL/GLES, dai formati buffer e dalla presentazione DRM/KMS effettivamente disponibili. L'anno del computer o il nome della GPU non bastano per certificarlo.

La qualità grafica si adatta alle capacità: riduzione di blur, ombre, animazioni e carico dei fotogrammi quando necessario. Leggibilità, focus, accessibilità e correttezza dell'interazione non devono essere sacrificati.

## 7. Input e display

Linux e libinput forniscono discovery e gli eventi normalizzati. AureaOS decide comportamento desktop, temi cursore, posizione iniziale, effetto ingrandimento, menu contestuale, gesti e preferenze.

Il sistema fornisce modalità video, informazioni disponibili su dimensioni e scala ed eventi hotplug. AureaOS decide layout logico, scala dell'interfaccia e disposizione delle finestre. Mouse, touchpad, tastiera, touchscreen e tavoletta devono poter coesistere.

## 8. Ordine di sviluppo

1. Stabilizzare e completare la catena di avvio/sessione e verificare il percorso compositor GLES2/EGL.
2. Completare il comportamento di input, mouse, touchpad, touchscreen, tablet, gesti e menu contestuale.
3. Rifinire Launcher e completare Dock, pannelli e notifiche.
4. Completare gestione finestre, workspace e tiling.
5. Integrare impostazioni e controlli desktop condivisi.
6. Completare le applicazioni e i servizi secondo le priorità del catalogo prodotto.
7. Eseguire la verifica raggruppata di build, immagine, avvio e hardware prima della qualificazione di rilascio.

Non espandere HDR, multi-GPU, interop GPU avanzata o effetti opzionali prima che il desktop di base sia visibile e affidabile.

## Documenti collegati

- [Base Fedora](../architecture/FEDORA-BASE.md)
- [Requisiti hardware](../architecture/HARDWARE-REQUIREMENTS.md)
- [Roadmap](../../ROADMAP.md)
- [Catalogo applicazioni e componenti](../product/APPLICATION-CATALOG.md)
