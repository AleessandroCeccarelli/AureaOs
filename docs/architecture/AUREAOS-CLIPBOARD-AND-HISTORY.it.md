<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# Architettura Clipboard e Cronologia di AureaOS

## Stato

Il provider Clipboard condiviso e i contratti API per le applicazioni sono presenti. Sono ora definiti anche i metadati della cronologia, la classificazione dei contenuti sensibili e le capability applicative. Il backend di persistenza, la pipeline di acquisizione della cronologia, l'adattatore IPC per le app e l'interfaccia utente **non sono ancora implementati**. Questo documento distingue i contratti dal comportamento realmente disponibile.

## Proprietà e responsabilità

- **AureaOS Clipboard Service** è l'unica autorità per la selezione corrente, i permessi dei client, il ciclo di vita dei trasferimenti e la policy della cronologia.
- **Aurea Shell** gestisce il ciclo di vita del servizio nella sessione e l'interfaccia delle impostazioni fidate.
- **Aurea Compositor** adatta le selezioni Wayland native e autentica i client; non possiede la cronologia e non duplica lo stato Clipboard.
- **Aurea Desktop API** definisce i contratti indipendenti dalla tecnologia, condivisi dalle app proprietarie e di terze parti.
- **Le applicazioni** pubblicano offerte MIME e leggono i contenuti autorizzati. Non devono creare servizi Clipboard paralleli a livello di sistema.
- **L'adattatore di storage della cronologia** conserva payload e metadati idonei. È separato dal provider della selezione attiva.

Il flusso dei dati è:

`Applicazione / client Wayland → adattatore Compositor → Clipboard Service → policy cronologia → adattatore storage`

Le letture tornano attraverso lo stesso servizio e lo stesso confine di autorizzazione. Le app non accedono direttamente al database o ai file di storage.

## API applicative e permessi

Il contratto esposto alle applicazioni è `ApplicationClipboard`, distinto dal `ClipboardProvider` interno e fidato.

Le capability sono indipendenti:
- `ClipboardWrite`: pubblicare una selezione.
- `ClipboardRead`: leggere la selezione corrente.
- `ClipboardHistoryRead`: elencare e leggere la cronologia conservata.
- `ClipboardHistoryClear`: cancellare la cronologia conservata.

Dichiarare una capability non significa ricevere automaticamente il permesso. Il permission broker autentica l'applicazione e autorizza ogni operazione. L'accesso alla cronologia non deriva dall'accesso alla selezione corrente. Leggere la cronologia è più delicato, sul piano della privacy, rispetto a scrivere; la cancellazione è un'operazione separata. Le app proprietarie usano gli stessi contratti pubblici delle app di terze parti.

L'API espone metadati limitati negli elenchi; i payload vengono letti tramite stream con limiti. Non espone percorsi di storage, handle del database, oggetti Wayland nativi o dettagli interni del servizio.

## Cronologia e policy di persistenza

La cronologia è attivabile tramite un'impostazione visibile all'utente. La policy controlla se la cronologia è attiva, se sopravvive alla sessione/al riavvio, il numero massimo di elementi, la dimensione massima di ogni elemento e il periodo di conservazione. Il servizio applica sempre i limiti massimi della piattaforma.

Solo i contenuti classificati come `General` possono essere conservati. I contenuti `Sensitive` ed `Ephemeral` non devono mai entrare nella cronologia persistente. Le applicazioni possono classificare le offerte come sensibili o temporanee, ma questa dichiarazione non è una protezione sufficiente: il servizio deve applicare anche regole conservative basate su MIME/tipo e segnali di sensibilità forniti dalla piattaforma. In caso di dubbio, il contenuto viene escluso.

L'acquisizione non deve bloccare il Compositor o il ciclo grafico. Materializzazione dei payload, persistenza, pulizia della retention e decodifica avvengono su worker con limiti. Copia e incolla correnti devono continuare a funzionare anche se la cronologia è disattivata, piena o non disponibile.

