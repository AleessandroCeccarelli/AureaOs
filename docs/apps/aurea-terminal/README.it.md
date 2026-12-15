# Aurea Terminal

> Documentazione backend/runtime — l'interfaccia grafica dell'applicazione è ancora in sviluppo.

## Presentazione

Aurea Terminal è il terminale nativo di AureaOS. È progettato per offrire un ambiente da riga di comando moderno, integrato con il desktop e coerente con l'identità visiva e tecnica del sistema.

L'obiettivo è combinare la continuità d'uso dei terminali Unix con un'esperienza grafica curata, accessibile e affidabile. L'interfaccia e i menu dell'applicazione saranno documentati qui quando il loro comportamento e la loro struttura saranno completati.

## Come lo abbiamo pensato

L'architettura è modulare: ogni componente ha una responsabilità precisa e non lega il modello del terminale al toolkit grafico o al compositor.

- **Core e sessione PTY**: avvio e gestione del processo shell, input/output asincroni e ridimensionamento.
- **VT**: interpretazione incrementale delle sequenze del terminale.
- **Screen**: griglia di celle, attributi, colori, scrollback, selezione, ricerca e metadati.
- **Runtime**: coordinamento tra sessione, parser e modello dello schermo.
- **Completion**: motore di completamento a provider, con confini di sicurezza espliciti.

## Funzioni presenti nell'architettura

- Avvio della shell configurata dall'utente, con fallback controllato.
- Gestione PTY e code I/O limitate, per evitare crescita incontrollata della memoria.
- Elaborazione non bloccante e a budget degli eventi ricevuti.
- Ridimensionamento della griglia e del PTY in base alla geometria.
- Input Unicode e codifica dei tasti, mantenendo Super riservato alle scorciatoie del desktop.
- Incolla con supporto alla modalità bracketed-paste.
- Parser VT incrementale, capace di ricevere sequenze divise tra più blocchi.
- Colori e attributi del testo, modalità alternate screen e scrollback con limiti di memoria.
- Ricerca nel testo prodotto dalla shell e nello scrollback, con risultati navigabili e coordinate indipendenti dal renderer; selezione ed esportazione del testo.
- Metadati OSC per titolo, nome, directory di lavoro e collegamenti ipertestuali. I collegamenti non vengono aperti automaticamente.
- Cronologia di sessione in memoria, limitata e con filtri prudenziali per evitare di conservare comandi che sembrano contenere segreti.
- Completamento locale di comandi e percorsi tramite provider.
- Suggerimenti dalla cronologia della singola scheda; ogni scheda mantiene il proprio archivio in memoria.
- Preferenze del completamento configurabili per sessione: suggerimenti in linea, completamento esplicito con Tab e cronologia attivabili separatamente. Il numero di candidati restituiti è limitato a un massimo di 64. È inoltre possibile cancellare la cronologia.
- Riordino delle schede: una scheda può essere spostata nella barra senza riavviare la shell; l'identità della sessione attiva resta invariata anche quando cambia posizione.
- Snapshot delle schede per la UI: il backend espone in ordine di visualizzazione ID stabile, titolo, nome icona, directory di lavoro, stato di uscita e indicatore della scheda attiva. I dati testuali sono copie possedute, così la UI può conservarli senza trattenere un prestito del runtime.
- Gestione backend delle schede: ogni scheda possiede un runtime indipendente (PTY, parser, schermo, cronologia e completamento), un identificatore stabile e uno stato attivo selezionabile.
- Limite esplicito di 16 sessioni per finestra; la creazione oltre il limite viene rifiutata senza alterare le schede esistenti.
- Chiusura controllata della scheda: se lo shutdown segnala un errore, la scheda resta gestita; chiudendo la scheda attiva viene selezionata quella successiva nella stessa posizione, oppure la precedente se era l'ultima.
- Il gestore esegue il polling di tutte le schede con un budget indipendente per ciascuna: anche le schede in background continuano a drenare l'output e una scheda rumorosa non può consumare il budget delle altre. Gli errori vengono restituiti per scheda, senza interrompere il polling delle successive.
- Il gestore delle schede è un componente backend indipendente dalla UI: la barra delle schede, i pulsanti e le animazioni non sono ancora dichiarati implementati.
- Navigazione della cronologia con freccia su/giù: i risultati sono filtrati dal testo iniziale e il testo digitato viene ripristinato tornando in fondo. Con una riga vuota si naviga tutta la cronologia.
- Ricerca esplicita nella cronologia della scheda, con risultati dal più recente e limite massimo di 200 elementi per richiesta.
- Ponte appunti nativo: la selezione della griglia visibile e quella che include lo scrollback possono essere estratte dal modello Screen e pubblicate come offerta MIME UTF-8 tramite il servizio Clipboard condiviso di AureaOS; il contenuto viene trasferito a blocchi limitati solo quando richiesto.
- Incolla dagli appunti: la richiesta restituisce uno stream asincrono; la raccolta del testo è limitata a 16 MiB e deve avvenire su un worker, mai nel ciclo eventi grafico. Il testo raccolto viene passato a `TerminalRuntime::paste`, che applica la modalità bracketed-paste della shell.
- Il ponte non aggira i permessi: se la lettura richiede consenso o è negata, l'errore viene restituito al frontend. La UI Shell deve gestire la richiesta di autorizzazione; non vengono concessi permessi implicitamente.
- Il ponte usa il provider in-process già condiviso con Shell e non crea una seconda clipboard, una cronologia parallela o un percorso Wayland alternativo.
- Il completamento locale usa limiti di scansione e non esegue mai i suggerimenti. Il motore è sincrono: l'integrazione grafica dovrà invocarlo su un worker, non nel ciclo eventi del compositor.
- Il completamento nativo Bash/Zsh/Fish non è ancora implementato; le forme quotate o con escape restano demandate a un futuro adapter shell isolato.

