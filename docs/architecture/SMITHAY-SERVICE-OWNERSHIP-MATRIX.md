<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# AureaOS — Service Ownership and Smithay Removal Plan
# AureaOS — Responsabilità dei servizi e piano di rimozione di Smithay

- Stato: **decisione architetturale approvata; migrazione progressiva in corso**
- Baseline corrente: compositor basato su Smithay 0.7.0; Fedora Linux 45; Wayland-only.
- Obiettivo finale: **nessuna dipendenza da Smithay nel sistema AureaOS**.
- Regola di sviluppo: migrazione incrementale direttamente su `main`; nessun branch alternativo e nessuna riscrittura indiscriminata.

## 1. Decisione vincolante

Smithay non è il framework definitivo di AureaOS. È una dipendenza transitoria del compositor esistente e verrà eliminata completamente quando i servizi e i backend AureaOS avranno sostituito tutte le responsabilità oggi delegate a Smithay.

AureaOS realizzerà e possiederà:
- servizi di sistema e relative politiche, stato, lifecycle e API;
- backend Linux proprietari di AureaOS per Input e Video;
- gestione delle risorse e dei dispositivi del compositor;
- server/compositor Wayland nativo AureaOS e integrazione dei protocolli necessari;
- adattatori espliciti verso le infrastrutture Linux sottostanti.

**Wayland non viene eliminato.** Wayland è lo standard di protocollo che consente alle applicazioni di comunicare con il compositor. Verrà mantenuta la compatibilità con i protocolli Wayland pertinenti, implementandone il server e le integrazioni nel compositor nativo AureaOS.

Non si riscrivono kernel, driver hardware, libinput, Mesa, EGL, GBM, DRM/KMS, libseat o gli standard Wayland. Queste infrastrutture possono essere utilizzate direttamente tramite le rispettive API Linux. La proprietà AureaOS riguarda l'orchestrazione, i servizi, i backend di integrazione, le politiche e il compositor, non la duplicazione dei driver o degli standard.

## 2. Regole di separazione

1. **Contratti pubblici:** `Aurea-APIs/` contiene tipi e semantica neutrali; nessun tipo Smithay deve attraversare le API pubbliche.
2. **Servizi:** ogni servizio AureaOS possiede stato, policy, lifecycle, autorizzazioni e comportamento del proprio dominio.
3. **Backend:** i backend AureaOS traducono le API native Linux in eventi e risorse tipizzati AureaOS. Non dipendono da Smithay.
4. **Compositor:** il compositor AureaOS coordina backend, superfici, input, output, sessione e protocolli Wayland.
5. **Transizione:** finché una funzione non è stata sostituita, il codice Smithay può restare confinato nel compositor esistente come implementazione temporanea. Non è un'architettura finale né un motivo per introdurre nuovi accoppiamenti.
6. **Migrazione:** trasferire e adattare le funzioni esistenti, preservandone semantica e comportamento. Non ricreare manager già implementati e non mantenere due proprietari dello stesso stato.
7. **Rimozione:** eliminare dipendenze, feature, adapter e tipi Smithay solo dopo aver sostituito tutti i call site e verificato il percorso funzionale corrispondente.
8. **Verifica:** non dichiarare una funzione completata sulla base di soli tipi o documenti. La verifica end-to-end e su hardware resta necessaria prima della rimozione definitiva.

## 3. Matrice di proprietà: stato finale

| Area | Proprietario finale | Infrastruttura utilizzabile direttamente | Obiettivo della migrazione |
|---|---|---|---|
| API desktop | AureaOS | Nessuna dipendenza dal compositor | Contratti neutrali e stabili, senza tipi Smithay. |
| Input: mouse, tastiera, touchpad, touchscreen, penna e Tablet Pad | Aurea Input | kernel input/HID, evdev, libinput, udev | Backend Linux AureaOS, eventi neutrali, manager già estratti preservati e consegna al seat AureaOS. |
| Sessione e accesso dispositivi | AureaOS Platform | libseat e API Linux | Lifecycle, pause/resume, cleanup e riapertura dispositivi orchestrati da servizi AureaOS. |
| Video e output | Aurea Video / AureaOS Platform | DRM/KMS, udev, GBM, EGL, Mesa | Backend nativo AureaOS per discovery, modeset, buffer, sincronizzazione, presentazione e recovery. |
| Rendering | AureaOS Renderer | EGL/GLES, Vulkan se introdotto e supportato | Contratti renderer e lifecycle AureaOS; nessun renderer Smithay. |
| Compositor e scene | AureaOS Compositor | Kernel e librerie di sistema | Scene, superfici, finestre, focus, composizione e lifecycle posseduti da AureaOS. |
| Server e protocolli Wayland | AureaOS Compositor | Specifiche e librerie/protocolli Wayland pertinenti | Server nativo AureaOS interoperabile; nessun server Smithay. |
| Clipboard | Servizio Clipboard AureaOS | Protocolli standard Wayland e trasferimento dati Linux | AureaOS possiede policy e servizio; nessun socket proprietario in sostituzione dello standard. |
| Finestre, popup e workspace | AureaOS Shell/Compositor | Protocolli Wayland pertinenti | Policy, stato, geometria e interazione indipendenti da Smithay. |
| Dock, launcher, Quick Settings e pannelli | AureaOS Shell | Superfici e input forniti dal compositor AureaOS | Proprietà completa di stato, layout, animazioni e interazione. |
| Notifiche e OSD | Servizi AureaOS | Superfici e input Wayland | Modello, priorità, azioni, timeout e presentazione posseduti da AureaOS. |
| Color management | Aurea Color | DRM/EDID e protocolli colore pertinenti | Profili, policy, persistenza e presentazione indipendenti dal framework compositor. |
| Capture | Aurea Capture | Buffer e meccanismi di sistema | Autorizzazione, sessioni, sorgenti e consegna definiti da AureaOS. |

