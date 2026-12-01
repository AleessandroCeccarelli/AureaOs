<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# Architettura della piattaforma desktop AureaOS

- Stato: direzione architetturale approvata; implementazione e certificazione hardware in corso.
- Base: Fedora Linux 45, x86_64.
- Codice AureaOS: Rust.
- Desktop: Wayland esclusivamente.
- Framework compositor: Smithay.
- Rendering nativo: OpenGL ES 2 tramite EGL, con il renderer GL mantenuto da Smithay.
- Rendering: Smithay GLES2/EGL come unico percorso grafico e di presentazione. Non è previsto un fallback Pixman o un altro renderer software; l'hardware senza un percorso GLES2/EGL + DRM/KMS funzionante non è supportato da Roma 1.0.
- OpenGL ES: non è un requisito del desktop; l'implementazione OpenGL ES esistente è transitoria e sarà ritirata dopo l'integrazione GLES.
- Nessuna dipendenza da GNOME, KDE Plasma, Xfce o altri ambienti desktop.
- Nessun X11 o XWayland.
- Nessuna dipendenza da compositor, shell, toolkit o servizi di sessione appartenenti ad altri ambienti desktop.

## 1. Confine del prodotto

AureaOS è una distribuzione Linux basata su Fedora con un ambiente desktop originale. Fedora è la piattaforma del sistema operativo; AureaOS è l'esperienza desktop e applicativa costruita sopra di essa.

Fedora/Linux si occupa di kernel, driver, firmware, rilevamento hardware, DRM/KMS, Mesa, EGL/GLES, input, sessioni, servizi e aggiornamenti. AureaOS decide cosa mostrare, come si comporta il desktop, come rispondono i controlli, come sono disposte finestre e pannelli e quali funzioni offrire.

Il compositor deve comporre le superfici Wayland e presentare i fotogrammi, ma deve usare lo stack grafico Linux e le astrazioni mantenute. Non deve riscrivere driver, firmware, Mesa, gestione dispositivi o infrastruttura di sessione.

L'analogia del decoder è il criterio guida: il desktop deve adattare la propria interfaccia alle capacità esposte dalla piattaforma senza conoscere l'elettronica interna di ogni monitor o computer.

## 2. Fedora e repository

L'immagine AureaOS abilita i repository ufficiali Fedora e RPM Fusion Free e Nonfree. RPM Fusion amplia la disponibilità di pacchetti, ma non comporta l'installazione automatica di tutto il catalogo.

I driver proprietari e i codec vengono selezionati singolarmente in base all'hardware, alla compatibilità con kernel e driver, alle licenze, alla sicurezza e alle condizioni di ridistribuzione. I repository testing, COPR e fonti arbitrarie non vengono abilitati per impostazione predefinita.

Lo script tools/iso/fedora/config.sh abilita RPM Fusion nel root dell'immagine, aggiorna i metadati DNF5 e verifica che entrambi i repository siano attivi. Non modifica i repository del computer di sviluppo.

## 3. Implementazione AureaOS

Tutto il codice desktop, shell, interfaccia grafica, controlli e applicazioni di sistema sviluppati da AureaOS è scritto in Rust, salvo eccezioni tecniche circoscritte, motivate e documentate.

Questo non significa riscrivere in Rust il kernel o ogni libreria di sistema. AureaOS riutilizza componenti Fedora consolidati, tra cui Mesa, EGL/GLES, PipeWire, systemd, NetworkManager, libinput, libseat e le API Linux.

Non sono ammesse dipendenze runtime da GNOME Shell, Mutter, libadwaita, KDE Plasma, KWin, KDE Frameworks, Xfce o altri framework specifici di ambienti desktop. Sono ammesse crate Rust generiche e librerie Linux di sistema che non introducano un ambiente desktop come dipendenza.

AureaOS Human Interfaces deve fornire il linguaggio visivo e la libreria condivisa di controlli nativi Rust. Il toolkit non va dichiarato completo finché layout, testo, input, accessibilità e rendering non sono realmente implementati.

## 4. Responsabilità dei livelli

### Fedora/Linux

Possiede kernel, driver, firmware, discovery hardware, DRM/KMS, Mesa, EGL/GLES, libinput, udev, libseat/logind, systemd, D-Bus e i servizi di sistema. AureaOS interroga le capacità tramite API supportate e non crea sistemi paralleli.

### Smithay

È il framework Rust per l'integrazione Wayland e dei backend compositor Linux. Va riutilizzato per protocolli, superfici, input, sessione, udev, DRM/KMS e GBM nei limiti delle API della versione fissata. Se manca una singola operazione, si crea un adattatore minimo e isolato, non un backend duplicato.

### AureaOS Compositor

