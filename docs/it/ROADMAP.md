<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# Roadmap di AureaOS

Questa è la roadmap corrente del progetto, non un calendario di rilascio. Lo stato viene descritto in modo prudente e deve essere coerente con il repository. Nessuna build, test, CI, ISO o verifica hardware è implicita se non è registrata con la revisione esatta.

## Base del repository — 25 dicembre 2026

AureaOS viene ricostruito attorno a servizi Rust di prima parte e interfacce standard Linux/Wayland. Fedora fornisce la base della piattaforma: kernel, firmware, driver, Mesa e infrastruttura di sistema consolidata. AureaOS possiede comportamento desktop, policy dei servizi, API, shell, compositor ed esperienza di prodotto.

La precedente implementazione del compositor è stata rimossa perché non costituiva una base affidabile e compilabile per la nuova architettura. Il crate `Aurea-Platform/aurea-compositor` è ora soltanto un confine architetturale vuoto: non contiene un'implementazione e non fornisce un compositor Wayland funzionante. È una scelta intenzionale. Il vecchio codice non verrà conservato né riparato incrementalmente.

Nel repository restano crate di servizi indipendenti e componenti applicativi. La loro presenza non significa che siano tutti integrati in una sessione desktop funzionante. Prima di assegnare uno stato di completamento è necessario un inventario del codice.

## Regole ingegneristiche non negoziabili

- Lavorare esclusivamente su `main`; non creare branch alternativi.
- Rust è il linguaggio di implementazione dei servizi AureaOS. Non introdurre C++ o bridge tra linguaggi nel workspace Rust.
- AureaOS possiede modelli di dominio, stato, policy e lifecycle. Usare interfacce Linux mantenute e standard pubblici ai confini della piattaforma.
- Wayland è il protocollo desktop. Non aggiungere X11 o Xwayland.
- Mantenere i servizi modulari: una responsabilità per file, contratti piccoli, un solo proprietario autorevole per ogni stato e lifecycle.
- Non ricreare sotto nomi AureaOS un framework compositor di terze parti. Implementare soltanto i comportamenti richiesti dal prodotto.
- Durante la ricostruzione architetturale non eseguire build, test, CI, creazione ISO o campagne hardware. La verifica sarà una fase successiva, autorizzata esplicitamente.
- La documentazione deve distinguere codice presente, comportamento integrato, comportamento verificato e lavoro pianificato.

## Stato attuale del repository

| Area | Stato attuale |
|---|---|
| Compositor | Implementazione precedente rimossa. Resta soltanto il crate vuoto; non esiste un compositor funzionante. |
| Wayland | Esiste un crate di servizio AureaOS con dipendenze dichiarate per server e protocolli standard. L'integrazione con un compositor completo non è dimostrata. |
| DRM/KMS | Esistono crate AureaOS separati. Codice, responsabilità e contratti devono essere inventariati prima di dichiarare l'integrazione. |
| Input | Esistono il servizio hardware-neutral Aurea Input e l'adattatore Linux. L'adattatore usa il crate Rust `input` per l'integrazione libinput: non è una dipendenza da un framework compositor. |
| Sessione | Esiste un servizio separato con integrazione libseat dichiarata. |
| Windowing | Esiste un crate di policy per finestre indipendente; l'integrazione con il futuro compositor non è dimostrata. |
| Shell e desktop | I crate Shell e Desktop restano nel workspace. Il manifest di Desktop continua a riferirsi a feature e API del compositor da riconciliare con il crate intenzionalmente vuoto durante inventario e ricostruzione. |
| Servizi condivisi | Sono presenti crate per Clipboard, notifiche, power, storage, colore, capture, testo, font, media, sicurezza e Human Interfaces. La presenza non prova l'integrazione end-to-end. |
| Metadati di build | Il lockfile root è assente dopo la rimozione del compositor. Risoluzione e chiusura delle dipendenze transitive non sono state verificate. |

## Roadmap e sequenza

### Fase 0 — Inventario del repository e dell'architettura

**Primo inventario basato sul codice creato:** [Inventario del repository — 25 dicembre 2026](../architecture/AUREAOS-REPOSITORY-INVENTORY-2026-12-25.md). La fase 0 resta aperta finché mappa delle responsabilità e blocchi concreti non saranno esaminati e concordati. Non ricostruire il compositor prima della chiusura di questa fase.

1. Inventariare ogni crate del workspace, modulo sorgente, manifest, feature, API pubblica e contratto documentale.
2. Registrare responsabilità, stato autorevole, lifecycle, consumatori e dipendenze di piattaforma di ogni servizio.
3. Distinguere il codice implementato dai percorsi di produzione collegati e dalle sole proposte documentali.
4. Individuare i riferimenti alle API del compositor eliminato in consumer, script immagine, packaging e documentazione.
5. Produrre una mappa delle dipendenze e un elenco dei blocchi d'integrazione concreti.
6. Allineare manifest e documentazione al confine vuoto del compositor senza eseguire build o test.

**Criterio di uscita:** inventario e mappa delle dipendenze basati sul codice e approvati. Nessuno stato ipotizzato.

### Fase 1 — Contratti e proprietà dei servizi

1. Confermare la proprietà dei domini Aurea Session, Input, Wayland, DRM, KMS, Windowing, Rendering e Shell.
2. Mantenere i contratti condivisi e indipendenti dalla tecnologia nelle API AureaOS.
3. Confinare i tipi specifici della piattaforma nell'adattatore Linux competente.
4. Definire startup, readiness, shutdown, gestione errori e rilascio delle risorse.
5. Eliminare stato duplicato e dipendenze dirette non documentate tra servizi.

**Criterio di uscita:** ogni stato e lifecycle ha un solo proprietario; confini e consumatori sono documentati.