Questa tabella descrive la destinazione architetturale, non lo stato di completamento attuale.

## 4. Ordine di migrazione

La sequenza è deliberata: prima i servizi periferici, poi il backend video, infine il compositor e il server Wayland.

### Fase A — Input (blocco corrente)

- Conservare il crate `Aurea-Platform/aurea-input` e i manager già estratti.
- Completare il confine backend Linux senza esporre tipi Smithay al servizio.
- Usare direttamente le API libinput/udev/libseat necessarie; definire eventi AureaOS neutrali e un event source gestito da AureaOS.
- Trasferire nel servizio i modelli neutrali oggi collocati nel compositor, inclusi ID dispositivo, coordinate, touch slot e tablet tool descriptor.
- Mantenere temporaneamente la consegna verso l'attuale seat/protocol handler solo nel bordo di transizione del compositor.
- Completare mouse, tastiera, touchpad, touchscreen, penna e controlli Tablet Pad senza inventare capacità non esposte dal dispositivo.
- Rimuovere l'adapter Smithay Input quando il nuovo percorso AureaOS è integrato.

### Fase B — Video

- Introdurre backend Video AureaOS per discovery output e device, DRM/KMS, GBM, buffer, EGL e presentazione.
- Possedere modeset, transazioni multi-monitor, hotplug, vblank/page-flip, recovery e lifecycle della sessione.
- Preservare le infrastrutture kernel/Mesa e le API standard: non riscrivere driver o allocator.
- Sostituire progressivamente i wrapper Smithay e i relativi tipi che attraversano i confini.
- Mantenere la verifica su hardware come criterio di completamento.

### Fase C — Compositor e server Wayland nativi

- Implementare e possedere superfici, ruoli, finestre, popup, focus, input routing, output, sincronizzazione e scene.
- Integrare i protocolli Wayland necessari alle applicazioni e ai servizi AureaOS.
- Sostituire i gestori protocollo e le primitive compositor Smithay con implementazioni AureaOS o componenti neutrali verificati.
- Verificare interoperabilità con client Wayland reali, gestione lifecycle, multi-monitor, hotplug e sessione.

### Fase D — Rimozione completa

- Rimuovere la dipendenza Git Smithay, tutte le feature Cargo, gli import, gli adapter, i tipi e il codice fork-specifico residuo.
- Verificare che nessun crate AureaOS dipenda indirettamente da Smithay.
- Eseguire build, controlli, test mirati e prove hardware dell'intero percorso.
- Aggiornare documentazione, packaging, lockfile e CI.

## 5. Criteri per considerare un blocco migrato

Un blocco è migrato solo quando:
- il contratto e lo stato del servizio sono definiti in AureaOS;
- il backend non importa né espone tipi Smithay;
- eventi e risorse hanno lifecycle, error handling e cleanup espliciti;
- i call site del compositor usano i contratti AureaOS;
- il percorso funzionale completo è implementato, non soltanto modellato;
- non esistono implementazioni duplicate dello stesso stato o comportamento;
- le verifiche previste per quel blocco sono state completate.

## 6. Vincoli di repository e sviluppo

- Lavorare esclusivamente sul branch `main`.
- Non creare branch alternativi.
- Prima di ogni scrittura leggere il contenuto e lo SHA correnti del file; non sovrascrivere modifiche concorrenti.
- Nessun force push.
- Non rimuovere Smithay dal manifest prima che le sue responsabilità siano state sostituite.
- Non introdurre nuovi accoppiamenti Smithay nei servizi AureaOS.
- Non eseguire suite pesanti o prove che consumino spazio senza una ragione concreta e senza rispettare la sequenza concordata.

## 7. Stato e limiti dell'audit

Il repository contiene già servizi neutrali e manager Input estratti, ma il compositor corrente usa ancora Smithay per backend libinput, eventi, seat, protocolli e parti di DRM/KMS/rendering. La migrazione è quindi parziale.

Questa matrice definisce la destinazione e l'ordine di lavoro; non dichiara completate le fasi Input, Video o Compositor. Ogni blocco dovrà essere verificato sui sorgenti e sul percorso reale prima di rimuovere la relativa dipendenza transitoria.
