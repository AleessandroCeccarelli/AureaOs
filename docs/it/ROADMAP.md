<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# Roadmap di AureaOS

Questa roadmap registra lo stato attuale dell’implementazione e le priorità di sviluppo previste. È un piano di lavoro, non un calendario di consegna né una promessa di date di rilascio.

AureaOS Roma 1.0 è destinato a Fedora Linux 45, architettura `amd64` (x86-64).

Fedora fornisce kernel, driver, firmware, Mesa ed EGL; il percorso grafico AureaOS usa AURORA GLES2 through EGL tramite EGL con GBM/DRM/KMS. Ambiente desktop Rust, toolkit UI, controlli, funzioni, applicazioni fondamentali e identità del prodotto sono sviluppati e mantenuti da AureaOS. Non sono ammesse dipendenze da GNOME, KDE Plasma, Xfce o altri ambienti desktop.

## Direzione del prodotto

La prima versione punta a offrire un’esperienza desktop AureaOS completa e coerente, senza tentare di sviluppare da zero ogni applicazione.

La direzione di prodotto per Roma 1.0 comprende:

- Desktop grafico AureaOS e sessione Wayland, sviluppati e mantenuti dal progetto.
- AureaOS Human Interfaces e un sistema visivo coerente.
- Aurea Wallet come applicazione di sistema sviluppata dal progetto e pilastro del prodotto.
- Fides, gestore file AureaOS.
- Quaero, esperienza di ricerca globale.
- Aurea Store, negozio ufficiale delle applicazioni.
- Aurea Update per i componenti di sistema AureaOS.
- Aurea Time per backup e ripristino del sistema.
- Visio, lettore video di prima parte; la riproduzione di file audio sarà una funzione separata da progettare.
- Strumenti di sistema essenziali e procedure grafiche di configurazione.

L'immagine attuale utilizza la base software fornita da Fedora e non abilita sorgenti applicative esterne né include applicazioni desktop di terze parti estranee al progetto. Aurea Store resta un'applicazione futura di prima parte; eventuali sorgenti esterne e la relativa politica di distribuzione non sono ancora decise e non devono essere abilitate implicitamente.

## Stato attuale