- Preferenze applicazione validate: dimensione carattere (8–32 pt), scrollback (fino a 100.000 righe), forma e lampeggio del cursore, copia automatica alla selezione e conferma prima di chiudere una sessione con processi attivi. I valori hanno default prudenti e i limiti vengono applicati prima di accettare una modifica.
- Le preferenze condivise possono essere passate al gestore quando si crea una scheda: il budget di scrollback viene acquisito dalla nuova sessione. Le modifiche successive valgono per le schede create in seguito; non ridimensionano silenziosamente la memoria delle schede già aperte.
- Il modulo definisce il modello e la validazione delle preferenze, non ancora la schermata grafica né il salvataggio persistente. Questi saranno collegati quando completeremo l'interfaccia e i menu.

- Catalogo semantico dei comandi per i menu File, Modifica, Vista e Ricerca, con chiavi di localizzazione invece di etichette fissate nel backend.
- Mappa scorciatoie configurabile: Nuova scheda `Ctrl+Shift+T`, Chiudi scheda `Ctrl+Shift+W`, Copia `Ctrl+Shift+C`, Incolla `Ctrl+Shift+V`, Trova `Ctrl+Shift+F`, Pulisci scrollback `Ctrl+Shift+K`, scheda successiva `Ctrl+Tab`, precedente `Ctrl+Shift+Tab`, dimensione carattere `Ctrl++` / `Ctrl+-` / `Ctrl+0`, schermo intero `F11`.
- Le combinazioni vengono risolte in comandi semantici, non eseguono direttamente operazioni UI. I conflitti vengono rifiutati senza modificare la mappa precedente. Super resta riservato al desktop e `Ctrl+C` senza Shift continua a essere inviato alla shell come interruzione.
- Il catalogo e la mappa sono backend: non esistono ancora menu grafici collegati né una schermata per personalizzare le scorciatoie.

- Dispatcher unico dei comandi: menu, scorciatoie e futura command palette possono usare lo stesso ingresso semantico. Il runtime esegue creazione/chiusura schede, navigazione ciclica, pulizia scrollback e variazioni della dimensione carattere; restituisce effetti tipizzati per le operazioni che appartengono alla finestra grafica.
- Gli adattatori Clipboard del dispatcher copiano la selezione della scheda attiva (anche con coordinate nello scrollback), richiedono l'incolla come stream non bloccante e consegnano il testo raccolto alla PTY tramite bracketed-paste. La raccolta deve restare su worker e gli errori di autorizzazione vengono propagati.
- La ricerca dell'output attivo è esposta al dispatcher tramite il modello Screen. Il pannello grafico dei risultati, l'evidenziazione e la navigazione dei match restano responsabilità della UI.
- Le variazioni font aggiornano il modello delle preferenze con passi di 1 pt e limiti 8–32 pt. Il salvataggio persistente e l'applicazione grafica immediata sono ancora da collegare.

