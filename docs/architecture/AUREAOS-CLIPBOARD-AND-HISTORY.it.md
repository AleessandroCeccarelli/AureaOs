<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# Architettura Clipboard di AureaOS

### Deadline assolute dei trasferimenti

Il percorso IPC applica una deadline monotona assoluta di 35 secondi a ogni frame completo in ingresso (header e payload) e una deadline condivisa di 10 secondi a ogni risposta completa in uscita (status, lunghezza e payload). Nel percorso Wayland compositor-owned, ogni chunk scritto sul pipe del destinatario ha una deadline assoluta di 30 secondi condivisa tra tutte le scritture parziali. Il progresso parziale non rinnova queste scadenze; la cancellazione resta verificata durante la consegna. Questi limiti proteggono i worker da peer che inviano o consumano dati lentamente senza modificare il percorso nativo diretto Smithay tra due applicazioni Wayland.

## Proprietà

AureaOS possiede un unico provider Clipboard per la sessione desktop. Non è una funzionalità implementata dentro un'applicazione e non appartiene al Terminale, a Human Interfaces o a un altro client.

- **ClipboardService** è l'unica autorità in-process per l'offerta attiva, i metadati MIME, i permessi dei client e il ciclo di vita dei trasferimenti.
- **Shell** crea il provider una sola volta per sessione e ne gestisce il ciclo di vita.
- **Compositor** lascia a Smithay la proprietà e il ciclo di vita delle selezioni native; pubblica nello stato data-device di Smithay soltanto le offerte originate dal provider AureaOS.
- **Desktop API** definisce i contratti condivisi per le applicazioni; non possiede la selezione attiva.
- **Le applicazioni** sono client. Pubblicano e richiedono dati attraverso lo stesso percorso di sistema; nessuna applicazione può creare un secondo provider Clipboard.

Il flusso è:

`Applicazione A → Smithay wl_data_device → Applicazione B` (copia/incolla ordinario); le offerte originate da AureaOS usano separatamente il percorso di lettura limitato del provider.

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

1. Le selezioni native delle applicazioni e il loro ciclo di vita appartengono esclusivamente a Smithay; `new_selection` non le duplica in `ClipboardService`. Quando una selezione nativa sostituisce un'offerta provider precedente, il callback ritira quell'offerta con `ClipboardProvider::clear()` senza toccare la selezione nativa appena installata.
2. Il normale incolla tra applicazioni viene inoltrato direttamente da Smithay tramite `SelectionSource::send` al client Wayland richiedente.
3. Le notifiche del provider vengono consumate nell'event loop soltanto per offerte originate dal provider AureaOS in-process.
4. Queste offerte vengono pubblicate in Smithay con il relativo ID di generazione e servite tramite il percorso di lettura limitato del provider.
5. I grant del provider si applicano soltanto alle offerte AureaOS originate dal Compositor; non bloccano né trasferiscono il normale incolla Wayland.

Il Compositor non modifica i documenti delle applicazioni e non simula input da tastiera. La selezione resta di proprietà dell'applicazione sorgente; il trasferimento appartiene al percorso Clipboard.

## Adapter Wayland condiviso lato applicazione

L'implementazione riutilizzabile lato client si trova in `Aurea-APIs/aurea-wayland-clipboard`. Non è un secondo provider Clipboard né un servizio di sessione:

- `aurea-desktop-api` definisce il contratto asincrono e indipendente dalla tecnologia `TextClipboardBackend`.
- Human Interfaces fornisce `TextEditor` e `TextClipboardActions`, che consumano il contratto senza dipendere da SCTK o dai proxy Wayland.
- Ogni host applicativo Wayland che usa questo adapter deve possedere una sola istanza `WaylandClipboardClient` nel proprio event loop e può passare il relativo handle `WaylandClipboardBackend` ai controlli testuali condivisi.
- L'host deve collegare il data-device al seat, inoltrare le callback di selezione e sorgente, drenare le richieste e fornire un seriale ottenuto da un evento di input reale.
- La pubblicazione è confermata dopo l'installazione della sorgente e il flush della richiesta Wayland; il protocollo non fornisce una conferma separata che un destinatario abbia letto i dati.
- Copy, Cut e Paste dei controlli condivisi sono asincroni e cancellabili. Cut modifica il buffer soltanto dopo la conferma di pubblicazione e se il controllo e la selezione originali sono ancora validi.