Il servizio non deve troncare silenziosamente i contenuti. Ogni elemento conservato rispetta la policy e il limite massimo di trasferimento della piattaforma. Le rappresentazioni MIME vengono conservate solo se ammesse esplicitamente dalla policy di acquisizione. Le anteprime sono facoltative, limitate in dimensione e generate localmente.

## Decisione sulla tecnologia di persistenza

Questo contratto non approva alcuna dipendenza database. Le basi architetturali della piattaforma indicano SQLite come candidato, in attesa della verifica su Fedora 45 di FTS5, binding Rust, MSRV, linking di sistema, packaging e recupero. L'adattatore di storage Clipboard deve quindi restare indipendente dal backend finché la valutazione non sarà conclusa.

Il backend definitivo dovrà offrire inserimento transazionale, paginazione limitata, eliminazione/cancellazione totale, pulizia della retention, recupero dopo crash e isolamento per utente/sessione. I dati risiederanno nella directory privata dell'utente con permessi restrittivi. Non inventeremo una cifratura né dichiareremo la cifratura a riposo finché non sarà scelta una gestione delle chiavi supportata. I payload Clipboard non devono finire in log, diagnostica, crash report o telemetria.

## Ciclo di vita

1. Un client autenticato invia un'offerta MIME e la relativa classificazione.
2. Il servizio convalida offerta, permessi del chiamante, MIME e limiti di dimensione.
3. La selezione corrente viene pubblicata indipendentemente dalla cronologia.
4. Se la cronologia è attiva e la policy lo consente, un worker isolato materializza le rappresentazioni ammesse e le invia allo store.
5. Lo store applica retention, eventuale deduplicazione e limiti di elementi e byte.
6. I client autorizzati richiedono i metadati o uno stream di una rappresentazione conservata.
7. Una richiesta di cancellazione elimina elementi e payload conservati; non modifica implicitamente la selezione corrente.

Se la persistenza fallisce, copia e incolla continuano a funzionare e la cronologia segnala lo stato non disponibile/degradato. Il servizio non deve mantenere un fallback in memoria senza limiti.

## Privacy e sicurezza

- Non conservare credenziali, dati dei password manager, passkey, chiavi private, dati delle carte di pagamento o contenuti classificati come sensibili/temporanei.
- Un permesso di lettura Clipboard non autorizza automaticamente l'accesso alla cronologia.
- Le applicazioni non possono enumerare lo storage privato o la cronologia di un'altra app.
- Ricontrollare i permessi a ogni elenco e lettura della cronologia; la revoca interrompe gli stream attivi.
- Evitare anteprime per dati non testuali e contenuti sensibili o incerti.
- La cancellazione deve rimuovere metadati d'indice e payload; le garanzie di cancellazione sicura dipendenti dal backend vanno dichiarate senza esagerazioni.
- Nessun provider AI o componente Aurea Intelligence riceve la cronologia Clipboard, salvo un'operazione separata e autorizzata dall'utente che fornisca esplicitamente un contenuto selezionato.

## Sequenza di implementazione

1. Mantenere il provider Wayland attuale come unica autorità della selezione Clipboard.
2. Implementare il worker di acquisizione e l'interfaccia storage indipendente dal backend.
3. Completare la valutazione tecnologica e scegliere l'adattatore persistente.
4. Collegare l'adattatore IPC/API applicativo attraverso il permission broker.
5. Aggiungere nelle impostazioni Shell attivazione, retention, limiti e comando per cancellare la cronologia.
6. Integrare le app proprietarie attraverso la stessa API pubblica e pubblicare la documentazione per sviluppatori terzi.
7. Validare recupero della persistenza, revoca, trasferimenti grandi, interoperabilità tra app ed esclusione dei contenuti sensibili.

Gli attuali contratti API sono la base architetturale, non significano che persistenza della cronologia o IPC per le app di terze parti siano già disponibili.
