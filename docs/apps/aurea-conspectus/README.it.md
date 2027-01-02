<!-- SPDX-License-Identifier: GPL-3.0-or-later -->
<!-- AureaOS — Conspectus -->
<!-- Copyright (C) 2026 Alessandro Ceccarelli -->

# Conspectus

Conspectus è il visualizzatore di AureaOS per documenti PDF, immagini e testo semplice, con stampa. Svolge il ruolo di Anteprima su macOS. *Conspectus* in latino significa "vista, sguardo d'insieme".

**Stato: prima finestra.** Esistono il nucleo, il backend PDF, le operazioni sulle pagine, la logica del visualizzatore e una prima finestra che apre un PDF (con la scheda password per i file protetti), tutti con test. La stampa c'è ma non è provata con un CUPS reale, e Word, Excel, testo e immagini non si vedono ancora nella finestra. Nulla è verificato su AureaOS.

## Ambito

Conspectus apre un file, lo mostra, permette di muoversi al suo interno e di stamparlo. È prima di tutto un visualizzatore; la modifica arriva nelle fasi successive.

| Area | Obiettivo Roma 1.0 | Oggi |
|---|---|---|
| Apertura | Immagini (JPEG, PNG, BMP, TIFF, WebP, AVIF), PDF, testo semplice; il tipo si decide dal contenuto, non dal nome | Riconoscimento del tipo, decodifica immagini (tramite `aurea-media`) e caricamento del testo |
| Vista | Adatta alla pagina, adatta alla larghezza, dimensione reale, zoom 5 %–800 % a gradini, rotazione a quarti di giro, navigazione tra le pagine | Stato della vista presente (nessuna finestra) |
| PDF | Resa delle pagine, barra laterale con miniature, selezione e copia del testo, ricerca | La resa delle pagine funziona nel backend; il resto non è implementato |
| Stampa | Stampante, copie, carta, orientamento, scala, intervallo di pagine, fronte/retro | Impostazioni e validazione presenti; l'invio alla stampante no |
| Esporta | Salva come PDF, esporta un'immagine in un altro formato | Non implementato |
| Office | Anteprima in sola lettura di file Word, fogli di calcolo e presentazioni | Word, Excel e CSV vengono letti e impaginati come pagine PDF; manca la finestra; presentazioni non iniziate |
| Modifica (dopo) | Annotare, evidenziare, compilare moduli, firmare, ritagliare, regolare i colori, riordinare o unire pagine | Non iniziato |

Fuori ambito: video e audio (spettano a Visio e a una futura app audio). I documenti office rientrano nell'ambito come anteprima in sola lettura, più avanti.

## File che Conspectus apre

Il tipo si decide dal contenuto del file, non dall'estensione. "Funziona" significa che il percorso di codice esiste ed è provato con test nella sandbox; nulla è verificato su AureaOS.

| Famiglia | Formato | Stato |
|---|---|---|
| Documenti | PDF (pagine, zoom, rotazione) | Il backend funziona (`aurea-conspectus-pdf`, `hayro`); manca la finestra. File protetti da password: Conspectus segnala che serve una password, l'applicazione la chiede e `open_with_password` apre il file (password giusta e sbagliata sono distinte, così la finestra può richiederla; la password non viene mai salvata né registrata). I file che limitano solo stampa o copia si aprono senza chiedere nulla. Moduli, annotazioni, selezione del testo e ricerca non sono implementati |
| Immagini | JPEG, PNG, BMP, TIFF, WebP | La decodifica funziona tramite `aurea-media` (solo la prima pagina per i TIFF multipagina) |
| Immagini | AVIF | Riconosciuto; la decodifica richiede la feature opzionale `heif` di `aurea-media`, spenta di default |
| Immagini | GIF (fotogramma fisso), HEIC/HEIF, ICO | Previsti; il servizio media non li decodifica ancora come immagini fisse |
| Immagini | GIF/WebP/APNG animati | Previsti; il servizio media ha un decoder di animazioni, Conspectus non lo usa ancora |
| Immagini | SVG | Previsto (renderer in Rust puro da scegliere) |
| Immagini | RAW delle fotocamere | Più avanti, tramite una libreria di sistema mantenuta dietro un adattatore |
| Testo | Testo semplice con qualsiasi estensione (log, codice sorgente, Markdown, JSON, CSV, file di configurazione) | Funziona: mostrato come testo, UTF-8 o Latin-1, fino a 16 MiB; il Markdown non viene reso |
| Testo | RTF | Candidato; da decidere |

