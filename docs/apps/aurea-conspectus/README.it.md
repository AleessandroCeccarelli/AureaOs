<!-- SPDX-License-Identifier: GPL-3.0-or-later -->
<!-- AureaOS — Conspectus -->
<!-- Copyright (C) 2026 Alessandro Ceccarelli -->

# Conspectus

Conspectus è il visualizzatore di AureaOS per documenti PDF, immagini e testo semplice, con stampa. Svolge il ruolo di Anteprima su macOS. *Conspectus* in latino significa "vista, sguardo d'insieme".

**Stato: solo fondamenta.** Esistono il nucleo indipendente dalla presentazione e il backend PDF, con test unitari. Non c'è ancora una finestra né la stampa. Nulla è verificato su AureaOS.

## Ambito

Conspectus apre un file, lo mostra, permette di muoversi al suo interno e di stamparlo. È prima di tutto un visualizzatore; la modifica arriva nelle fasi successive.

| Area | Obiettivo Roma 1.0 | Oggi |
|---|---|---|
| Apertura | Immagini (JPEG, PNG, BMP, TIFF, WebP, AVIF), PDF, testo semplice; il tipo si decide dal contenuto, non dal nome | Riconoscimento del tipo, decodifica immagini (tramite `aurea-media`) e caricamento del testo |
| Vista | Adatta alla pagina, adatta alla larghezza, dimensione reale, zoom 5 %–800 % a gradini, rotazione a quarti di giro, navigazione tra le pagine | Stato della vista presente (nessuna finestra) |
| PDF | Resa delle pagine, barra laterale con miniature, selezione e copia del testo, ricerca | La resa delle pagine funziona nel backend; il resto non è implementato |
| Stampa | Stampante, copie, carta, orientamento, scala, intervallo di pagine, fronte/retro | Impostazioni e validazione presenti; l'invio alla stampante no |
| Esporta | Salva come PDF, esporta un'immagine in un altro formato | Non implementato |
| Office | Anteprima in sola lettura di file Word, fogli di calcolo e presentazioni | Lettori Word, Excel e CSV funzionanti; impaginazione e presentazioni non iniziate |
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

File office, come anteprima in sola lettura. I lettori esistono in `aurea-conspectus-office` (43 test); trasformare ciò che leggono in pagine disegnabili (impaginazione) è il passo successivo, quindi per ora l'utente non vede nulla:

| Formato | Piano |
|---|---|
| Word (`.docx`) | **Il lettore funziona:** paragrafi, titoli (riconosciuti dal nome dello stile, quindi vanno anche i file Word tradotti), grassetto/corsivo/sottolineato/barrato, elenchi (puntati o numerati), tabelle, interruzioni di pagina, formato pagina e margini; immagini, grafici e disegni diventano segnaposto etichettati. Non letti: intestazioni, piè di pagina, note, commenti, caselle di testo, font e dimensioni definiti dagli stili. `.odt`: previsto |
| Fogli di calcolo (`.xlsx`, `.csv`) | **Il lettore funziona:** fogli visibili, testo condiviso e in linea, numeri mostrati col loro formato (decimali, percentuale, migliaia, date in ISO 8601), booleani, errori, larghezze delle colonne; le formule mostrano il risultato salvato da Excel e non vengono ricalcolate; celle unite, grafici e immagini non vengono mostrati. CSV: delimitatore indovinato, virgolette, UTF-8 o Latin-1. `.ods`: previsto |
| Presentazioni (`.pptx`, `.odp`) | Riconosciute; lettore non iniziato. Una diapositiva per pagina: testo, forme e immagini |
| File office con password | Stessa finestra della password del PDF; i pacchetti office cifrati richiedono un lavoro di decifratura a parte |

