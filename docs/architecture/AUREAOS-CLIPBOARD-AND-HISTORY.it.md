<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# Architettura Clipboard e Cronologia di AureaOS

## Decisione

AureaOS adotta il modello di Clipboard di sistema comune a Windows e macOS: una sola selezione corrente per sessione desktop, esposta alle applicazioni tramite l'interfaccia standard della piattaforma. In AureaOS tale interfaccia è il protocollo Wayland data-device, implementato dal Compositor attraverso Smithay.

**Il Compositor Wayland è l'unico endpoint del Clipboard live.** Le applicazioni pubblicano selezioni MIME e richiedono rappresentazioni compatibili tramite il protocollo standard. Smithay mantiene lo stato della selezione corrente e instrada i trasferimenti. Le applicazioni non usano socket AureaOS privati, SDK Clipboard dedicati o provider paralleli.

Il Terminale è un normale client Wayland e usa lo stesso percorso di tutte le altre applicazioni.

## Comportamento richiesto

- Una sola selezione corrente per sessione desktop, gestita dal data-device Wayland di Smithay.
- Negoziazione MIME standard e trasferimenti limitati per i formati realmente supportati dalle applicazioni.
- Cancellazione dei trasferimenti quando la sorgente scompare o la selezione viene sostituita.
- Taglia elimina la selezione sorgente solo dopo la pubblicazione riuscita dell'offerta.
- Applicazioni native Wayland e Flatpak Wayland interoperano senza portali, socket, librerie o injection AureaOS.
- I controlli Human Interfaces possono uniformare i comandi Copia, Taglia e Incolla, ma non costituiscono un trasporto Clipboard alternativo.
- XWayland è un requisito di compatibilità separato e deve usare il bridge standard X11/Wayland.

## Confini di proprietà

**Smithay/Compositor possiede lo stato del protocollo della selezione live e instrada i trasferimenti.** La Shell gestisce il ciclo di vita della sessione, non una seconda copia della selezione. Le applicazioni possiedono i propri documenti e le proprie selezioni locali; il Compositor non modifica i documenti.

## Cronologia Clipboard: funzione separata e opzionale

La cronologia in stile Win+V non fa parte del contratto Clipboard di base. È una possibile funzione di prodotto separata, da progettare e approvare in futuro. Non deve essere una dipendenza del normale Copia/Incolla e non deve reintrodurre un secondo proprietario della selezione live o il vecchio protocollo IPC.

Un'eventuale implementazione futura dovrà definire esplicitamente attivazione, conservazione, esclusione dei contenuti sensibili/temporanei, cancellazione e integrazione con il Compositor. Fino a tale decisione, cronologia, persistenza e relativa UI sono fuori scope.

## Stato della migrazione

Il Terminale è stato scollegato dal bootstrap IPC privato e usa il data-device Wayland standard.

La Shell non crea più `ClipboardService`, non configura uno store di cronologia, non avvia il socket IPC autenticato, non collega l'amministrazione dei permessi Clipboard e non passa un provider al Compositor. Sono stati rimossi i moduli Shell dedicati alla sicurezza IPC e alle preferenze della cronologia.

Il Compositor non copia più le selezioni native in un provider AureaOS, non registra identificatori paralleli per i client Clipboard e non inoltra i trasferimenti di incolla a un broker privato. `receive_selection` inoltra la richiesta MIME e il descrittore direttamente a `SelectionSource::send` di Smithay: il data-device standard è l'unico percorso della selezione live.

Il crate `aurea-clipboard` e l'intera directory sorgente sono stati eliminati da `main`; il trasporto IPC proprietario e il provider duplicato non fanno più parte del repository.

Stato effettivo dei componenti applicativi:
- i contratti custom `aurea-desktop-api::clipboard` e la capability Clipboard in `ApplicationContext` sono stati rimossi;
- Human Interfaces espone `TextClipboardBackend` come contratto host-side. Il `TextEditor` usa questo contratto per Copia/Taglia/Inc olla e menu, ma nel repository non risulta ancora un'implementazione di produzione collegata a un'applicazione: l'unica implementazione trovata è un adapter di test;
- Aurea Terminal implementa un client Wayland autonomo per il testo, ma non usa `TextEditor` e non costituisce ancora l'adapter di produzione per i controlli Human Interfaces;
- la presentazione della cronologia è stata rimossa dal Dock, dai pannelli del Compositor, dai controlli Impostazioni e dal canale di interazione.


Aurea Terminal implementa già un host Wayland che usa `wl_data_device` per pubblicare e ricevere selezioni testuali. Gli altri host applicativi che espongono controlli di modifica devono collegare il proprio backend testuale al medesimo data-device standard; non devono introdurre un SDK o un trasporto Clipboard privato. Non reintrodurre IPC o un secondo proprietario della selezione.

Non sono stati eseguiti test, build, formattazione, CI, ISO o verifiche hardware. Le modifiche sono a livello sorgente; l'interoperabilità runtime tra client indipendenti resta da verificare.

## Criteri di completamento

- Due applicazioni Wayland indipendenti copiano e incollano testo in entrambe le direzioni.
- Il percorso funziona tra applicazioni native e Flatpak Wayland compatibili.
- I MIME immagine supportati vengono negoziati e trasferiti correttamente.
- Sostituzione della selezione, chiusura della sorgente e cancellazione del destinatario non bloccano il Compositor.
- Il Terminal usa lo stesso percorso standard.
- Nessun socket Clipboard AureaOS, bootstrap IPC, provider live duplicato o UI di consenso dedicata al normale Copia/Incolla resta nel core.

Le modifiche sorgente non equivalgono a verifica runtime. Build, CI e prove tra client indipendenti restano gate di rilascio; non sono state eseguite in questa fase.