- Nuovo crate applicativo `aurea-terminal-app`: controller indipendente dal toolkit per una finestra Terminal. Coordina schede, scorciatoie, preferenze, snapshot di rendering, selezione e viewport per scheda, ricerca e bridge Clipboard. Non possiede il rendering né il ciclo di vita Wayland.
- Le richieste Paste sono associate alla scheda che le ha originate. Lo stream viene raccolto su un worker e il risultato è consegnato solo alla sessione ancora esistente, evitando di incollare accidentalmente in una scheda diversa dopo un cambio di focus.
- Il controller espone snapshot e stato al futuro adapter grafico. Non è ancora una finestra nativa, una UI renderizzata o un menu operativo.

## Come si usa

Questa sezione sarà completata insieme all'interfaccia e ai menu definitivi. La documentazione operativa descriverà, con passaggi e scorciatoie verificate:

1. Apertura e chiusura del terminale e gestione delle schede.
2. Esecuzione dei comandi e interazione con la shell.
3. Copia, selezione e incolla tramite gli appunti di AureaOS.
4. Ricerca nel testo e navigazione nello scrollback.
5. Completamento dei comandi e dei percorsi.
6. Preferenze, aspetto, comportamento e scorciatoie da tastiera.
7. Gestione delle sessioni e dei processi.

Non vengono documentati comandi o voci di menu come disponibili finché non sono implementati nell'applicazione.

## Stato e verifiche

Lo sviluppo prosegue direttamente su `main`, in blocchi di implementazione coerenti. Le funzionalità descritte rappresentano le capacità presenti nei componenti del progetto, non una certificazione di collaudo finale. La verifica integrata, i test e le eventuali correzioni saranno eseguiti al completamento del blocco Terminal.

## Struttura della documentazione

La documentazione di ogni applicazione AureaOS vive in `docs/apps/<nome-app>/` e viene mantenuta in italiano e inglese. Questa cartella conterrà anche guide operative e note specifiche dell'applicazione quando saranno necessarie.


## Finestra nativa Wayland e presentazione grafica

Il crate `aurea-terminal-wayland` è l'host di presentazione Wayland nativo. Il suo manifest attuale fissa **Smithay Client Toolkit (SCTK) =0.20.0** e dipende da `aurea-terminal-screen`. Non dichiara ancora una dipendenza da `aurea-terminal-app`: il controller applicativo e l'host Wayland restano quindi componenti separati, ancora da integrare.

L'entry point eseguibile si connette al compositor Wayland, acquisisce le interfacce compositor/xdg-shell/SHM, crea una `xdg_toplevel`, gestisce il configure iniziale e presenta un buffer shared-memory con limiti espliciti. Il contenuto attualmente visibile è un primo frame statico con identità AureaOS, non l'output del terminale. La pipeline ISO compila e installa questo host come `/usr/bin/aurea-terminal` e registra `org.aureaos.Terminal.desktop` con l'icona canonica: consente di verificare apertura, decorazione, dimensionamento e chiusura della finestra Wayland, ma non costituisce ancora una shell interattiva. L'host è un normale client Wayland non privilegiato e non possiede DRM/KMS, libseat o API server-side di Smithay.

Il crate di presentazione contiene moduli separati per geometria, tema, layout, piano di rendering, renderer CPU, buffer SHM e pipeline dei frame. Sono fondamenta implementative, ma il percorso applicativo completo non è ancora collegato: `main.rs` disegna ancora il frame statico invece di consumare il controller applicativo, l'output PTY, il render plan e la frame pipeline. Restano da completare input, integrazione di shaping/rasterizzazione dei font, chrome completo della finestra, menu, schede e interazione terminale pronta all'uso.

Per i confini tecnici e la sequenza di implementazione, consulta [Aurea Terminal Implementation](../../architecture/AUREA-TERMINAL-IMPLEMENTATION.md). La direzione scelta per il rendering del testo è documentata separatamente in [Aurea Terminal Text Rendering](../../architecture/AUREA-TERMINAL-TEXT-RENDERING.md).

### Fondazione visiva e geometria

Il livello Wayland ora centralizza in moduli separati i token visivi e la geometria della finestra. La palette chiara/scura usa superfici neutre fredde, accento blu sobrio e un'area terminale scura ad alto contrasto; i ruoli colore comprendono anche i colori ANSI. Materiali finestra e tempi di movimento sono token condivisi, non effetti già renderizzati. La geometria distingue unità logiche e pixel fisici, gestisce il fattore HiDPI e ricava una griglia PTY mai nulla. Il renderer dovrà applicare questi contratti senza bloccare il dispatch Wayland.