File office, come anteprima in sola lettura. I lettori esistono in `aurea-conspectus-office` (43 test) e `aurea-conspectus-layout` (28 test) trasforma ciò che leggono in pagine PDF che il backend PDF disegna. La finestra dell'applicazione che collega le due cose non esiste ancora, quindi per ora l'utente non vede nulla:

| Formato | Piano |
|---|---|
| Word (`.docx`) | **Il lettore funziona:** paragrafi, titoli (riconosciuti dal nome dello stile, quindi vanno anche i file Word tradotti), grassetto/corsivo/sottolineato/barrato, elenchi (puntati o numerati), tabelle, interruzioni di pagina, formato pagina e margini; immagini, grafici e disegni diventano segnaposto etichettati. Non letti: intestazioni, piè di pagina, note, commenti, caselle di testo, font e dimensioni definiti dagli stili. `.odt`: previsto |
| Fogli di calcolo (`.xlsx`, `.csv`) | **Il lettore funziona:** fogli visibili, testo condiviso e in linea, numeri mostrati col loro formato (decimali, percentuale, migliaia, date in ISO 8601), booleani, errori, larghezze delle colonne; le formule mostrano il risultato salvato da Excel e non vengono ricalcolate; celle unite, grafici e immagini non vengono mostrati. CSV: delimitatore indovinato, virgolette, UTF-8 o Latin-1. `.ods`: previsto |
| Presentazioni (`.pptx`, `.odp`) | Riconosciute; lettore non iniziato. Una diapositiva per pagina: testo, forme e immagini |
| File office con password | Stessa finestra della password del PDF; i pacchetti office cifrati richiedono un lavoro di decifratura a parte |

Va detto chiaramente all'utente: è un'*anteprima* il più fedele possibile, non Word né Excel. L'impaginazione può differire dall'originale e ciò che Conspectus non sa disegnare (macro, grafici complessi, alcuni font ed effetti) compare come segnaposto etichettato, mai scartato in silenzio. I formati binari storici (`.doc`, `.xls`, `.ppt`) non sono previsti. LibreOffice non è incluso né usato dietro le quinte, per la regola Rust-only e perché l'immagine non include applicazioni di terze parti.

Non si aprono, per scelta: video e audio (Visio e una futura app audio), archivi e altri file binari. Questi file ricevono un semplice messaggio "tipo di file non supportato" e non vengono mai mostrati come testo illeggibile.

## Parità con Anteprima di macOS

Conspectus segue ciò che fa Anteprima su macOS, adattato ad AureaOS (temi, font e catalogo di localizzazione propri; solo Wayland). Lo stato è onesto: nessuna riga funziona ancora per una persona perché l'app non ha una finestra.

