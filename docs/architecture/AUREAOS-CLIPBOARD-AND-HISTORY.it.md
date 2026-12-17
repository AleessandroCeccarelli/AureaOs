<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# Architettura Clipboard di AureaOS

## Proprietà

AureaOS possiede un unico provider Clipboard per la sessione desktop. Non è una funzionalità implementata dentro un'applicazione e non appartiene al Terminale, a Human Interfaces o a un altro client.

- **ClipboardService** è l'unica autorità in-process per l'offerta attiva, i metadati MIME, i permessi dei client e il ciclo di vita dei trasferimenti.
- **Shell** crea il provider una sola volta per sessione e ne gestisce il ciclo di vita.
- **Compositor** è l'adapter del protocollo Wayland: inoltra al provider le selezioni native dei client e pubblica in Smithay le offerte create dal provider.
- **Desktop API** definisce i contratti condivisi per le applicazioni; non possiede la selezione attiva.
- **Le applicazioni** sono client. Pubblicano e richiedono dati attraverso lo stesso percorso di sistema; nessuna applicazione può creare un secondo provider Clipboard.

Il flusso è:

`Applicazione → Wayland wl_data_device → adapter Compositor ↔ ClipboardService → applicazione destinataria`

## Protocollo e trasferimenti

- I client Wayland nativi e Flatpak Wayland usano il protocollo standard `wl_data_device`.
- I MIME vengono validati e negoziati rispetto all'offerta della sorgente.
- I payload serviti da ClipboardService (incluse le offerte pubblicate dal Compositor e le letture tramite API AureaOS) sono trasferiti a blocchi limitati (64 KiB), con limite complessivo di 256 MiB e timeout di inattività di 30 secondi. Le selezioni Wayland native tra applicazioni restano sul percorso data-device diretto di Smithay e non passano attraverso questi limiti del provider.
- I worker di trasferimento non devono bloccare l'event loop Wayland.
- Sostituzione dell'offerta, revoca dei permessi, cancellazione di una lettura o disconnessione della sorgente devono terminare i trasferimenti interessati e rilasciare la sorgente.
- Clipboard e drag-and-drop restano responsabilità distinte del protocollo.
- La compatibilità XWayland è un'integrazione separata e non deve introdurre una seconda autorità Clipboard.

## Integrazione nel Compositor

Smithay possiede lo stato del protocollo data-device. Il `SelectionHandler` di AureaOS lo collega al provider condiviso:

1. Una selezione Wayland nativa viene validata e registrata come sorgente del provider.
2. Le notifiche di modifica della selezione vengono consumate nell'event loop del Compositor.
3. Le offerte del provider vengono pubblicate in Smithay con il relativo ID di generazione.
4. Il normale incolla tra applicazioni viene inoltrato direttamente da Smithay tramite `SelectionSource::send` al client Wayland richiedente. Il Compositor non trasferisce i payload del normale `wl_data_device` attraverso il provider.
5. Il provider resta responsabile delle offerte create dalle API AureaOS e dei relativi worker di trasferimento limitati. I suoi grant non bloccano l'incolla nativo Wayland.
6. La disconnessione di un client revoca l'eventuale registrazione di osservazione/proprietà nel provider.

Il Compositor non modifica i documenti delle applicazioni e non simula input da tastiera. La selezione resta di proprietà dell'applicazione sorgente; il trasferimento appartiene al percorso Clipboard.

## Stato dell'autorizzazione e lavoro restante

Il bridge Wayland può registrare i client per consentire al provider di osservare le selezioni native e tracciarne la proprietà. Questa registrazione associa un `ClientId` Wayland a un ID opaco del provider, ma **non dimostra da sola l'identità dell'applicazione installata**. La registrazione e i grant predefiniti non autorizzano né bloccano il normale incolla Wayland, che viene inoltrato direttamente da Smithay. L'attribuzione attendibile dell'applicazione e la policy per-app restano necessarie soltanto per le API Clipboard protette specifiche di AureaOS; non devono essere inserite nel percorso standard data-device.

L'API `ApplicationClipboard` e i componenti IPC autenticati sono presenti nel codice, ma Shell non avvia ancora il listener IPC. Non vanno dichiarati pronti per la produzione finché non saranno completati l'avvio nella sessione, la risoluzione autenticata del peer e il collegamento al permission broker.

La Cronologia Clipboard non fa parte di questo lavoro. Resta disattivata e senza UI o configurazione di persistenza attiva.

## Comportamento delle applicazioni

Ogni applicazione è un normale client Clipboard. Human Interfaces può uniformare semantica dei comandi Copia, Taglia e Incolla, selezione e disponibilità dei menu, ma non costituisce un secondo trasporto o proprietario. Il Terminale non riceve implementazioni o privilegi speciali: usa lo stesso percorso Wayland di tutte le altre applicazioni.

## Stato delle verifiche

Provider, proprietà Shell e bridge del Compositor sono integrati a livello sorgente. In questa sessione non sono stati eseguiti build, test, CI, ISO o verifiche runtime tra applicazioni. L'integrazione sorgente non equivale al completamento runtime.