**Ultimo riferimento CI registrato in questo documento (4 dicembre 2026):** commit `4116a7e1ff339fc83f1f94fa15b20f7bb65bd8cd`, run [47327640207](https://github.com/AleessandroCeccarelli/AureaOs/actions/runs/47327640207), tutti e quattro i job superati: formattazione, audit dipendenze, compatibilità Fedora 45 media/desktop e compilazione/test workspace con DRM+GLES. Include la politica `Restart=no` e il relativo controllo del validatore. Nessuno di questi risultati dimostra una ISO costruita o avviata.

Questa esecuzione verifica i controlli configurati nella CI. Non dimostra il funzionamento dell’uscita DRM/KMS su hardware fisico, un desktop grafico completo o un’immagine di installazione avviabile. L’audit di sicurezza del progetto documenta inoltre rischi e attività ancora aperte, compreso l’avviso relativo alla dipendenza transitiva `cgmath 0.18.0`: il successo del job non deve essere interpretato come un rapporto dipendenze privo di avvisi.

### Priorità operative aggiornate — 10 dicembre 2026

La scadenza del 5 dicembre è superata e non costituisce più un obiettivo operativo. Durante la sessione del 7–8 dicembre il desktop AureaOS è stato osservato avviato sul Lenovo, senza sfarfallii visibili; sono stati verificati l'apertura del Launcher tramite tastiera e il funzionamento del tasto Super. Restano da correggere o completare le azioni del menu contestuale, la semantica del tap singolo sul touchpad, la grafica e le interazioni del Launcher, il Dock e la verifica del tiling con finestre reali.

Le priorità correnti sono: (1) stabilità della catena boot/sessione e ripetibilità ISO; (2) completamento dell'esperienza desktop e input; (3) chiusura modulare di Aurea Terminal; (4) integrazione delle applicazioni e dei servizi condivisi. La prova desktop sul Lenovo non equivale alla validazione di tutte le funzioni né a una release pronta.

### Priorità architetturali correnti

1. Stabilizzare e completare la catena di avvio/sessione e rendere ripetibile la creazione della ISO.
2. Mantenere l'immagine sui soli repository ufficiali Fedora 45; non abilitare RPM Fusion, COPR o sorgenti applicative esterne senza una decisione esplicita.
3. Completare il comportamento di input, in particolare il tap singolo del touchpad e le azioni del menu contestuale.
4. Rifinire Launcher e completare Dock, pannelli e notifiche.
5. Completare gestione finestre, workspace e tiling con finestre reali.
6. Integrare impostazioni e controlli desktop condivisi.
7. Proseguire con le applicazioni e i servizi secondo le priorità del catalogo prodotto.
8. Eseguire la verifica raggruppata di build, immagine, avvio e hardware prima della qualificazione di rilascio.

Vedi [Architettura della piattaforma desktop](ARCHITETTURA-PIATTAFORMA-DESKTOP-AUREAOS.md) e [Requisiti hardware](../architecture/HARDWARE-REQUIREMENTS.md).

### Inventario storico dell'implementazione — 4 dicembre 2026

L'elenco seguente fotografa il repository al checkpoint del 4 dicembre 2026 e non costituisce una dichiarazione completa dello stato corrente. Il desktop è stato successivamente osservato in esecuzione su Lenovo il 7–8 dicembre; per lo stato operativo corrente fanno fede le priorità aggiornate sopra, il codice e i registri di sviluppo.

- Documentazione di visione, contributi, direzione tecnologica e architettura iniziale.
- Manifest dei pacchetti Fedora e script di bootstrap per un root filesystem Fedora minimo, solo terminale.
- Risorse visive AureaOS: token di design, temi, icone, illustrazioni e sfondi.
- Workspace Rust con quattro crate in `components/`: `aurea-desktop`, `aurea-shell`, `aurea-desktop-api` e `aurea-compositor`.
- Prima radice di composizione `aurea-desktop`, che collega i componenti; non è una sessione desktop completa né un’interfaccia grafica finita.
- Contratti desktop condivisi in `aurea-desktop-api`, incluso un valore di regolazione del colore indipendente dalla tecnologia per una futura integrazione nella politica delle uscite.
- Coordinamento del ciclo di vita della sessione e gestione dello spegnimento della shell tramite bus di eventi.
- Server Wayland basato su AURORA con integrazione iniziale della shell XDG.
- Supporto iniziale a seat Wayland e tastiera XKB, con instradamento degli eventi libinput quando è attiva la funzionalità DRM.
- Scorciatoie globali Super + Ctrl + Freccia sinistra/destra per la navigazione tra workspace.
- Tracciamento iniziale delle superfici toplevel e strutture per la gestione delle finestre.
- Modello iniziale con quattro workspace, assegnazione delle finestre e cambio workspace.
- Filtraggio della scena di rendering per disegnare solo le finestre mappate nel workspace attivo.
- Conversione degli alberi di superfici XDG mappate in elementi di rendering AURORA, con posizioni logiche e scala delle uscite.
- Rilevamento e gestione del ciclo di vita dei dispositivi DRM tramite Udev e libseat.
- Integrazione degli eventi dei dispositivi DRM nel ciclo eventi del compositor.
- Gestione della pausa e riattivazione della sessione per i dispositivi DRM.
- Modelli per inventario GPU e preferenze di rendering.
- Rilevamento dei connettori DRM e comunicazione delle modalità video supportate.
- Generazione di identità stabili per le uscite.
- Registrazione, rimozione, configurazione e disposizione logica delle uscite.
- Riconciliazione delle uscite quando cambia la configurazione dei display rilevati.
- Pubblicazione e rimozione delle uscite registrate come global Wayland.
- Modello iniziale di preferenza e pianificazione locale per Night Light nella shell, con validazione e test unitari.
- Controller condiviso e lock-free per il colore del display, collegato dal runtime della shell tramite API desktop allo stato del server Wayland.
- Il controller Night Light e la politica colore condivisa sono fondamenta di prodotto; il passaggio colore finale nel renderer GLES non è ancora completato né validato. OpenGL ES tramite EGL è il percorso grafico attivo. Servizio di attivazione degli orari, persistenza, comunicazione delle capacità e controlli visibili sono ancora da completare.

Questi elementi descrivono il checkpoint storico del 4 dicembre. Il successivo test del 7–8 dicembre ha mostrato il desktop in esecuzione sul Lenovo, senza sfarfallii visibili. Questo risultato non sostituisce una build KIWI fresca e identificata tramite checksum, la validazione strutturale dell'immagine o la verifica di tutte le interazioni desktop.

### In sviluppo e validazione

- Mantenere il compositor privo di warning oltre che compilabile; continuare a verificare shell e compositor con compilazione e test automatizzati.
- Proseguire i test indipendenti dall’hardware sulla gestione delle uscite e sul ciclo di vita DRM.
- Validare acquisizione dei dispositivi DRM, rilevamento delle uscite, hotplug e gestione della sessione su hardware fisico rappresentativo.
- Definire e validare identità del sistema, servizi predefiniti, layout di archiviazione, configurazione di avvio e politiche di sicurezza.
- Validare profilo pacchetti Fedora Linux 45 e processo di bootstrap rispetto ai repository previsti.

## Sviluppo pianificato

L’architettura dei servizi desktop è progettata secondo il principio **local-first**: servizi nativi e API per applicazioni con permessi controllati dovranno funzionare senza account cloud.

Controllo ortografico e correzione automatica globali, dizionari personali e sostituzioni di testo sono obiettivi progettuali, non codice attualmente disponibile. La sincronizzazione futura opzionale di contatti, posta, calendari, note e impostazioni non dovrà essere un prerequisito per utilizzare il desktop.

Le sorgenti applicative esterne non sono abilitate nell’immagine attuale. Un eventuale modello futuro di distribuzione di applicazioni esterne richiederà una decisione separata e verifiche di compatibilità specifiche.

### 1. Fondamenta desktop e grafiche

- Completare la composizione della scena AureaOS attraverso AURORA GLES2 through EGL/EGL e validare la presentazione fisica DRM/KMS.
- Completare impostazione delle modalità DRM/KMS e configurazione fisica dei display.
- Completare gestione di puntatore, touch e gesti, inclusi i gesti del touchpad per i workspace.
- Sviluppare gestione completa delle finestre e interazioni desktop.
- Integrare rendering, presentazione e ciclo di vita delle uscite del compositor.
- Validare la pipeline grafica su hardware rappresentativo.

AURORA GLES2 through EGL tramite EGL è l’unico renderer hardware approvato. La CI verifica la compilazione e i test del percorso DRM/GLES; composizione end-to-end e presentazione visibile su hardware fisico restano da verificare.

### 2. Display Intelligence

- Sviluppare Aurea Display Intelligence per rilevamento delle capacità e politica dei display.
- Implementare strategie a refresh fisso e supporto VRR dove l’intera catena hardware e driver lo consente.
- Integrare la politica display con le informazioni di presentazione del compositor e il backend DRM/KMS.
- Fornire modalità Automatica — AureaOS e configurazione manuale in Impostazioni → Display e video.
- Implementare ripieghi sicuri per capacità non supportate o non disponibili.
- Implementare Night Light come regolazione della temperatura colore delle uscite a livello di sistema, con intensità manuale, orari alba/tramonto e pianificazione locale personalizzata.
- Integrare e validare Night Light nel passaggio colore della pipeline AURORA GLES, con fallback sicuri per capacità non supportate.
- Completare attivazione degli orari, persistenza, comunicazione delle capacità e utilizzo della politica condivisa shell-compositor tramite API desktop e stato del server Wayland.
- Considerare gestione di spazio colore e funzioni di trasferimento, formati di uscita, HDR e preferenze di accessibilità prima di attivare il filtro come impostazione predefinita.

I controlli Night Light appartengono a Impostazioni → Aspetto e al pannello Impostazioni rapide sul lato destro. La pianificazione alba/tramonto richiede un servizio di posizione e fuso orario con gestione dei permessi; deve restare disponibile una pianificazione locale personalizzata senza geolocalizzazione.

La regolazione software è un’approssimazione della temperatura colore del display, non una dichiarazione di filtraggio spettrale hardware della luce blu.

L’architettura e le responsabilità sono descritte in [Display Intelligence](../architecture/DISPLAY-INTELLIGENCE.md).

### 3. Esperienza desktop AureaOS

- Sviluppare la shell grafica desktop.
- Sviluppare la libreria condivisa AureaOS Human Interfaces e componenti UI riutilizzabili.
- Implementare esperienza di gestione finestre e interazioni desktop.
- Sviluppare impostazioni di sistema e procedure grafiche essenziali.
- Integrare notifiche, navigazione da tastiera, accessibilità, temi e fondamenta per la localizzazione.
- Realizzare l’esperienza grafica di installazione.

Il desktop dovrà avere un’identità AureaOS coerente e non basarsi su un ambiente desktop di terze parti.

### 4. Applicazioni fondamentali sviluppate dal progetto

- **Aurea Wallet:** definire ambito funzionale, modello delle credenziali, architettura di sicurezza e requisiti di archiviazione prima dell’implementazione.
- **Fides:** sviluppo rinviato fino al completamento del desktop, del Dock, del Launcher e della ricerca globale.
- **Quaero:** ricerca globale di applicazioni, file, cartelle, impostazioni e azioni di sistema supportate.
- **Aurea Store:** sviluppare l'applicazione proprietaria del negozio; le sorgenti applicative esterne restano non abilitate e da decidere.
- **Aurea Update:** implementare esperienza di aggiornamento dei componenti di sistema specifici AureaOS.
- **Aurea Time:** sviluppare backup e ripristino del sistema, incluso il recupero completo.
- **Strumenti di sistema:** sviluppare interfacce previste per gestione stampanti, scanner e monitoraggio risorse.

Queste applicazioni dovranno seguire il contratto condiviso AureaOS Human Interfaces e rispettare la separazione delle responsabilità di sistema.

### 5. Sorgenti e applicazioni esterne — non attive

- Non abilitare Flathub, remoti Flatpak di terze parti o altre sorgenti applicative esterne nell’immagine attuale.
- Non includere applicazioni GUI di terze parti estranee al progetto nella distribuzione attuale.
- Mantenere Aurea Store come applicazione futura di prima parte, senza presumere una politica di sorgenti non ancora approvata.
- Valutare un eventuale modello esterno solo con una decisione di prodotto separata e una revisione di compatibilità, sicurezza e licenze.

Questa sezione non autorizza l’inclusione di applicazioni esterne nella base AureaOS Roma 1.0.

### 6. Fondazione di sistema e distribuzione

- Completare e validare la fondazione minima Fedora Linux 45 `amd64`.
- Definire identità del sistema, servizi predefiniti, layout di archiviazione, configurazione di avvio e confini di sicurezza.
- Validare il layout Btrfs previsto per l’installazione.
- Definire canali di aggiornamento separati per pacchetti base Fedora e componenti AureaOS.
- Stabilire firma dei pacchetti, verifica d’integrità e procedure di aggiornamento sicure.
- Produrre e validare un’immagine di sviluppo avviabile.
- Documentare hardware supportato e requisiti di installazione.

### 7. Preparazione al rilascio finale

- Validare la sessione desktop completa su hardware fisico rappresentativo.
- Testare installazione, primo avvio, sessione utente, aggiornamenti e ripristino.
- Validare le applicazioni e i servizi di prima parte previsti; non sono richiesti flussi Flatpak di terze parti.
- Rivedere sicurezza, permessi, accessibilità e localizzazione.
- Completare documentazione e criteri di rilascio.
- Produrre e validare l’immagine di installazione AureaOS Roma 1.0.

## Priorità di sviluppo

L’ordine seguente descrive le priorità tecniche attuali. Alcuni filoni potranno procedere in parallelo quando le dipendenze lo consentiranno.

1. Continuare la verifica di shell e compositor, inclusi i test automatizzati.
2. Completare e validare la presentazione fisica tramite AURORA GLES2 through EGL/EGL e DRM/KMS.
3. Completare impostazione delle modalità DRM/KMS e configurazione dei display fisici.
4. Implementare gestione input e proseguire con il ciclo di vita di finestre e superfici del compositor.
5. Validare rilevamento delle uscite, hotplug, cambi di sessione e gestione display su hardware fisico.
6. Sviluppare Aurea Display Intelligence su una pipeline display affidabile, incluso lo stadio di uscita Night Light e i ripieghi sicuri in base alle capacità.
7. Completare e validare la fondazione minima Fedora Linux 45 `amd64`.
8. Definire confini di immagine, avvio, installazione, sicurezza, archiviazione e aggiornamenti.
9. Costruire e testare un’immagine di sviluppo avviabile.
10. Sviluppare fondamenta GUI condivise ed esperienza desktop AureaOS, incluse Impostazioni e Impostazioni rapide.
11. Sviluppare e integrare le applicazioni di prima parte previste per Roma 1.0.
12. Definire, con decisione separata, se e come Aurea Store potrà supportare sorgenti applicative esterne in una versione futura.
13. Validare il prodotto completo e definire i criteri di rilascio Roma 1.0.

## Stato di applicazioni e componenti

Il [Catalogo delle applicazioni e dei componenti](../product/APPLICATION-CATALOG.md) è l’inventario di riferimento per applicazioni sviluppate dal progetto, strumenti di sistema, componenti desktop, risorse di progettazione condivise, sottosistemi e categorie di applicazioni di terze parti selezionate.

Il catalogo distingue prototipi implementati, componenti pianificati e concetti esplorativi. La presenza di un elemento nel catalogo non implica che sia completo o disponibile agli utenti.

La direzione di prodotto Roma 1.0 comprende Aurea Desktop, AureaOS Human Interfaces, Aurea Wallet, Fides, Quaero, Aurea Store, Aurea Update, Aurea Time e gli strumenti di sistema previsti per la prima versione.

Ambito e implementazione restano soggetti a sviluppo e validazione. L’inclusione nella direzione Roma 1.0 non significa che i componenti siano già implementati o completi.

Aurea Display Intelligence resta un sottosistema pianificato. Nel compositor esistono fondamenta iniziali per dispositivi DRM e ciclo di vita delle uscite. Il controllo colore Night Light è presente a livello di policy/API; l'elaborazione colore nel renderer GLES e la validazione hardware sono ancora da completare. Impostazione delle modalità video, controllo VRR, politica di refresh adattivo, servizio e persistenza degli orari, comunicazione delle capacità e interfaccia delle impostazioni restano incompleti.

Visio è il lettore video di prima parte previsto per Roma 1.0 e non deve gestire file audio autonomi, PDF o documenti Office. La riproduzione audio sarà una funzione separata da progettare; Sonus resta un possibile nome/concept, non una decisione definitiva. Explora resta un candidato per un browser futuro. Si veda [Applicazioni di prima parte pianificate](../product/PLANNED-APPLICATIONS.md).

Passkey a livello di sistema, integrazione Aurea AI/ChatGPT e Aurea Media API restano concetti esplorativi o candidati. Non sono impegni per Roma 1.0.

L’immagine attuale non include applicazioni desktop di terze parti. Le esigenze non ancora coperte saranno affrontate attraverso lo sviluppo e l’integrazione delle applicazioni di prima parte, usando i componenti di sistema forniti da Fedora.

## Domini di aggiornamento

AureaOS distingue due domini di aggiornamento attivi:

1. **Base Fedora:** pacchetti e aggiornamenti di sicurezza forniti dalla fondazione Fedora.
2. **Sistema AureaOS:** componenti desktop, applicazioni, servizi e risorse specifiche mantenuti da AureaOS.

Un eventuale terzo dominio per applicazioni esterne non è attivo né approvato.

Ogni dominio richiede responsabilità chiare, verifica d’integrità e un processo di aggiornamento adeguato alle proprie funzioni.

Il canale di aggiornamento del sistema AureaOS e l’integrazione completa del negozio non sono ancora implementati.

## Principi guida

1. Affidabilità prima del numero di funzionalità.
2. Esperienza desktop AureaOS coerente e con identità propria.
3. Flussi grafici per le attività quotidiane.
4. Aurea Wallet e applicazioni fondamentali come priorità della prima versione.
5. Confini chiari tra Fedora, componenti AureaOS e applicazioni di terze parti.
6. Installazione sicura delle applicazioni e permessi di isolamento trasparenti.
7. Comportamento consapevole dell’hardware, ripieghi sicuri e rispetto delle preferenze dell’utente.
8. Architettura modulare e responsabilità chiare tra componenti di sistema.
9. Design coerente e accessibile nelle applicazioni sviluppate dal progetto.
10. Comunicazione onesta di stato, limitazioni e licenze.


## Registro storico — aggiornamento operativo del 4 dicembre 2026

Le istruzioni e le scadenze riportate in questa sezione descrivono lo stato di quel giorno e non sono più la priorità corrente. Il successivo avvio del desktop sul Lenovo è registrato nell'aggiornamento operativo del 10 dicembre.

La priorità di consegna concordata è ottenere una ISO Live Fedora 45 avviabile e dimostrabile sul Lenovo entro il 5 dicembre 2026. La build di produzione va eseguita nativamente sul portatile Fedora 45 e l'ISO finale va salvata in `~/Documenti`. Le applicazioni Quaero e Fides e la ricerca globale sono lavoro futuro e non sono prerequisiti della prima ISO dimostrabile.

Le prime immagini storiche non sono artefatti Roma 1.0 accettati: un precedente avvio tramite Ventoy si è fermato nell'initramfs. La pipeline KIWI corrente include `dracut-kiwi-live`, sessione systemd/PAM e un validatore strutturale, ma non è ancora registrato un build KIWI corrente accettato, un boot QEMU o un avvio Lenovo riuscito. L'accettazione richiede build pulita su `main`, validazione dell'immagine, checksum e avvio UEFI diretto da USB sul Lenovo. Ventoy può essere provato in aggiunta, non sostituisce il test primario.

Non dichiarare il progetto consegnato finché non è stata osservata la schermata desktop sulla macchina reale. Non confondere CI verde, ISO creata, ISO strutturalmente valida e boot fisico: sono risultati distinti.

Il dettaglio cronologico e i riferimenti Git sono nel [Diario di bordo](DIARIO-DI-BORDO.md).


## Stato Aurea Terminal — aggiornato al 18 dicembre 2026

Aurea Terminal è in sviluppo direttamente su `main`, secondo la politica di ramo unico del progetto. Oltre ai crate backend è ora un'applicazione Wayland nativa (chrome a tema, schede, menu, palette comandi, ricerca, pannello Preferenze, HiDPI, link, navigazione tra prompt, stili del cursore, aggancio per le notifiche di comando lungo), implementata e verificata con test unitari in una sandbox di sviluppo ma non verificata su AureaOS. Restano aperti: pubblicazione dei menu alla Shell, localizzazione delle etichette, preferenze persistenti, provider di aspetto e di notifiche collegati dall'host e validazione integrata su una sessione reale. Il Terminale è soltanto un client della Clipboard di sistema. Esiste ora il nucleo del servizio notifiche di sistema (`aurea-notifications`); trasporto e presentazione nella Shell riprendono quando il blocco Terminale sarà dichiarato finito.


**Clipboard — proprietà AureaOS e documentazione italiana — 17 dicembre 2026:** confermata la regola non negoziabile: Clipboard appartiene ad AureaOS; tutte le applicazioni, native e di terze parti, sono soltanto sorgenti o destinazioni. Il flusso è sempre **App A → Clipboard centrale → App B** per testo e immagini. Il servizio è unico per sessione, condiviso da Shell e Compositor; le app Wayland compatibili usano il protocollo standard `wl_data_device`, mentre l'IPC tipizzato AureaOS raggiunge lo stesso provider. Aggiornato [Contratto di interoperabilità del desktop](INTEROPERABILITA-DESKTOP.md), aggiunti i collegamenti all'architettura italiana e al piano di verifica in [indice documentazione italiana](README.md). La cronologia resta separata dal copia/incolla live, disabilitata per impostazione predefinita e soggetta al gate del backend durevole. Build, CI, prove cross-app Fedora e ISO non eseguite: l'integrazione sorgente non equivale a verifica runtime.

**Aurea Terminal — applicazione nativa, 17–18 dicembre 2026:** l'adattatore Wayland ora esegue una shell in una finestra con barra del titolo del compositor e chrome nell'area client disegnato dai token di Human Interfaces (riga menu, riga schede, icone Fluent, font proporzionale per l'interfaccia, scheda attiva arrotondata con sottolineatura d'accento, margini interni, scrollbar sottile). Aggiunti: evidenziazione della selezione; palette comandi (`Ctrl+Shift+P`); ricerca con evidenziazione e contatore (`Ctrl+Shift+F`); menu a tendina con suggerimenti delle scorciatoie; pallini per le password senza eco; scrollback ampio e selezionabile con scorrimento al bordo; chiaro/scuro tramite un `AppearanceProvider` iniettato; scala intera HiDPI (canvas, font UI, icone, overlay, griglia, scala del buffer); URL con Ctrl+clic e sottolineatura al passaggio con Ctrl (`links/`); pannello Preferenze (`Ctrl+,`); cursore barra/blocco/sottolineato con lampeggio e forma vuota senza focus; navigazione tra prompt da OSC 133;A (`Ctrl+Shift+Su/Giù`, le celle portano un flag di inizio prompt); notifica di comando lungo da OSC 133;C/D (`notify/`, `ShellEvent` tramite `TerminalPoll`). La Clipboard resta di proprietà del sistema: il Terminale usa solo il percorso Wayland standard. L'immagine Live ora imposta il nome host `aureaos` e un prompt `[utente@AureaOS cartella]$` che emette i marcatori OSC 133 (`tools/iso/fedora/config.sh`, controllato da `validate-live-image.sh`). Evidenza: i test unitari dei crate toccati sono passati in una sandbox di sviluppo senza interfaccia grafica; CI, ricostruzione dell'immagine, QEMU e hardware non sono stati eseguiti. Aperti: pubblicazione dei menu alla Shell, localizzazione, preferenze persistenti, provider collegati dall'host, cursore a manina, accessibilità. Documentazione allineata in `docs/apps/aurea-terminal/` (EN/IT), `docs/architecture/AUREA-TERMINAL-IMPLEMENTATION.md`, nelle note sul rendering del testo, nel catalogo e nel README del crate.

**Notifiche di sistema — fondazione del nucleo del servizio — 18 dicembre 2026:** nuovo crate `Aurea-APIs/aurea-notifications` che implementa il lato fidato dei contratti condivisi `NotificationProvider` / `NotificationCenterProvider`: manager, provider per singola applicazione, identità del produttore, cronologia limitata, limite di frequenza per produttore, scadenza, distribuzione degli eventi, sink di presentazione e orologio iniettabile, un modulo per responsabilità. È in-process con cronologia in memoria; trasporto D-Bus, collegamento dell'autenticazione, sink Shell/OSD, interfaccia del centro notifiche e cronologia durevole sono da fare. Aurea Terminal è il primo produttore, solo tramite il contratto (nessun provider ancora collegato). Vedi `docs/architecture/AUREA-NOTIFICATION-SERVICE.md` e la sua controparte italiana. I test unitari del crate sono passati nella sandbox di sviluppo; nessuna validazione CI, immagine o hardware.
