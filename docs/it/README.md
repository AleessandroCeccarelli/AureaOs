<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# AureaOS — Documentazione in italiano

Questa sezione raccoglie le versioni italiane dei documenti che descrivono identità, visione, principi, scelte tecniche e percorso di sviluppo di AureaOS.

Le versioni italiane sono pensate per facilitare la collaborazione e la revisione da parte di sviluppatori e contributori italofoni. I documenti originali in inglese restano disponibili e continuano a essere mantenuti come riferimenti del progetto.

## Visione e identità

- [Visione di AureaOS](VISIONE.md)
- [Filosofia del progetto](FILOSOFIA.md)

## Scelte tecniche e architettura

- [Politica degli aggiornamenti AureaOS](UPDATE-POLICY.md) — Aurea Update è l'unico percorso ufficiale e supportato per gli aggiornamenti del sistema; gli aggiornamenti diretti Fedora/DNF non sono supportati.

- [Principi tecnologici e architetturali](PRINCIPI-TECNOLOGICI.md)
- [Architettura della piattaforma desktop AureaOS](ARCHITETTURA-PIATTAFORMA-DESKTOP-AUREAOS.md)
- [Requisiti hardware e classi di compatibilità](../architecture/HARDWARE-REQUIREMENTS.md)
- [Contratto di interoperabilità del desktop](INTEROPERABILITA-DESKTOP.md)
- [Architettura Clipboard e cronologia — italiano](../architecture/AUREAOS-CLIPBOARD-AND-HISTORY.it.md) — proprietà del servizio, flusso App → Clipboard → App, MIME, permessi, trasferimenti e cronologia.
- [Piano di verifica Clipboard — italiano](../testing/CLIPBOARD-VERIFICATION-PLAN.it.md) — scenari di interoperabilità testo/immagini, sicurezza e criteri di rilascio.
- [Servizio Device Lighting AureaOS](ARCHITETTURA-SERVIZIO-DEVICE-LIGHTING.md) — proprietà dell'illuminazione delle periferiche, contratto Rust e confine dei provider hardware.
- [Ciclo di vita degli endpoint Device Lighting](../architecture/AURORA/14-DEVICE-LIGHTING-ENDPOINT-LIFECYCLE.md) — identità runtime, generazioni, transizioni, comandi, eventi e gestione della sessione.
- [Composizione Device Lighting con AURORA Runtime](../architecture/AURORA/15-DEVICE-LIGHTING-RUNTIME-COMPOSITION.md) — registrazione del servizio, proprietà dei provider, dipendenze e coordinamento della sessione.
- [Blocco di composizione desktop AURORA](../architecture/AURORA/16-DESKTOP-COMPOSITION-DEVICE-LIGHTING-BLOCKER.md) — lacune verificate nella composizione di produzione tra AuroraRuntime, Aurea Session, Shell e desktop.
- [Proprietà della sessione nella composizione AURORA](../architecture/AURORA/17-DESKTOP-COMPOSITION-SESSION-OWNERSHIP.md) — proprietario del seat, vincoli di thread, conferma della pausa libseat e ordine di avvio/arresto.
- [Sospensione e conferma Disable della sessione](../architecture/AURORA/18-SESSION-DISABLE-QUIESCENCE-ACKNOWLEDGEMENT.md) — quiescenza dei partecipanti, borrow di RefCell, conferma libseat e politica fail-safe.\n- [Inventario dei partecipanti alla sospensione](../architecture/AURORA/19-SESSION-PAUSE-PARTICIPANT-INVENTORY.md) — distingue partecipanti DRM/Input previsti, provider Device Lighting condizionali e stato effettivo della composizione.\n- [Coordinatore sessione e politica di errore](../architecture/AURORA/20-SESSION-COORDINATOR-DISPATCH-AND-FAILURE-POLICY.md) — dispatch sul thread proprietario, quiescenza limitata, comportamento fail-closed, ripresa e arresto.
- [Mappa delle responsabilità della composizione desktop](AURORA-COMPOSIZIONE-DESKTOP-MAPPA-RESPONSABILITA.md) — confini verificati tra entry point desktop, Shell, worker compositor, AURORA Runtime e Aurea Session.
- [Sequenza di avvio della composizione desktop](AURORA-COMPOSIZIONE-DESKTOP-SEQUENZA-AVVIO.md) — ordine attuale della Shell, handshake di readiness e requisiti per la futura composizione AURORA.
- [Errori di avvio e rollback della composizione desktop](AURORA-COMPOSIZIONE-DESKTOP-ROLLBACK-AVVIO.md) — inventario dei rollback Shell e AURORA Runtime attuali e requisiti di proprietà per la futura composizione.
- [Arresto normale della composizione desktop](AURORA-COMPOSIZIONE-DESKTOP-ARRESTO-NORMALE.md) — arresto Shell attuale, ordine futuro di rilascio, chiusura sessione e gestione degli errori.
- [Coordinatore sessione — Integrazione nel desktop](AURORA-COORDINATORE-SESSIONE-INTEGRAZIONE-DESKTOP.md) — confine tra composition root, event loop proprietario, Aurea Session, AURORA Runtime, partecipanti e Shell.
- [Aurea Session — Proprietà e accesso ai dispositivi dei domini](AUREA-SESSIONE-ACCESSO-DISPOSITIVI-DOMINI.md) — separa registrazione libseat, descrittore del consumatore, responsabilità di Input/Display/Device Lighting e ordine di rilascio.
- [Aurea Session — Rilascio, revoca e guasti dei dispositivi](AUREA-SESSIONE-RILASCIO-REVOCA-GUASTI-DISPOSITIVI.md) — definisce esito verificato, chiusure fallite, cleanup parziale, revoca forzata e limiti di Drop.
- [Architettura delle API applicative AureaOS](../architecture/AUREAOS-APPLICATION-API-ARCHITECTURE.md)
- [Guida per sviluppatori di applicazioni](../development/APP-DEVELOPER-GUIDE.md)
- [Interfacce D-Bus dei servizi desktop AureaOS](../architecture/AUREAOS-DBUS-SERVICE-INTERFACES.md)