Va detto chiaramente all'utente: è un'*anteprima* il più fedele possibile, non Word né Excel. L'impaginazione può differire dall'originale e ciò che Conspectus non sa disegnare (macro, grafici complessi, alcuni font ed effetti) compare come segnaposto etichettato, mai scartato in silenzio. I formati binari storici (`.doc`, `.xls`, `.ppt`) non sono previsti. LibreOffice non è incluso né usato dietro le quinte, per la regola Rust-only e perché l'immagine non include applicazioni di terze parti.

Non si aprono, per scelta: video e audio (Visio e una futura app audio), archivi e altri file binari. Questi file ricevono un semplice messaggio "tipo di file non supportato" e non vengono mai mostrati come testo illeggibile.

## Architettura

- `Aurea-Conspectus/aurea-conspectus-core` — nessuna finestra, renderer o stampante. Riconoscimento del tipo di file, documenti immagine e testo, stato della vista (pagina, zoom, rotazione), impostazioni di stampa e intervalli di pagine.
- `Aurea-Conspectus/aurea-conspectus-pdf` — il backend PDF. Implementa il contratto `PageSource` del nucleo (numero di pagine, dimensione, resa di una pagina a una scala) ed è l'unico crate che conosce `hayro`. Le pagine sono limitate a 64 megapixel e 16384 pixel per lato.
- `Aurea-Conspectus/aurea-conspectus-office` — legge file CSV, Excel e Word in un modello semplice (fogli di celle formattate; paragrafi, tabelle, segnaposto). Non esegue mai macro, non segue collegamenti, non carica dati esterni. I pacchetti sono limitati a 256 MiB e ogni parte a 128 MiB dopo la decompressione; un foglio può avere 4 milioni di celle; le dichiarazioni di entità XML sono ignorate, quindi le "bombe di entità" non crescono.
- Previsti: un crate backend di stampa e il crate dell'applicazione Wayland nativa. Dipendono dal nucleo, mai il contrario.
- Le immagini usano il decoder `aurea-media` esistente con i suoi limiti; la decodifica gira su un worker, mai sul thread dell'interfaccia.

### Decisioni registrate

- **Solo Rust.** Il lettore PDF deve essere in Rust. Le soluzioni che incapsulano librerie C o C++ (PDFium, MuPDF) non sono considerate. Un renderer Rust puro come `hayro` (0.10.0, Apache-2.0 OR MIT, nessun codice unsafe, solo CPU) è il candidato scelto.

  **Valutazione del 30 dicembre 2026 (programma di prova fuori dal repository, build release, sandbox x86_64):** tre PDF generati (un file ReportLab di tre pagine con testo accentato, forme vettoriali e trasparenze; una pagina pdfLaTeX con formule; una pagina LibreOffice con grassetto/corsivo e tabella) si sono aperti in meno di 0,2 ms e resi al 150 % in 3–7 ms a pagina. Testo, accenti, simbolo dell'euro, formule, tabelle, trasparenze e riempimenti vettoriali risultavano corretti. **Non ancora provati:** file scansionati (solo immagini), file cifrati, testo CJK, moduli e annotazioni, file molto grandi e velocità sul Lenovo 330-15AST. Il backend resta dietro il contratto di sorgente-pagine, così può essere sostituito.
- **Stampa:** si prevede di produrre un PDF e consegnarlo a CUPS, in linea con lo strumento di gestione stampanti previsto. L'elenco delle stampanti e le code appartengono a quello strumento, non a Conspectus.
- **Controlli onesti.** Un controllo il cui servizio manca (nessuna stampante, nessun backend PDF) non viene mostrato come funzionante.
- **Localizzazione e aspetto.** Ogni testo per l'utente passa dal catalogo di localizzazione; la finestra segue tema e font di AureaOS. Il nucleo non contiene testi per l'utente a parte il `Display` degli errori, che l'applicazione deve mappare su voci del catalogo.

## Test

`aurea-conspectus-core/tests/core/` (35): riconoscimento, immagine, testo, vista, stampa, pagine raster. `aurea-conspectus-pdf/tests/pdf/` (11): apertura e resa di PDF costruiti dentro i test, e PDF protetti da password (AES-128, AES-256, solo password del proprietario).