La struttura della chrome è centralizzata in `layout.rs`: titlebar, menu, tab strip, dimensioni dei controlli, raggi e allocazione dell'area terminale. L'ordine dei menu è File, Edit, View, Tabs, Help. Sono contratti logici per il renderer, non controlli grafici già attivi.


Il modulo `render_plan.rs` collega lo snapshot immutabile dello screen model alla palette AureaOS e produce un piano di disegno limitato al viewport: righe con coordinate assolute, celle con colori e attributi risolti, celle wide/continuation preservate e cursore solo se visibile. Non rasterizza ancora i caratteri né crea buffer Wayland: shaping, emoji, composizione pixel e presentazione restano responsabilità del renderer.


Il modulo `software_renderer.rs` compone un frame RGBA CPU con limite di allocazione di 64 MiB, clipping, sfondi delle celle, copertura alpha dei glifi, decorazioni e cursore outline. La rasterizzazione dei caratteri è fornita tramite il contratto `GlyphRasterizer`: non abbiamo introdotto un font fittizio né scelto ancora un motore tipografico. Il prossimo passaggio dovrà collegare il servizio font/testo AureaOS o un backend di shaping e rasterizzazione compatibile, con fallback ed emoji a colori. Buffer SHM Wayland, chrome, ombre, blur, selezione e ricerca non sono ancora implementati.


Il modulo `shm_buffer.rs` definisce il ciclo di vita dei buffer condivisi: dimensioni e stride verificati, limite di 64 MiB, tre slot massimi, lease con generazione e rilascio solo alla callback corrispondente del compositor. Le richieste di redraw vengono accorpate mentre è pendente un frame callback. I formati iniziali sono ARGB8888 e XRGB8888; l'adattatore dovrà convertire esplicitamente l'ordine dei byte RGBA del renderer. Non sono ancora implementati creazione wl_shm/mmap, oggetti wl_buffer, attach/commit o listener Wayland.


La conversione `encode_frame` trasforma i pixel RGBA del renderer nell'ordine byte little-endian richiesto da Wayland SHM: BGRA per ARGB8888 e BGRX per XRGB8888. Verifica dimensioni e lunghezza prima di copiare. L'integrazione successiva userà `smithay-client-toolkit::shm::slot::SlotPool`, evitando un allocatore mmap/FD parallelo.


### Prima finestra Wayland nativa

È stato aggiunto `src/main.rs`, entry point eseguibile del crate: connessione Wayland, binding SCTK di compositor/xdg-shell/SHM, creazione di `xdg_toplevel`, app-id Aurea Terminal, configure iniziale, primo buffer SHM e commit. La prima superficie è intenzionalmente una base scura opaca con accento blu, non ancora la UI completa. Non è ancora collegata al render plan o al renderer CPU; mancano input, font, menu, schede, chrome Fluent client-side e riuso buffer production-ready. Nessuna build o esecuzione è stata effettuata in questo passaggio.


Il nuovo `frame_pipeline.rs` collega snapshot, viewport, palette di sistema/chiara/scura, render plan, renderer CPU e conversione SHM in un'unica pipeline tipizzata. Il backend tipografico resta iniettato: non è stato introdotto un rasterizzatore fittizio. L'host Wayland conserva ora il buffer SCTK e verifica `SlotPool::canvas` prima di riscriverlo; se il compositor lo sta ancora usando, crea un nuovo slot invece di sovrascrivere memoria attiva. La pipeline non è ancora invocata da `main.rs`, che presenta ancora il frame statico iniziale: manca la scelta e l'integrazione del motore font, poi il collegamento al controller PTY.


### Scelta del motore tipografico

È stata selezionata come backend tipografico una composizione di proprietà Aurea di HarfRust (shaping), Skrifa (parsing e metriche dei font) e Swash (rasterizzazione dei glifi, comprese le emoji a colori), con Fontique in valutazione per selezione e fallback dei font. COSMIC Text resta solo un riferimento di confronto. Il backend è isolato in un modulo privato `font_backend`, così nessun tipo di terze parti raggiunge il renderer o le API pubbliche. Prima dell'integrazione verrà evoluto il contratto temporaneo per glifo singolo in un'interfaccia per righe/run, capace di preservare shaping contestuale e immagini RGBA a colori. La dipendenza non è ancora stata aggiunta e il renderer non è ancora collegato al motore. Decisione e vincoli sono descritti in `docs/architecture/AUREA-TERMINAL-TEXT-RENDERING.md`.