### Fase 2 — Fondamenta di input e sessione

1. Completare accesso ai dispositivi, pausa/ripresa e cleanup tramite Aurea Session.
2. Completare in Aurea Input identità hardware-neutral, capacità, lifecycle e contratti degli eventi.
3. Mantenere la traduzione libinput/udev nell'adattatore Linux.
4. Coprire tastiere (identità fisica e simboli del layout separati), layout internazionali, modificatori, tasti funzione/media, puntatore, touch, gesture, penna e tablet pad.
5. Pubblicare eventi stabili verso Wayland e consumer desktop senza esporre tipi del backend Linux.

**Criterio di uscita:** contratti e lifecycle coerenti; nessuna dichiarazione di verifica hardware.

### Fase 3 — Protocollo Wayland e proprietà delle superfici

1. Stabilire la proprietà AureaOS di display Wayland, client, risorse, seat e global di protocollo.
2. Implementare i protocolli standard necessari in moduli focalizzati.
3. Definire stato di superfici e buffer committed, ordine dei subsurface, popup, damage e semantica di rilascio.
4. Separare lifecycle delle risorse di protocollo dalla policy delle finestre e dal rendering.
5. Mantenere interoperabilità con normali client Wayland; non introdurre protocolli privati in sostituzione di standard disponibili.

**Criterio di uscita:** contratti di protocollo e superfici definiti e implementati in moduli di proprietà AureaOS.

### Fase 4 — Fondamenta display, KMS e rendering

1. Inventariare e consolidare identità output, discovery dei connettori, selezione modalità e policy multi-monitor.
2. Affidare ad Aurea KMS submission atomica, correlazione page-flip, ritiro buffer, rollback e recovery.
3. Definire una descrizione di scena indipendente dal renderer e posseduta da AureaOS.
4. Definire import dei buffer e proprietà delle risorse renderer senza esporre handle GPU/kernel nelle API condivise.
5. Implementare EGL/GLES come servizio renderer focalizzato, con lifecycle esplicito di contesti e risorse.
6. Specificare ordine di disable, hotplug, pausa/ripresa VT, inizializzazione fallita e teardown.

**Criterio di uscita:** ogni risorsa display/rendering ha un solo proprietario e un lifecycle documentato; nessuna integrazione end-to-end prematura.

### Fase 5 — Ricostruzione del compositor nativo

1. Costruire il compositor come coordinatore leggero dei servizi AureaOS già definiti.
2. Collegare superfici Wayland, Input, Windowing, composizione della scena e presentazione KMS tramite contratti espliciti.
3. Implementare focus, stacking, lifecycle popup, workspace, tiling e transizioni delle finestre.
4. Integrare superfici Shell, pannelli, Dock, Launcher, OSD e notifiche tramite ruoli Wayland standard e API AureaOS.
5. Evitare policy duplicate e astrazioni framework generiche nel compositor.

**Criterio di uscita:** percorso compositor completo a livello sorgente, con proprietà e confini d'integrazione documentati.

### Fase 6 — Esperienza desktop e servizi di sistema

1. Completare interazioni Shell, Dock, Launcher, menu contestuali, Quick Settings e presentazione notifiche.
2. Completare System Settings unificate e configurazione di tastiere/dispositivi.
3. Integrare Clipboard, power, colore, capture, storage, font, testo e media tramite API pubbliche.
4. Proseguire Aurea Terminal come client Wayland dei servizi condivisi.
5. Avanzare le applicazioni AureaOS: Wallet, Fides, Quaero, Store, Update e Time secondo il catalogo prodotto.
6. Mantenere usabilità ispirata a Windows 11, simboli Fluent, materiali coerenti chiaro/scuro, localizzazione e accessibilità.

**Criterio di uscita:** le funzioni desktop sono collegate a servizi reali e lo stato è registrato per capacità, non per mock-up visivi.

### Fase 7 — Verifica e qualificazione release

Questa fase inizierà soltanto dopo la ricostruzione architetturale e con autorizzazione esplicita.

1. Ripristinare e risolvere il lockfile Cargo secondo la policy dipendenze approvata.
2. Eseguire controlli mirati di formattazione, analisi statica e verifica dei crate.
3. Eseguire test mirati di protocollo, lifecycle, proprietà risorse e integrazione.
4. Costruire desktop e ISO da un commit registrato.
5. Verificare boot, sessione/login, input, display, multi-monitor, hotplug, suspend/resume e client Wayland reali su hardware.
6. Registrare commit, toolchain, versioni pacchetti, checksum artefatti e risultati osservati.

**Criterio di uscita:** evidenze riproducibili per l'esatto candidato release. Una build riuscita da sola non equivale a verifica hardware o qualificazione release.

## Direzione di prodotto

Roma 1.0 punta a un desktop AureaOS coerente, senza sostituire ogni applicazione di terze parti. La direzione include desktop Wayland di prima parte, Human Interfaces, Wallet, file manager Fides, ricerca Quaero, Store, Update, backup/ripristino Time, impostazioni di sistema e amministrazione grafica essenziale. La politica di distribuzione delle applicazioni di terze parti resta una decisione di prodotto separata ed esplicita.

## Vocabolario dello stato

- **Presente:** sorgente o manifest esiste nel repository corrente.
- **Implementato:** il comportamento richiesto è rappresentato nel codice; l'integrazione può essere ancora da completare.
- **Integrato:** il percorso di composizione di produzione collega i componenti.
- **Verificato:** un controllo nominato è stato realmente eseguito e la sua evidenza è registrata.
- **Pianificato:** lavoro previsto, senza dichiarazione di implementazione.

Non promuovere una capacità da uno stato all'altro basandosi soltanto sulla documentazione o sulla presenza di un crate.