**Matrice d'integrazione verificata sul sorgente:**

| Componente | Stato |
|---|---|
| `aurea-wayland-clipboard` | Adapter Rust condiviso implementato; limiti di coda, payload e sorgenti conservate documentati. |
| Host Wayland del Terminale | Primo host integrato: inoltra le callback SCTK e le richieste della vista all'adapter condiviso. |
| Human Interfaces `TextEditor` | Contratto e dispatch asincrono implementati; non risulta ancora collegato a un'applicazione grafica reale. |
| Altri host Wayland first-party | Nessun secondo host indipendente individuato nel repository durante questa ricognizione; non va creato un host fittizio né dichiarata un'integrazione inesistente. |

Il modulo Clipboard dell'host Terminale resta un adattatore verso il backend condiviso, non un trasporto o provider speciale. Il suo percorso di selezione del terminale non dimostra da solo che i controlli `TextEditor` di Human Interfaces siano già cablati nelle applicazioni. Quando verrà introdotto un altro host Wayland first-party reale, dovrà riutilizzare lo stesso adapter o un'implementazione standard equivalente, senza socket, provider o registri di selezione paralleli.

## Stato dell'autorizzazione e lavoro restante

Le selezioni native delle applicazioni non vengono registrate nel provider AureaOS. Un client Wayland viene associato a un ID del provider soltanto quando richiede un'offerta AureaOS originata dal Compositor. Questa capability di sessione non dimostra l'identità dell'applicazione installata e non autorizza né blocca il normale incolla Wayland. Attribuzione attendibile e policy per-app restano prerequisiti per eventuali API Clipboard protette non-Wayland; non devono essere inserite nel percorso standard data-device.

L'API `ApplicationClipboard` e i componenti IPC autenticati sono presenti nel codice, ma Shell non avvia ancora il listener IPC. Non vanno dichiarati pronti per la produzione finché non saranno completati l'avvio nella sessione, la risoluzione autenticata del peer e il collegamento al permission broker.

La Cronologia Clipboard non fa parte di questo lavoro. Resta disattivata e senza UI o configurazione di persistenza attiva.

## Comportamento delle applicazioni

Ogni applicazione è un normale client Clipboard. Human Interfaces può uniformare semantica dei comandi Copia, Taglia e Incolla, selezione e disponibilità dei menu, ma non costituisce un secondo trasporto o proprietario. Il Terminale non riceve implementazioni o privilegi speciali: usa lo stesso percorso Wayland di tutte le altre applicazioni.

## Stato delle verifiche

Provider, proprietà Shell e bridge del Compositor sono integrati a livello sorgente. In questa sessione non sono stati eseguiti build, test, CI, ISO o verifiche runtime tra applicazioni. L'integrazione sorgente non equivale al completamento runtime.


## Pubblicazione delle offerte applicative nel data-device

Le selezioni native dei client Wayland non vengono copiate nel provider AureaOS: Smithay ne mantiene proprietà e trasferimento diretto. Di conseguenza, uno snapshot del provider con `owner = Some(ClipboardClientId)` non identifica una selezione nativa già gestita da Smithay: identifica un'offerta scritta tramite `write_for`, come quella della facade `AuthorizedApplicationClipboard`. Il Compositor deve pubblicare anche questa offerta come selezione compositor-owned nel data-device. Il destinatario viene autorizzato sulla richiesta Wayland effettiva tramite il suo `ClientId` e `read_for`; l'ID del proprietario dell'offerta non sostituisce l'identità del destinatario. Il listener IPC autenticato resta non avviato dalla Shell, quindi questo chiarimento corregge il bridge sorgente ma non certifica un percorso IPC attivo.
