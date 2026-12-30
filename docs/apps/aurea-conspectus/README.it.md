<!-- SPDX-License-Identifier: GPL-3.0-or-later -->
<!-- AureaOS — Conspectus -->
<!-- Copyright (C) 2026 Alessandro Ceccarelli -->

# Conspectus

Conspectus è il visualizzatore di AureaOS per documenti PDF, immagini e testo semplice, con stampa. Svolge il ruolo di Anteprima su macOS. *Conspectus* in latino significa "vista, sguardo d'insieme".

**Stato: solo fondamenta.** Esiste il nucleo indipendente dalla presentazione, con test unitari. Non c'è ancora una finestra, né un lettore PDF, né la stampa. Nulla è verificato su AureaOS.

## Ambito

Conspectus apre un file, lo mostra, permette di muoversi al suo interno e di stamparlo. È prima di tutto un visualizzatore; la modifica arriva nelle fasi successive.

| Area | Obiettivo Roma 1.0 | Oggi |
|---|---|---|
| Apertura | Immagini (JPEG, PNG, BMP, TIFF, WebP, AVIF), PDF, testo semplice; il tipo si decide dal contenuto, non dal nome | Riconoscimento del tipo, decodifica immagini (tramite `aurea-media`) e caricamento del testo |
| Vista | Adatta alla pagina, adatta alla larghezza, dimensione reale, zoom 5 %–800 % a gradini, rotazione a quarti di giro, navigazione tra le pagine | Stato della vista presente (nessuna finestra) |
| PDF | Resa delle pagine, barra laterale con miniature, selezione e copia del testo, ricerca | Non implementato; il backend non è ancora scelto nel codice |
| Stampa | Stampante, copie, carta, orientamento, scala, intervallo di pagine, fronte/retro | Impostazioni e validazione presenti; l'invio alla stampante no |
| Esporta | Salva come PDF, esporta un'immagine in un altro formato | Non implementato |
| Modifica (dopo) | Annotare, evidenziare, compilare moduli, firmare, ritagliare, regolare i colori, riordinare o unire pagine | Non iniziato |

Fuori ambito: formati office (Word, fogli di calcolo, presentazioni), video e audio (spettano a Visio e a una futura app audio).

## Architettura

- `Aurea-Conspectus/aurea-conspectus-core` — nessuna finestra, renderer o stampante. Riconoscimento del tipo di file, documenti immagine e testo, stato della vista (pagina, zoom, rotazione), impostazioni di stampa e intervalli di pagine.
- Previsti: un crate backend PDF dietro un piccolo contratto di sorgente-pagine, un crate backend di stampa e il crate dell'applicazione Wayland nativa. Dipendono dal nucleo, mai il contrario.
- Le immagini usano il decoder `aurea-media` esistente con i suoi limiti; la decodifica gira su un worker, mai sul thread dell'interfaccia.

### Decisioni registrate

- **Solo Rust.** Il lettore PDF deve essere in Rust. Le soluzioni che incapsulano librerie C o C++ (PDFium, MuPDF) non sono considerate. Un renderer Rust puro come `hayro` (0.10.0, Apache-2.0 OR MIT, nessun codice unsafe, solo CPU) è il candidato scelto.

  **Valutazione del 30 dicembre 2026 (programma di prova fuori dal repository, build release, sandbox x86_64):** tre PDF generati (un file ReportLab di tre pagine con testo accentato, forme vettoriali e trasparenze; una pagina pdfLaTeX con formule; una pagina LibreOffice con grassetto/corsivo e tabella) si sono aperti in meno di 0,2 ms e resi al 150 % in 3–7 ms a pagina. Testo, accenti, simbolo dell'euro, formule, tabelle, trasparenze e riempimenti vettoriali risultavano corretti. **Non ancora provati:** file scansionati (solo immagini), file cifrati, testo CJK, moduli e annotazioni, file molto grandi e velocità sul Lenovo 330-15AST. Il backend resta dietro il contratto di sorgente-pagine, così può essere sostituito.
- **Stampa:** si prevede di produrre un PDF e consegnarlo a CUPS, in linea con lo strumento di gestione stampanti previsto. L'elenco delle stampanti e le code appartengono a quello strumento, non a Conspectus.
- **Controlli onesti.** Un controllo il cui servizio manca (nessuna stampante, nessun backend PDF) non viene mostrato come funzionante.
- **Localizzazione e aspetto.** Ogni testo per l'utente passa dal catalogo di localizzazione; la finestra segue tema e font di AureaOS. Il nucleo non contiene testi per l'utente a parte il `Display` degli errori, che l'applicazione deve mappare su voci del catalogo.

## Test

`Aurea-Conspectus/aurea-conspectus-core/tests/core/` (31): riconoscimento, immagine, testo, vista e stampa.