Possiede protocolli Wayland, superfici, finestre, focus, workspace, politica input, puntatore, composizione della scena, scheduling dei fotogrammi e integrazione OpenGL ES/EGL. Non possiede driver GPU, firmware, driver input, gestione generale dispositivi, servizi di sistema o una seconda implementazione DRM/GBM.

### AureaOS Shell e Human Interfaces

La shell possiede desktop, dock, launcher, pannelli, Quick Settings, notifiche, menu, preferenze e controlli accessibilità. Human Interfaces fornisce controlli Rust riutilizzabili, layout, temi, tipografia e semantica accessibile condivisa tra shell e applicazioni.

## 5. Grafica OpenGL ES ed EGL

Il renderer principale del compositor AureaOS sarà OpenGL ES 2 tramite EGL, usando l'integrazione `renderer_gl` di Smithay e l'implementazione fornita da Fedora/Mesa. È la scelta di base per ridurre complessità e ampliare la compatibilità grafica. Il desktop resta esclusivamente Wayland: OpenGL ES non comporta X11 o XWayland.

Il renderer Pixman di Smithay è l'unico percorso software previsto. Sarà utilizzato soltanto se l'integrazione DRM/presentazione è disponibile e le prestazioni permettono un desktop realmente utilizzabile. Non costituisce una garanzia di prestazioni su ogni computer datato.

OpenGL ES non è un requisito per installare o avviare AureaOS. Il codice OpenGL ES esistente è transitorio: non aggiungere nuove funzionalità. Prima si integra e valida GLES fino alla presentazione reale; successivamente si rimuovono in modo controllato codice OpenGL ES, dipendenze, shader, feature Cargo e riferimenti documentali obsoleti.

DMA-BUF, modifier, direct scanout e sincronizzazione esplicita sono ottimizzazioni facoltative, mai prerequisiti per il primo desktop visibile. Non si duplicano gestione GPU, DRM, GBM, input o sessione già disponibili tramite Fedora e Smithay.

## 6. Obiettivo hardware

AureaOS vuole supportare una gamma ampia di computer x86-64, inclusi sistemi di circa quindici anni fa. È un obiettivo di compatibilità, non una garanzia di accelerazione OpenGL ES per ogni GPU di quell'epoca.

Il supporto dipende da CPU, RAM, kernel Fedora, firmware, driver mantenuto, capacità EGL/GLES, formati buffer e presentazione DRM/KMS, display e input. Le macchine vanno classificate in base all'accelerazione GLES, al percorso software disponibile e alle prestazioni effettive, oppure come non supportate. Nessun computer è certificato solo in base all'anno o al nome della GPU.

Il supporto hardware dipende dalle capacità EGL/GLES, dai formati buffer e dalla presentazione DRM/KMS effettivamente disponibili. L'anno del computer o il nome della GPU non bastano per certificarlo.

La qualità grafica si adatta alle capacità: riduzione di blur, ombre, animazioni e carico dei fotogrammi quando necessario. Leggibilità, focus, accessibilità e correttezza dell'interazione non devono essere sacrificati.

## 7. Input e display

Linux e libinput forniscono discovery e gli eventi normalizzati. AureaOS decide comportamento desktop, temi cursore, posizione iniziale, effetto ingrandimento, menu contestuale, gesti e preferenze.

Il sistema fornisce modalità video, informazioni disponibili su dimensioni e scala ed eventi hotplug. AureaOS decide layout logico, scala dell'interfaccia e disposizione delle finestre. Mouse, touchpad, tastiera, touchscreen e tavoletta devono poter coesistere.

## 8. Ordine di sviluppo

1. Audit e semplificazione del codice compositor/backend rispetto alle responsabilità Fedora e Smithay.
2. Fondamenta del toolkit Rust Aurea Human Interfaces.
3. Prima superficie Wayland reale con sfondo e puntatore visibile.
4. Completamento del blocco input: mouse, touchpad, touchscreen, tablet, gesti e menu contestuale.
5. Dock, launcher, finestre, pannelli e notifiche.
6. Configurazione display e impostazioni desktop.
7. Applicazioni e servizi secondo il catalogo prodotto.
8. Certificazione hardware, avvio immagine e aggiornamenti.

Non espandere HDR, multi-GPU, interop GPU avanzata o effetti opzionali prima che il desktop di base sia visibile e affidabile.

## Documenti collegati

- [Fedora Base](../architecture/FEDORA-BASE.md)
- [Requisiti hardware](../architecture/HARDWARE-REQUIREMENTS.md)
- [Hardware Requirements](../architecture/HARDWARE-REQUIREMENTS.md)
- [Roadmap](../../ROADMAP.md)
- [Catalogo applicazioni e componenti](../product/APPLICATION-CATALOG.md)
