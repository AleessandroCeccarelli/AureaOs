# Aurea Terminal

> Applicazione Wayland nativa con chrome a tema, menu, palette comandi e ricerca. Pubblicazione dei menu alla Shell e il lato Shell della pubblicazione dell'aspetto sono ancora aperti — vedi Stato.

## Presentazione

Aurea Terminal è il terminale nativo di AureaOS. È progettato per offrire un ambiente da riga di comando moderno, integrato con il desktop e coerente con l'identità visiva e tecnica del sistema.

L'obiettivo è combinare la continuità d'uso dei terminali Unix con un'esperienza grafica curata, accessibile e affidabile. L'interfaccia, i menu e le interazioni sono documentati in [Applicazione nativa](#applicazione-nativa).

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
- Il gestore delle schede è un componente backend indipendente dalla UI; la finestra nativa disegna la barra delle schede sopra di esso (vedi Applicazione nativa). Le animazioni delle schede non sono implementate.
- Navigazione della cronologia con freccia su/giù: i risultati sono filtrati dal testo iniziale e il testo digitato viene ripristinato tornando in fondo. Con una riga vuota si naviga tutta la cronologia.
- Ricerca esplicita nella cronologia della scheda, con risultati dal più recente e limite massimo di 200 elementi per richiesta.
- Appunti: la selezione della griglia visibile e dello scrollback viene estratta dal modello Screen e offerta come testo UTF-8 attraverso il percorso Wayland standard (data-device); l'incolla è richiesta con lo stesso percorso standard e consegnata alla scheda che l'ha chiesta, con la modalità bracketed-paste della shell. Il Terminale è soltanto un client della Clipboard di sistema: non implementa clipboard, cronologia o politica dei permessi propri, e il comportamento della Clipboard è gestito e fatto evolvere dal servizio di sistema.
- Il completamento locale usa limiti di scansione e non esegue mai i suggerimenti. Il motore è sincrono: l'integrazione grafica dovrà invocarlo su un worker, non nel ciclo eventi del compositor.
- Il completamento nativo Bash/Zsh/Fish non è ancora implementato; le forme quotate o con escape restano demandate a un futuro adapter shell isolato.

- Preferenze applicazione validate: dimensione carattere (8–32 pt), scrollback (fino a 100.000 righe), forma e lampeggio del cursore, copia automatica alla selezione e conferma prima di chiudere una sessione con processi attivi. I valori hanno default prudenti e i limiti vengono applicati prima di accettare una modifica.
- Le preferenze condivise possono essere passate al gestore quando si crea una scheda: il budget di scrollback viene acquisito dalla nuova sessione. Le modifiche successive valgono per le schede create in seguito; non ridimensionano silenziosamente la memoria delle schede già aperte.
- Il modulo definisce il modello e la validazione delle preferenze. Il pannello Preferenze (`Ctrl+,`) lo modifica; le preferenze sono salvate in `$XDG_CONFIG_HOME/aureaos/terminal.conf` (`chiave=valore`; voci sconosciute o fuori intervallo vengono ignorate, un file danneggiato significa valori predefiniti).

- Catalogo semantico dei comandi per i menu File, Modifica, Vista e Ricerca, con chiavi di localizzazione invece di etichette fissate nel backend.
- Mappa scorciatoie configurabile: Nuova scheda `Ctrl+Shift+T`, Chiudi scheda `Ctrl+Shift+W`, Copia `Ctrl+C` (con una selezione; altrimenti resta l'interruzione della shell) / `Ctrl+Insert` / `Ctrl+Shift+C`, Incolla `Ctrl+V` / `Shift+Insert` / `Ctrl+Shift+V`, Trova `Ctrl+Shift+F`, Pulisci scrollback `Ctrl+Shift+K`, scheda successiva `Ctrl+Tab`, precedente `Ctrl+Shift+Tab`, dimensione carattere `Ctrl++` / `Ctrl+-` / `Ctrl+0`, schermo intero `F11`.
- Le combinazioni vengono risolte in comandi semantici, non eseguono direttamente operazioni UI. I conflitti vengono rifiutati senza modificare la mappa precedente. Super resta riservato al desktop e `Ctrl+C` senza Shift continua a essere inviato alla shell come interruzione.
- Il catalogo e la mappa sono componenti backend; i menu, la palette comandi e le scorciatoie della finestra li usano. Non esiste ancora una schermata per personalizzare le scorciatoie.

- Dispatcher unico dei comandi: menu, scorciatoie e futura command palette possono usare lo stesso ingresso semantico. Il runtime esegue creazione/chiusura schede, navigazione ciclica, pulizia scrollback e variazioni della dimensione carattere; restituisce effetti tipizzati per le operazioni che appartengono alla finestra grafica.
- I comandi copia e incolla copiano la selezione della scheda attiva (anche se include lo scrollback) e richiedono l'incolla tramite il percorso Wayland standard; il testo incollato raggiunge il PTY con bracketed paste.
- La ricerca dell'output attivo è esposta tramite il dispatcher e il modello Screen; la finestra offre la barra di ricerca con evidenziazione delle corrispondenze, contatore e navigazione.
- Le variazioni font aggiornano il modello delle preferenze con passi di 1 pt e limiti 8–32 pt e la finestra le applica subito. Le modifiche vengono salvate automaticamente.

- Nuovo crate applicativo `aurea-terminal-app`: controller indipendente dal toolkit per una finestra Terminal. Coordina schede, scorciatoie, preferenze, snapshot di rendering, selezione e viewport per scheda, ricerca e bridge Clipboard. Non possiede il rendering né il ciclo di vita Wayland.
- Le richieste di incolla sono associate alla scheda che le ha originate e consegnate solo se quella sessione esiste ancora, evitando che il testo finisca in una scheda diversa dopo un cambio di focus.
- Il controller espone snapshot e stato all'adattatore Wayland, che possiede finestra e rendering.

## Come si usa

1. **Schede.** Usa il pulsante rotondo "+", `Ctrl+Shift+T` oppure File ▸ New tab; cambia scheda con un clic o con `Ctrl+Tab`; chiudi con la × sulla scheda o con `Ctrl+Shift+W`.
2. **Comandi.** Scrivi nell'area del terminale come in qualsiasi terminale Linux; la shell è la tua shell utente configurata.
3. **Seleziona e copia.** Trascina con il mouse (doppio e triplo clic selezionano una parola e una riga); trascinando oltre il bordo la vista continua a scorrere, quindi sono possibili selezioni molto lunghe. Copia con `Ctrl+C` (copia e toglie la selezione; senza selezione interrompe il comando, come in Windows Terminal), `Ctrl+Insert` o `Ctrl+Shift+C`; incolla con `Ctrl+V`, `Shift+Insert` o `Ctrl+Shift+V`. Il tasto destro apre un menu (Copia, Incolla, Trova, Pulisci scrollback). Non esiste l'incolla con il tasto centrale, per scelta: AureaOS segue gli appunti di Windows.
4. **Cerca e naviga.** `Ctrl+Shift+F` apre Cerca; `Ctrl+Shift+Su/Giù` salta tra i prompt; la rotella e la scrollbar scorrono lo scrollback.
5. **Altro.** `Ctrl+Shift+P` apre la palette comandi, `Ctrl+,` le preferenze, `Ctrl`+clic apre un link.

La tabella completa delle scorciatoie è in [Applicazione nativa](#applicazione-nativa). Le funzioni non ancora pronte sono elencate alla fine di quella sezione.

## Struttura della documentazione

La documentazione di ogni applicazione AureaOS vive in `docs/apps/<nome-app>/` e viene mantenuta in italiano e inglese. Questa cartella conterrà anche guide operative e note specifiche dell'applicazione quando saranno necessarie.

## Applicazione nativa

Il crate `aurea-terminal-wayland` è il client Wayland nativo (application id `org.aureaos.Terminal`, eseguibile `aurea-terminal`). È un normale client senza privilegi, costruito direttamente su `wayland-client` e `wayland-protocols` con xkbcommon (nessun client toolkit), e non possiede DRM/KMS né parti interne del compositor. Pilota `aurea-terminal-app` e disegna con una pipeline CPU di proprietà Aurea su buffer in memoria condivisa.

### Finestra e aspetto

- **Barra del titolo del compositor.** La barra del titolo e i tre controlli finestra restano al compositor (decorazioni lato server). L'applicazione disegna tutto ciò che sta sotto.
- **Chrome nell'area client (due righe).** Una riga menu (File, Edit, View, Tabs, Help e un pulsante rotondo "nuova scheda") e una riga schede (icona di Aurea Terminal, titolo, pulsante di chiusura; la scheda attiva ha gli angoli superiori arrotondati e una sottolineatura d'accento). I colori arrivano dai token di Human Interfaces tramite `TerminalPalette`; i simboli sono le icone Fluent di `Aurea-Design`, rasterizzate da SVG. Per l'interfaccia si usa il font proporzionale di sistema, per la griglia del terminale un font a spaziatura fissa.
- **Area del terminale.** Scura, con margine interno e una scrollbar sottile.
- **Aspetto.** Palette chiara e scura. L'host collega `aurea-appearance-client`, che segue il portale XDG Settings (`org.freedesktop.appearance` `color-scheme`/`contrast`, lo stesso canale di GTK, Qt e Flatpak) e riprova finché compare. **AureaOS non pubblica ancora questa impostazione sul portale, quindi la finestra resta chiara finché non lo farà la Shell.**
- **HiDPI.** Scala intera dell'output: chrome, icone, font, overlay e griglia sono disegnati alla risoluzione del dispositivo e la scala del buffer è impostata sulla superficie, così il compositor non ingrandisce l'immagine.

### Interazione

- **Menu** a tendina sotto la riga menu, con i suggerimenti delle scorciatoie letti dalla mappa reale; si chiudono con Esc o con un clic fuori.
- **Palette comandi** (`Ctrl+Shift+P`): ricerca fuzzy sul catalogo semantico dei comandi.
- **Cerca** (`Ctrl+Shift+F`): evidenzia ogni corrispondenza nell'output e nello scrollback, con contatore e navigazione avanti/indietro. Tre opzioni nella barra: maiuscole/minuscole (`Alt+C`), parola intera (`Alt+W`) ed espressione regolare (`Alt+R`); una regex non valida colora il contatore con il colore critico del tema. `F3` / `Maiusc+F3` passano alla corrispondenza successiva o precedente anche a barra chiusa; l'ultima ricerca e le opzioni vengono ricordate.
- **Rinomina scheda** (Schede ▸ Rename tab, oppure doppio clic sulla scheda): il nome scelto ha la precedenza sul titolo impostato dal programma; un nome vuoto lo ripristina. I nomi vivono finché la scheda esiste.
- **Aiuto.** Il menu Aiuto apre la palette, la finestra con **tutte le scorciatoie** (lette dalla mappa attiva, scorre con Su/Giù) e la scheda **Informazioni su**. Voci a due stati, come Sola lettura, mostrano un segno di spunta.
- **Pannello Preferenze** (`Ctrl+,` oppure File ▸ Preferences): dimensione font, stile e lampeggio del cursore, copia alla selezione, conferma prima di chiudere un processo in esecuzione, schema colori. Si usa da tastiera (Su/Giù, Invio per cambiare, Maiusc+Invio per tornare indietro, Esc per chiudere) e modifica il modello di preferenze condiviso; ogni modifica è salvata in `$XDG_CONFIG_HOME/aureaos/terminal.conf` (scrittura atomica) e ripristinata all'avvio successivo.
- **Selezione e scrollback.** La selezione è evidenziata; trascinando oltre il bordo superiore o inferiore la vista scorre, così una selezione può coprire molto più di una schermata. Copia e incolla usano solo il percorso Wayland standard (data-device) gestito dalla Clipboard di sistema: il Terminale ne è soltanto un client.
- **Password.** Quando la shell attende una password senza eco, viene disegnato un asterisco bianco (colore del testo del terminale) per ogni carattere digitato.
- **Schemi colori.** Aurea (segue il tema chiaro/scuro di sistema e i token AureaOS), Campbell, Solarized Dark e Solarized Light, scelti nelle preferenze o a rotazione da Visualizza ▸ Cambia schema colori. Lo schema sostituisce i colori della tela (sfondo, testo, cursore, selezione e i 16 colori ANSI); la cornice della finestra continua a seguire il tema di sistema. Salvato come `color_scheme=` in `terminal.conf`.
- **Cursore.** Barra, blocco o sottolineato secondo le preferenze; lampeggia quando la finestra ha il focus ed è un blocco vuoto quando non lo ha.
- **Link.** Gli URL (`http`, `https`, `file`, `mailto`) nell'output vengono sottolineati tenendo premuto `Ctrl` sopra di essi e `Ctrl`+clic li apre con il gestore predefinito del desktop. I link dichiarati dalle applicazioni con OSC 8 (`ls --hyperlink`, `gcc`, `rg`…) coprono l'intera etichetta e prevalgono su un URL scritto nel testo; sono accettati solo destinazioni `http`, `https`, `file` e `mailto` e nulla si apre senza un `Ctrl`+clic esplicito. Poiché l'etichetta può differire dalla destinazione, un link OSC 8 va trattato come un link in un messaggio. Con un link sotto il puntatore e `Ctrl` premuto viene richiesto il cursore a manina tramite `wp_cursor_shape_v1`; un compositor senza quel protocollo mantiene il proprio cursore (il compositor di AureaOS ora lo offre, non ancora verificato su una sessione reale).
- **Navigazione tra i prompt.** Con i marcatori di integrazione shell (OSC 133;A), `Ctrl+Shift+Su` / `Ctrl+Shift+Giù` (o Vista ▸ Previous/Next prompt) saltano tra i prompt nello scrollback. Una shell che non emette il marcatore non ha nulla a cui saltare.
- **Notifica di comando lungo.** Con i marcatori 133;C/D, un comando durato 10 secondi o più e terminato mentre la finestra o la scheda non erano osservate viene segnalato tramite il contratto condiviso `NotificationProvider` ("Command finished", oppure "Command failed" con lo stato di uscita). L'host collega il crate condiviso `aurea-notification-client` (standard `org.freedesktop.Notifications` sul bus di sessione); la notifica arriva al servizio di sistema, che però **non mostra ancora le notifiche** (sink di presentazione in arrivo). Vedi [Servizio notifiche AureaOS](../../it/ARCHITETTURA-SERVIZIO-NOTIFICHE.md).

- **Lingua.** Menu, palette comandi, preferenze, segnaposto di ricerca/palette e notifica di comando lungo usano il catalogo condiviso di AureaOS (`TerminalText` in `aurea-human-interfaces`) nella lingua della sessione (`LC_ALL`/`LC_MESSAGES`/`LANG`): italiano, inglese, tedesco, francese, spagnolo, portoghese; le altre lingue ricadono sull'inglese. I nomi dei tasti nelle scorciatoie restano invariati.

### Scorciatoie da tastiera

| Azione | Scorciatoia |
|---|---|
| Nuova scheda / Chiudi scheda | `Ctrl+Shift+T` / `Ctrl+Shift+W` |
| Scheda successiva / precedente | `Ctrl+Tab` / `Ctrl+Shift+Tab` |
| Copia / Incolla | `Ctrl+C` (selezione) o `Ctrl+Insert` / `Ctrl+V` o `Shift+Insert`; valgono anche `Ctrl+Shift+C` / `Ctrl+Shift+V` |
| Cerca / avanti / indietro | `Ctrl+Shift+F` / `F3` / `Maiusc+F3` |
| Palette comandi | `Ctrl+Shift+P` |
| Preferenze | `Ctrl+,` |
| Prompt precedente / successivo | `Ctrl+Shift+Su` / `Ctrl+Shift+Giù` |
| Dimensione font | `Ctrl++` / `Ctrl+-` / `Ctrl+0` |
| Svuota scrollback | `Ctrl+Shift+K` |
| Schermo intero | `F11` |
| Apri link | `Ctrl`+clic |

`Ctrl+C` senza Shift continua ad arrivare alla shell come interruzione e `Super` resta riservato al desktop.

### Identità AureaOS nella shell

L'immagine Live imposta il nome host `aureaos` e installa `/etc/profile.d/aurea-prompt.sh`, così il prompt interattivo di bash mostra `[utente@AureaOS cartella]$` invece del nome della distribuzione di base. Lo stesso file emette i marcatori OSC 133 usati dalla navigazione tra prompt e dalle notifiche di comando lungo. Queste modifiche sono in `tools/iso/fedora/config.sh` e richiedono di ricostruire l'immagine per avere effetto.

### Struttura del codice (`aurea-terminal-wayland`)

Un file, una responsabilità; ogni cartella ha un manager (`mod.rs`) che ne collega le parti: `host/` (oggetti Wayland), `view/` (controller di presentazione), `chrome/` (righe menu e schede, canvas, icone), `overlay/` (palette, cerca, preferenze), `dropdown/` (menu), `links/` (rilevamento e apertura URL), `notify/` (notifiche di comando lungo), `font_backend/` (font del terminale e dell'interfaccia), `input/`. Geometria, tema, render plan, renderer CPU, politica dei buffer SHM e pipeline dei frame restano moduli separati.

### Motore tipografico

Una composizione di proprietà Aurea di HarfRust (shaping), Skrifa (parsing e metriche dei font) e Swash (rasterizzazione dei glifi) è integrata dietro un modulo privato `font_backend`, così nessun tipo di terze parti raggiunge il renderer o un'API pubblica. Vedi [Aurea Terminal Text Rendering](../../architecture/AUREA-TERMINAL-TEXT-RENDERING.md).

### Ancora da fare

- Pubblicare il menu dell'applicazione alla Shell (non esiste ancora un trasporto; il modello canonico è `ApplicationMenuBar::standard` in `aurea-desktop-api`).
- Una schermata impostazioni usabile con il puntatore.
- Il lato Shell del canale di aspetto: un backend del portale Settings che pubblichi la scelta chiaro/scuro della sessione (il controller di aspetto della Shell non è ancora alimentato dal tema delle Impostazioni).
- Integrazione con l'accessibilità, transizioni di apertura/chiusura finestra da parte del compositor.
- Verifica su una sessione AureaOS reale e su hardware.

## Stato e verifiche

Livello di evidenza: **implementato nel sorgente e verificato con test unitari; non ancora integrato con i servizi di sistema indicati sopra e non verificato su AureaOS.** I test unitari dei crate toccati sono stati eseguiti in una sandbox di sviluppo senza interfaccia grafica (con alcuni screenshot del chrome sotto un compositor Wayland headless); i risultati della CI, l'immagine Live, QEMU e l'hardware fisico sono evidenze separate e qui non sono dichiarati. Lo sviluppo avviene direttamente su `main`.