## Architettura e strategie di prodotto

- [Strategia del desktop universale e delle tecnologie](../architecture/UNIVERSAL-DESKTOP-TECHNOLOGY-STRATEGY.md)
- [Architettura Aurea Link e Aurea Share](ARCHITETTURA-AUREA-LINK-SHARE.md)
- [Integrazioni online Aurea Share](ARCHITETTURA-AUREA-SHARE-ONLINE.md)
- [Servizio notifiche AureaOS](ARCHITETTURA-SERVIZIO-NOTIFICHE.md)
- [Fondamenta della piattaforma AureaOS](BASE-ARCHITETTURALI-PIATTAFORMA-AUREAOS.md)
- [Avvio GRUB2 e dracut Live](AVVIO-GRUB2-DRACUT.md)
- [Scelta di Btrfs e layout del disco di sistema](PROGETTAZIONE-BTRFS-E-RIPRISTINO.md)

## Applicazioni

- [Aurea Terminal — guida e architettura (italiano)](../apps/aurea-terminal/README.it.md)
- [Aurea Terminal — guide and architecture (English)](../apps/aurea-terminal/README.en.md)

## Percorso e stato del progetto

- [Roadmap](ROADMAP.md)
- [Diario di bordo](DIARIO-DI-BORDO.md)

## Sviluppo e manutenzione

- [ISO Factory](ISO-FACTORY.md) — procedura per generare e verificare la ISO Live con Fedora e KIWI NG.
- [Politica di manutenzione della documentazione](../development/DOCUMENTATION-MAINTENANCE.md) — fonte di verità, terminologia dello stato, gestione delle note storiche e parità italiano/inglese.

Le traduzioni devono conservare significato, vincoli, terminologia e stato effettivo dei documenti originali. Non devono introdurre nuove decisioni né trasformare funzionalità pianificate o sperimentali in funzionalità completate.

In caso di divergenza, il documento originale in inglese e il codice sorgente devono essere consultati e la differenza deve essere segnalata. Le modifiche sostanziali alle decisioni di progetto vanno riportate in entrambe le lingue.