| Funzione di Anteprima | Obiettivo | Stato |
|---|---|---|
| Barra delle miniature | Roma 1.0 | Non iniziato |
| Provini | Dopo | Non iniziato |
| Indice | Roma 1.0 | Non iniziato |
| Zoom, adatta a larghezza/pagina, rotazione, navigazione pagine | Roma 1.0 | Stato di base fatto (`ViewState`); nessuna finestra |
| Apertura di PDF protetti da password | Roma 1.0 | Fatto nel backend PDF (la finestra password richiede la finestra dell'app) |
| Cerca nel documento | Roma 1.0 | Non iniziato |
| Selezione e copia del testo | Roma 1.0 | Non iniziato |
| Evidenzia, sottolinea, note | Roma 1.0 | Non iniziato |
| Annotazioni: forme, testo, schizzo, firma | Dopo | Non iniziato |
| Compilazione moduli | Dopo | Non iniziato |
| Ritaglio, regolazione colore e dimensione, alpha istantaneo (immagini) | Dopo | Non iniziato |
| Riordina, ruota, elimina, inserisci, unisci pagine | Roma 1.0 | Libreria fatta (`aurea-conspectus-pages`, 19 test); nessuna finestra né miniature da trascinare |
| Esporta in JPEG, PNG, TIFF, PDF; riduzione dimensione | Roma 1.0 | Non iniziato; "Salva come PDF" da qualunque documento tramite la crate layout è il percorso previsto |
| Cifratura PDF in esportazione | Dopo | Non iniziato |
| Presentazione | Dopo | Non iniziato |
| Condividi | Roma 1.0 | Non iniziato; passa dal servizio di condivisione della piattaforma |
| Stampa con anteprima e intervalli di pagine | Roma 1.0 | Validazione impostazioni fatta (`PrintSettings`, `PageRange`); backend CUPS e finestra non iniziati |
| Importa da scanner | Dopo | Non iniziato; usa gli scanner configurati nelle Impostazioni di Sistema (SANE) |

Stampanti e scanner **non** si gestiscono in Conspectus. CUPS (stampa) e SANE (scansione) si configurano nella sezione *Stampanti e scanner* delle Impostazioni di Sistema; Conspectus elenca i dispositivi lì configurati. L'anteprima con la barra spaziatrice nel file manager è una funzione a parte: [Quick Look](../../architecture/AUREA-QUICK-LOOK.md).

## Architettura

- `Aurea-Conspectus/aurea-conspectus-core` — nessuna finestra, renderer o stampante. Riconoscimento del tipo di file, documenti immagine e testo, stato della vista (pagina, zoom, rotazione), impostazioni di stampa e intervalli di pagine.
- `Aurea-Conspectus/aurea-conspectus-pdf` — il backend PDF. Implementa il contratto `PageSource` del nucleo (numero di pagine, dimensione, resa di una pagina a una scala) ed è l'unico crate che conosce `hayro`. Le pagine sono limitate a 64 megapixel e 16384 pixel per lato.
- `Aurea-Conspectus/aurea-conspectus-office` — legge file CSV, Excel e Word in un modello semplice (fogli di celle formattate; paragrafi, tabelle, segnaposto). Non esegue mai macro, non segue collegamenti, non carica dati esterni. I pacchetti sono limitati a 256 MiB e ogni parte a 128 MiB dopo la decompressione; un foglio può avere 4 milioni di celle; le dichiarazioni di entità XML sono ignorate, quindi le "bombe di entità" non crescono.
- `Aurea-Conspectus/aurea-conspectus-layout` — impagina documenti Word, cartelle di lavoro (CSV ed Excel) e testo semplice come pagine PDF. Il PDF è l'unica forma di scambio: le stesse pagine si vedono (backend PDF), si stampano (il PDF va a CUPS) e si salvano ("Salva come PDF" è il file stesso). Il testo è ricercabile e copiabile. Chi chiama fornisce i font (l'applicazione li prende dal servizio font di AureaOS; solo contorni TrueType, ancora niente `.otf`/CFF) e ogni parola che l'impaginazione scrive sulla pagina ("immagine", "grafico"), quindi nulla è scritto nel codice. Limiti: il testo giustificato è allineato a sinistra, le colonne delle tabelle sono tutte uguali, una riga di tabella più alta di una pagina viene tagliata, di una cella di foglio si mostra solo la prima riga e il testo più lungo è tagliato al bordo della cella, si incorporano font interi (file più grandi di un sottoinsieme) e una conversione si ferma a 5000 pagine e lo segnala.
- `Aurea-Conspectus/aurea-conspectus-pages` — operazioni sulle pagine dei PDF (`lopdf`, Rust puro): ruota, elimina, riordina, estrai, inserisci pagine di un altro documento e unisci. Una sola chiamata, `arrange`, copre riordino, eliminazione ed estrazione. L'albero delle pagine viene ricostruito piatto dopo che ogni pagina ha ricevuto dimensione e rotazione ereditate, quindi le pagine restano uguali; un'operazione rifiutata non cambia nulla. I file protetti si aprono con la password e vengono riscritti **senza** protezione (la cifratura in esportazione è una funzione a parte). Limiti: le annotazioni delle pagine spostate si conservano solo per quanto le conserva `lopdf`; i segnalibri (outline) non sono ancora rinumerati; nessuna gestione delle etichette di pagina. 19 test in `tests/pages/`, riletti con il vero renderer PDF.
- `Aurea-Conspectus/aurea-conspectus-viewer` — ciò che serve a una finestra tra documento e schermo, senza finestra né libreria di disegno: pagine impilate per lo scorrimento continuo (centrate, con spazio e margine, rotazione), scorrimento che resta dentro il contenuto, zoom che tiene ferma la pagina sotto il puntatore, cache delle pagine disegnate con limite in byte (esce la meno usata di recente; una versione alla scala più vicina fa da sostituta mentre si disegna quella giusta) e composizione di un fotogramma in pixel BGRA premoltiplicati, pronto per `aurea-app-window`. Tutto in pixel del dispositivo. 19 test in `tests/viewer/`. Limiti: una pagina per riga (niente ancora pagina singola o due pagine); niente testo, pulsanti o barra laterale, che richiedono lo strato condiviso di disegno dell'interfaccia, non ancora esistente.
- `Aurea-Conspectus/aurea-conspectus-app` — la finestra di Conspectus, costruita sul modello condiviso `aurea-app-window` (finestra e backend Wayland) e su `aurea-ui-paint` (disegno e testo), così condivide l'infrastruttura con ogni applicazione AureaOS. Binario `aurea-conspectus [file.pdf]`. Apre un PDF, un'immagine (JPEG, PNG, BMP, TIFF, WebP, AVIF), testo semplice, un file CSV, un documento Word (`.docx`) o Excel (`.xlsx`) a scorrimento continuo con una barra superiore (nome del file, "pagina / pagine", riduci/ingrandisci/chiudi quando la finestra disegna da sé la cornice, trascinamento per spostare, doppio clic per ingrandire). Le pagine si disegnano su un thread a parte e la finestra non le aspetta mai; i colori vengono dai token del tema AureaOS e seguono in tempo reale il chiaro/scuro di sistema; ogni parola viene dal catalogo di localizzazione (`ConspectusText`, sei lingue). Un PDF protetto mostra una scheda per la password (pallini, Invio per aprire, Esc per annullare, riga di password errata; il testo digitato viene azzerato dopo l'uso e mai registrato). Tasti: Spazio / Pag su / Pag giù / frecce scorrono e cambiano pagina, Home / Fine, Ctrl+più / Ctrl+meno / Ctrl+0 (dimensione reale) / Ctrl+8 (adatta alla larghezza) / Ctrl+9 (adatta alla pagina) per lo zoom, Ctrl+rotella zooma sul puntatore, Ctrl+R / Ctrl+L ruotano il documento, Ctrl+W / Ctrl+Q chiudono. 83 test in `tests/app/` (pagine, scorrimento, zoom, worker, tasti, scheda password, barra, apertura e prove a finestra intera con eventi e disegno); il binario è stato avviato anche su un Weston headless ed è rimasto attivo. **Non verificato:** tastiera e puntatore reali su un compositor vero, HiDPI, hardware AureaOS. Stampa: Ctrl+P apre una scheda di stampa sopra la pagina (Su/Giù scelgono la stampante, Tab passa da un controllo all'altro, Invio stampa, Esc annulla; copie, intervallo di pagine come `1-3, 5`, fronte e retro, orizzontale). Elenca le stampanti del sistema tramite l'API condivisa `aurea-print-client` e invia il documento come PDF a CUPS; un PDF protetto da password viene stampato da una copia non protetta fatta in memoria. Un'immagine si stampa come una pagina A4 ricavata da essa (`layout_image`: verticale o orizzontale secondo l'immagine, adattata dentro margini di 12,7 mm, centrata, proporzioni mantenute, trasparenza su bianco, pixel senza perdita); senza servizio di stampa la scheda dice che non è disponibile. Le stampanti di rete configurate in Impostazioni di Sistema compaiono nell'elenco con l'indicazione «in rete»; una che il servizio segnala non raggiungibile si vede ma non si può scegliere. La lingua arriva dalla sessione (`LC_ALL`, `LC_MESSAGES`, `LANG`, come nel Terminale e nella Shell; letta all'avvio, nessun cambio dal vivo perché il sistema non ha ancora un'API di lingua fra processi); ogni colore viene dai token del tema (un token mancante si disegna magenta e un test lo impedisce) e la trasparenza ridotta toglie velo e ombra delle schede; i contrasti elevati non sono ancora applicati perché il risolutore dei token ha solo i valori base chiaro e scuro. Un file trascinato sulla finestra si apre (il primo; mentre il trascinamento è sopra la finestra la pagina si oscura e una scheda dice «Rilascia per aprire»; si accettano solo file, tramite il modello di finestra condiviso). Ctrl+O chiede un file al sistema tramite `aurea-file-chooser-client` condiviso (portale XDG FileChooser, su un thread a parte così la finestra non aspetta; titolo e filtri seguono la lingua della sessione; annullare non cambia nulla e senza portale la barra lo dice). L'invio blocca la finestra finché il servizio risponde (socket locale, di norma immediato). **Non provata con un CUPS reale.** Carta: «Automatica» (la carta propria della stampante) oppure A4, A3, A5, Letter, Legal, proposti solo se la stampante scelta li elenca (Su/Giù/Sinistra/Destra o un clic li scorrono; cambiando stampante un formato che la nuova non ha viene tolto). Non fatto: scala diversa da «adatta», anteprima di stampa, avanzamento del lavoro. Testo, CSV, Word ed Excel vengono prima impaginati in pagine PDF (all'apertura, sul thread dell'interfaccia, quindi un file molto grande fa attendere la finestra), con la faccia primaria del catalogo e il suo grassetto e corsivo; il catalogo non ha ancora un ruolo monospazio, quindi il testo a spaziatura fissa usa la faccia normale. Le immagini si disegnano su bianco alla scala richiesta (pixel mediati in riduzione, interpolati in ingrandimento). Word ed Excel protetti da password dicono che la lettura non è ancora disponibile; PowerPoint è riconosciuto ma non mostrato. Limiti: nessun selettore di file (il file si passa da riga di comando), nessuna ricerca o selezione, nessuna barra delle miniature, nessuna annotazione, nessuna icona; font ed emoji arrivano solo dal servizio font di AureaOS (snapshot del catalogo di `aurea-font-client`, sostituito a caldo a ogni nuova generazione, con il ripiego di glifi ed emoji del sistema tramite il `TextRunManager` di `aurea-ui-paint`); la finestra non cerca mai font nelle cartelle e, senza il servizio, lo dice e si ferma. La preferenza di tipografia di sistema non è ancora applicata (si usa la faccia primaria del catalogo).
- Previsti: un crate backend di stampa (il crate dell'applicazione Wayland ora esiste). Dipendono dal nucleo, mai il contrario.
- Le immagini usano il decoder `aurea-media` esistente con i suoi limiti; la decodifica gira su un worker, mai sul thread dell'interfaccia.

### Decisioni registrate

- **Solo Rust.** Il lettore PDF deve essere in Rust. Le soluzioni che incapsulano librerie C o C++ (PDFium, MuPDF) non sono considerate. Un renderer Rust puro come `hayro` (0.10.0, Apache-2.0 OR MIT, nessun codice unsafe, solo CPU) è il candidato scelto.

  **Valutazione del 30 dicembre 2026 (programma di prova fuori dal repository, build release, sandbox x86_64):** tre PDF generati (un file ReportLab di tre pagine con testo accentato, forme vettoriali e trasparenze; una pagina pdfLaTeX con formule; una pagina LibreOffice con grassetto/corsivo e tabella) si sono aperti in meno di 0,2 ms e resi al 150 % in 3–7 ms a pagina. Testo, accenti, simbolo dell'euro, formule, tabelle, trasparenze e riempimenti vettoriali risultavano corretti. **Non ancora provati:** file scansionati (solo immagini), file cifrati, testo CJK, moduli e annotazioni, file molto grandi e velocità sul Lenovo 330-15AST. Il backend resta dietro il contratto di sorgente-pagine, così può essere sostituito.
- **Stampa:** si prevede di produrre un PDF e consegnarlo a CUPS, in linea con lo strumento di gestione stampanti previsto. L'elenco delle stampanti e le code appartengono a quello strumento, non a Conspectus.
- **Controlli onesti.** Un controllo il cui servizio manca (nessuna stampante, nessun backend PDF) non viene mostrato come funzionante.
- **Localizzazione e aspetto.** Ogni testo per l'utente passa dal catalogo di localizzazione; la finestra segue tema e font di AureaOS. Il nucleo non contiene testi per l'utente a parte il `Display` degli errori, che l'applicazione deve mappare su voci del catalogo.

## Test

`aurea-conspectus-core/tests/core/` (35): riconoscimento, immagine, testo, vista, stampa, pagine raster. `aurea-conspectus-pdf/tests/pdf/` (11): apertura e resa di PDF costruiti dentro i test, e PDF protetti da password (AES-128, AES-256, solo password del proprietario). `aurea-conspectus-layout/tests/layout/` (28): l'impaginazione viene disegnata con il vero backend PDF e si controllano i pixel (margini, formato pagina, titoli, elenchi, tabelle, allineamento, a capo, limite di pagine). Servono un font TrueType sulla macchina (Liberation, DejaVu o Noto); se manca, i test vengono saltati con un messaggio.
