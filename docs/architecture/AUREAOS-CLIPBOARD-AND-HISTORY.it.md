<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# Architettura Clipboard e Cronologia di AureaOS

## Stato

Il provider Clipboard condiviso, il percorso Wayland standard `wl_data_device`, i contratti API per le applicazioni, la pipeline di acquisizione asincrona e l'adattatore generico verso Aurea Storage sono implementati. Il Compositor associa attualmente ogni `smithay::ClientId` a un `ClipboardClientId` effimero, ma questo mapping identifica il client di protocollo e non autentica ancora l'applicazione proprietaria. In particolare `ClipboardService::register_client` assegna oggi `Granted` sia alla lettura sia alla scrittura ai nuovi client Wayland. L'identità applicativa verificata tramite `SO_PEERCRED`, sessione logind e catalogo trusted è invece applicata nel listener IPC Unix e non è ancora integrata nell'accettazione delle connessioni Wayland. Di conseguenza i grant amministrativi persistenti non governano ancora i permessi dei client Wayland nativi e la revoca di un grant non aggiorna i permessi runtime dei client già connessi. Questo è un limite di sicurezza noto e un blocco aperto, non una funzionalità completata. Le offerte native restano gestite da Smithay; quelle create tramite `ApplicationClipboard` vengono riconosciute come offerte di un client API e proiettate nel data-device Wayland con il relativo `ClipboardOfferId`, senza creare eco delle selezioni native.

Il protocollo IPC Unix, il server autenticato, il client limitato e l'adattatore `UnixClipboardApplication` sono implementati. Il bootstrap di produzione della Shell avvia il listener per-sessione prima che il desktop segnali la disponibilità, usando credenziali Unix, sessione logind, catalogo delle applicazioni native legato all'immagine e broker dei permessi con grant durevoli. Il consenso viene trasferito alla UI di sistema e richiede una decisione esplicita; timeout, coda piena o UI non disponibile non concedono accesso. Il catalogo Flatpak di sistema è opzionale e viene abilitato soltanto quando è presente una policy protetta che approva esplicitamente remote e firmatario. Aurea Terminal usa `aurea_clipboard::ipc::session_application_context()` per ottenere il contesto applicativo standard: il SDK risolve il socket fisso `aureaos/clipboard.sock` sotto la directory di sessione `XDG_RUNTIME_DIR`, senza accettare percorsi scelti dall'applicazione. Il codice dell'app non costruisce direttamente il client né interpreta il percorso del socket. Il server continua a derivare l'identità dal peer OS e ad applicare il broker; l'endpoint non costituisce un'identità o un'autorizzazione. Terminal non ripiega sul data-device Wayland quando la capability di sistema è stata iniettata ma il servizio non è disponibile.

L'immagine genera il manifesto delle applicazioni native, associando l'identità di Aurea Terminal al percorso eseguibile e al digest SHA-256 del binario prodotto. La validazione ISO controlla il manifesto, il digest e la copia integrale del repository inclusa nell'immagine. Il repository immutabile in `/usr/src/aureaos` è distinto dalla copia temporanea usata dal processo di build, che non deve essere distribuita nell'immagine finale.

La cronologia è collegata al motore e all'adattatore generico `StorageClipboardHistoryStore`, che scrive metadati e payload MIME nella stessa transazione Aurea Storage. Il backend locale di Aurea Storage fornisce transazioni su snapshot, checksum, lock e commit atomico; tuttavia il progetto mantiene il gate di approvazione del backend di produzione e non abilita ancora la persistenza della cronologia nella sessione. Attualmente la Shell configura esplicitamente uno store volatile e la policy predefinita disabilitata. Non esiste un fallback automatico in memoria se un backend durevole non è disponibile.

Le impostazioni Shell per attivazione, retention e limite degli elementi sono collegate alla policy di sessione e mostrate nella sezione Privacy e sicurezza del Compositor; le sole preferenze sono archiviate separatamente in Aurea Storage con record versionato e commit durevole. La disattivazione elimina anche tutti gli elementi conservati. Il pannello Cronologia è collegato al rendering Compositor: mostra fino a otto anteprime limitate, consente il ripristino di una rappresentazione e richiede conferma prima della cancellazione totale. Il hit-testing è allineato alle dimensioni effettive del pannello. Restano eventuali rifiniture di accessibilità/ricerca della cronologia, l'integrazione delle altre app proprietarie con il contesto capability tipizzato (non necessaria per il normale copia/incolla Wayland), oltre alla build `--locked` e alle prove d'integrazione su Fedora e hardware. Questo documento distingue il codice implementato dal comportamento effettivamente verificato. Il backend Flatpak supporta soltanto deployment di sistema nel formato verificato; installazioni per utente e layout alternativi non sono dichiarati supportati. La policy Flatpak non contiene remote o chiavi predefiniti e non approva implicitamente Flathub o altri repository.

## Proprietà e responsabilità

- **AureaOS Clipboard Service** è l'unica autorità per la selezione corrente, i permessi dei client, il ciclo di vita dei trasferimenti e la policy della cronologia.
- **Aurea Shell** gestisce il ciclo di vita del servizio nella sessione e l'interfaccia delle impostazioni fidate.
- **Aurea Compositor** adatta le selezioni Wayland native e mantiene il mapping effimero dei client di protocollo; l'autenticazione applicativa Wayland e la sincronizzazione dei grant con il provider sono ancora da completare. Non possiede la cronologia e non duplica lo stato Clipboard.
- **Aurea Desktop API** definisce i contratti indipendenti dalla tecnologia, condivisi dalle app proprietarie e di terze parti.
- **Le applicazioni** pubblicano offerte MIME e leggono i contenuti autorizzati. Non devono creare servizi Clipboard paralleli a livello di sistema.
- **L'adattatore di storage della cronologia** conserva payload e metadati idonei. È separato dal provider della selezione attiva.

## Regola fondamentale: Clipboard è di AureaOS

**Clipboard appartiene ad AureaOS. Nessuna applicazione, nemmeno un'applicazione nativa sviluppata per AureaOS, ne è proprietaria.** Le applicazioni sono esclusivamente sorgenti e destinazioni dei contenuti. Non esiste un Clipboard del Terminale, un Clipboard del browser o un Clipboard privato per ogni app: esiste una sola autorità Clipboard per la sessione desktop.

La Shell crea una sola istanza di `ClipboardService` per la sessione e condivide la stessa istanza con il proprio runtime e con il Compositor. Il Compositor non crea una seconda copia autorevole dello stato: adatta i protocolli delle applicazioni al servizio centrale. Le API descrivono il contratto con cui le app chiedono di pubblicare o leggere un contenuto; non trasferiscono alle app la proprietà del servizio.

Il modello obbligatorio è:

`APP A — copia testo/immagine → AUREAOS CLIPBOARD → APP B — incolla testo/immagine`

```mermaid
sequenceDiagram
    participant A as App A (sorgente)
    participant W as Compositor / adattatore Wayland
    participant C as AureaOS Clipboard Service
    participant B as App B (destinazione)

    A->>W: Copia: offerta MIME + sorgente di lettura
    W->>C: Registra client e pubblica offerta
    C->>C: Verifica identità, permessi, MIME e limiti
    C-->>W: Conferma offerta corrente e generazione
    Note over C: Unica selezione autorevole della sessione
    B->>W: Incolla: richiesta dei formati disponibili
    W->>C: Richiesta di lettura per MIME compatibile
    C->>C: Autorizza destinatario e valida generazione
    C-->>B: Stream a blocchi della rappresentazione richiesta
    B->>B: Decodifica e inserisce nel proprio documento
```

L'adattatore IPC tipizzato delle app AureaOS raggiunge lo stesso servizio centrale; non introduce un secondo percorso proprietario né un trasferimento diretto tra A e B.



Non è consentito un trasferimento privato APP A → APP B che aggiri Clipboard. Non è consentito conservare un provider alternativo nell'applicazione, scambiarsi direttamente i payload tra processi o usare file temporanei come secondo canale di copia/incolla.

### Flusso di copia

1. L'utente seleziona un testo o un'immagine nell'applicazione A e sceglie Copia (o Taglia).
2. L'applicazione mantiene la responsabilità della selezione e prepara una o più rappresentazioni dichiarate tramite MIME. Per il testo si usa il formato UTF-8 compatibile, ad esempio `text/plain;charset=utf-8`; per le immagini si dichiara il formato realmente disponibile, ad esempio `image/png`. Non si deve dichiarare un formato che l'app non è in grado di fornire.
3. L'applicazione pubblica l'offerta al Clipboard centrale attraverso il percorso di piattaforma previsto. Le app Wayland usano `wl_data_device`; le app AureaOS possono usare il contratto `ApplicationClipboard` tramite il contesto applicativo condiviso quando serve l'accesso tipizzato o alle funzioni di sistema.
4. Clipboard verifica l'identità del client, i permessi di scrittura, i MIME dichiarati, i limiti e il ciclo di vita della sorgente. Registra una nuova offerta corrente con un identificatore di generazione e conserva il riferimento alla sorgente di lettura autorizzata.
5. La copia diventa la selezione corrente del sistema. La cronologia, se abilitata e se la classificazione lo consente, viene alimentata separatamente e in modo asincrono.
6. Per Taglia, l'applicazione elimina la selezione originale solo dopo che la pubblicazione della copia è riuscita. Clipboard non modifica mai il documento o il contenuto interno dell'applicazione.

### Flusso di incolla

1. L'utente porta il focus nell'applicazione B e sceglie Incolla.
2. B chiede al Clipboard centrale la selezione corrente e i formati disponibili; non contatta A e non cerca il contenuto in una cache privata.
3. B sceglie il formato MIME compatibile con il controllo di destinazione. Per esempio, un campo di testo richiede una rappresentazione testuale UTF-8; un editor di immagini può richiedere `image/png` o un altro formato immagine effettivamente offerto.
4. Clipboard verifica l'autorizzazione di lettura del destinatario, la validità dell'offerta e del formato richiesto, quindi apre uno stream limitato dalla policy.
5. Il contenuto viene trasferito a blocchi con limiti, backpressure, timeout e cancellazione. Il trasferimento non deve bloccare il thread grafico.
6. B decodifica e inserisce il contenuto nel proprio modello/documento. Clipboard non modifica il documento di destinazione.

Se non esiste un formato comune, l'offerta è scaduta, il proprietario si è disconnesso o il permesso è negato/revocato, l'incolla fallisce in modo esplicito e sicuro. La sostituzione o cancellazione dell'offerta invalida la generazione precedente e impedisce di leggere una sorgente non più valida.

### Un solo proprietario, più adattatori di trasporto

- **Applicazioni native Wayland e applicazioni Flatpak Wayland:** usano il protocollo standard `wl_data_device`. Il Compositor associa il client mittente e quello destinatario a identità Clipboard di sessione e instrada entrambi attraverso lo stesso `ClipboardService`. Il normale copia/incolla non richiede un socket AureaOS privato né un portale dedicato.
- **Applicazioni AureaOS che usano API tipizzate:** possono usare `ApplicationContext::clipboard()` e `ApplicationClipboard`. Il trasporto IPC autenticato è un adattatore verso lo stesso provider centrale, non un secondo servizio. È utile anche per operazioni specifiche AureaOS come l'accesso autorizzato alla cronologia.
- **Shell e Compositor:** usano interfacce interne fidate per gestire sessione, selezione, permessi, eventi e integrazione Wayland. Nessuno dei due deve duplicare la proprietà del dato corrente.
- **Applicazioni X11/XWayland:** non sono automaticamente incluse dal solo supporto Wayland; la compatibilità va dichiarata e verificata separatamente.

### Cosa Clipboard possiede e cosa non possiede

Clipboard possiede la selezione corrente di sistema, gli identificatori delle offerte, i metadati MIME, la registrazione dei client, le autorizzazioni, il coordinamento degli stream, i limiti, la cancellazione e la policy della cronologia. Può mantenere un riferimento alla sorgente e leggerla su richiesta: il provider live non deve necessariamente materializzare o duplicare in RAM l'intero payload.

Clipboard **non** possiede la selezione grafica interna dell'app, il documento sorgente, il documento di destinazione, il focus o il rendering. Questi restano responsabilità delle applicazioni e dei controlli Human Interfaces. Non decide autonomamente quando eliminare il testo dopo Taglia e non simula scorciatoie da tastiera.

La cronologia è una funzione separata e facoltativa: non è il Clipboard live, non è necessaria per Copia/Incolla e non deve diventare una dipendenza del trasferimento. È disattivata per impostazione predefinita; contenuti `Sensitive` ed `Ephemeral` non vengono conservati. La disponibilità o il guasto dello storage della cronologia non deve interrompere il normale copia/incolla.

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

## Interazione utente e comportamento uniforme

Il Clipboard è un servizio di sistema condiviso: non appartiene al Terminale né a una singola applicazione. Ogni app nativa deve usare lo stesso contratto `ApplicationClipboard`; il Terminale è un client ordinario e non può introdurre un provider parallelo. Il suo adattatore Wayland diretto è ammesso esclusivamente quando viene avviato senza una capability Clipboard AureaOS (modalità standalone); quando la capability è stata iniettata, errori o indisponibilità del servizio non autorizzano un ripiego su `wl_data_device`, che aggirerebbe il permission broker.

Il comportamento previsto per i componenti di testo AureaOS è:
1. selezione del testo con il tasto sinistro e trascinamento;
2. clic destro sulla selezione per aprire il menu contestuale coerente di AureaOS, con Copia e Taglia quando applicabili;
3. clic destro nel punto di destinazione per aprire il menu contestuale con Incolla quando esiste un'offerta compatibile;
4. Incolla legge dal servizio centrale, rispettando permessi, MIME, limiti e cancellazione degli stream.

La selezione resta responsabilità del componente che visualizza il testo; il trasferimento del contenuto è responsabilità del servizio Clipboard. Il Compositor fornisce il percorso Wayland standard per le applicazioni compatibili, ma non deve intercettare o reinterpretare arbitrariamente i gesti interni delle app di terze parti. Le app esterne mantengono i propri menu e comportamenti; AureaOS garantisce l'interoperabilità attraverso `wl_data_device` e i formati MIME/atom supportati.

Il menu contestuale deve essere uniforme nelle app native, ma le azioni vengono abilitate in base al contesto: Copia/Taglia solo con una selezione valida e Incolla solo con un'offerta leggibile e compatibile. Nessun contenuto deve essere copiato o incollato simulando tasti o aggirando il servizio centrale.

## Cronologia e policy di persistenza

La cronologia è attivabile tramite un'impostazione visibile all'utente. La policy controlla se la cronologia è attiva, se sopravvive alla sessione/al riavvio, il numero massimo di elementi, la dimensione massima di ogni elemento e il periodo di conservazione. La cronologia è disattivata per impostazione predefinita. Il motore richiede uno store solo-sessione quando la persistenza è disattivata e uno store durevole quando è attiva; rifiuta configurazioni incoerenti. Lo store volatile è un backend esplicito e limitato (500 elementi / 512 MiB), non un ripiego automatico in caso di guasto dello storage persistente. Il servizio applica sempre i limiti massimi della piattaforma.

Solo i contenuti classificati esplicitamente come `General` possono essere conservati. `ClipboardWriteOffer::new` assegna `Sensitive` per impostazione predefinita; un'app deve scegliere `new_classified(..., General)` solo dopo aver applicato la propria policy sui dati. I contenuti `Sensitive` ed `Ephemeral` non devono mai entrare nella cronologia persistente. Le rappresentazioni MIME acquisite sono ammesse da una allowlist; le offerte Wayland prive di classificazione attendibile restano `Sensitive` e vengono escluse. In caso di dubbio, il contenuto viene escluso.

L'acquisizione non deve bloccare il Compositor o il ciclo grafico. Materializzazione dei payload, persistenza, pulizia della retention e decodifica avvengono su worker con limiti. Copia e incolla correnti devono continuare a funzionare anche se la cronologia è disattivata, piena o non disponibile.

Il servizio non deve troncare silenziosamente i contenuti. Ogni elemento conservato rispetta la policy e il limite massimo di trasferimento della piattaforma. Le rappresentazioni MIME vengono conservate solo se ammesse esplicitamente dalla policy di acquisizione. Le anteprime sono facoltative, limitate in dimensione e generate localmente.

## Identità applicative e integrazione di produzione

Il backend Flatpak di Aurea Security ora dispone di una sorgente concreta per le installazioni di sistema: enumera app/architettura/branch tramite directory descriptor-anchored, legge esclusivamente il target `active` come checksum completo, apre il deployment senza seguire symlink e verifica il commit con libostree contro il remote e il fingerprint configurati nella policy protetta `/etc/aureaos/flatpak-origin.conf`. Prima di attribuire un processo, la sorgente riapre il branch, ricontrolla che il deployment attivo non sia cambiato, rilegge i metadati e ricontrolla la firma; il mount `/app` viene correlato al descrittore del deployment. Un deployment non approvato non produce un'identità applicativa.

La policy non contiene un remote o una chiave predefiniti: l'immagine non deve inventare fiducia né approvare implicitamente Flathub o altri repository. In assenza della policy protetta, la sorgente non viene costruita e l'attribuzione Flatpak resta indisponibile. Le installazioni Flatpak per utente, i layout di deployment con suffissi/seriali non verificati e la verifica Ed25519 non sono dichiarati supportati.

La catena di fiducia e il listener IPC Clipboard sono già composti nella Shell di produzione. Shell avvia il servizio per-sessione, usa il provider logind, il catalogo delle applicazioni native dell'immagine, il catalogo Flatpak opzionale e lo storage locale dei grant; il consenso viene proiettato nel modal di sistema. Aurea Terminal riceve l'endpoint IPC dal contesto di sessione e dichiara nel manifesto immagine le capability Clipboard di lettura e scrittura; il server verifica SO_PEERCRED, sessione attiva, digest dell'eseguibile e identità inode/device prima di autorizzare il broker. L'attribuzione Flatpak resta disabilitata finché non è installata una policy remota/chiave protetta. Il normale copia/incolla delle app Wayland, incluse quelle native e Flatpak, passa comunque dal protocollo standard e dallo stesso provider centrale; il trasporto IPC tipizzato è un accesso aggiuntivo allo stesso servizio, non un proprietario alternativo. Questi collegamenti sono implementati nel codice, ma non ancora validati con build e prove su hardware.

## Decisione sulla tecnologia di persistenza

Clipboard utilizza i contratti generici di Aurea Storage e non importa tipi di database. Il backend target selezionato è redb, dietro un adattatore privato. L'integrazione resta bloccata finché la correzione upstream relativa alla validazione delle lunghezze custom di chiavi/valori codificati non sarà inclusa in una release ufficiale e approvata dalla revisione AureaOS. Fino ad allora non aggiungiamo dipendenze redb e l'adattatore Clipboard resta indipendente dal backend.

L'adattatore `StorageClipboardHistoryStore` è ora implementato sopra `aurea-storage::StorageArchive`: metadati e payload MIME sono record separati, inseriti atomicamente; gli elenchi leggono solo i metadati; letture, cancellazione, retention e limiti restano sotto il controllo del servizio. Il backend concreto dovrà offrire inserimento transazionale, paginazione limitata, eliminazione/cancellazione totale, pulizia della retention, recupero dopo crash e isolamento per utente/sessione. I dati risiederanno nella directory privata dell'utente con permessi restrittivi. Non inventeremo una cifratura né dichiareremo la cifratura a riposo finché non sarà scelta una gestione delle chiavi supportata. I payload Clipboard non devono finire in log, diagnostica, crash report o telemetria.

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
2. Completato: worker limitato, snapshot immutabili, acquisizione Terminale e interfaccia storage indipendente dal backend.
3. Completato: adattatore generico `StorageClipboardHistoryStore` sopra Aurea Storage.
4. Completare l'approvazione del backend persistente secondo il gate redb e configurare l'archivio privato nella sessione Shell.
5. Completato nel codice: trasporto IPC autenticato, permission broker, consenso Shell, catalogo immagine per le app native e collegamento del Terminale. La verifica di build e sessione reale resta un gate di rilascio.
6. Completato nel codice: impostazioni Shell per attivazione, retention e limite degli elementi; pannello Cronologia con anteprime limitate, ripristino e conferma di cancellazione. Le sole preferenze sono ora archiviate in Aurea Storage con record versionato e commit durevole; il payload degli appunti resta volatile.
7. Il percorso Wayland standard rende disponibile il copia/incolla base alle app native e Flatpak compatibili attraverso il provider unico. Le app proprietarie devono usare i controlli Human Interfaces e non creare implementazioni parallele; l'iniezione del contesto IPC tipizzato nelle altre app native resta da estendere quando serve per operazioni AureaOS aggiuntive, come la cronologia.
8. Validare recupero della persistenza, revoca, trasferimenti grandi, interoperabilità tra app ed esclusione dei contenuti sensibili.

Il motore, l'adattatore storage, il trasporto IPC, l'integrazione Terminal/Shell, le impostazioni e il pannello Cronologia sono collegati nel codice. Le preferenze di attivazione, limite e retention sono conservate separatamente in Aurea Storage; la cronologia resta disattivata per impostazione predefinita e i contenuti copiati continuano a usare esclusivamente uno store volatile di sessione. Se l'archivio delle preferenze non è disponibile, le impostazioni restano sui valori sicuri predefiniti e le modifiche non vengono accettate. La persistenza dei contenuti resta esclusa. La build --locked e le prove di integrazione su sessione reale restano gate obbligatori prima della ISO. Il blocco Clipboard non va dichiarato pronto per la ISO prima della build --locked e delle prove di integrazione su sessione reale.


## Piano di verifica

La matrice dettagliata dei test sul ciclo di vita, sicurezza, integrità, perdita/recupero, MIME e incollaggio è mantenuta nel [Piano di verifica Clipboard](../testing/CLIPBOARD-VERIFICATION-PLAN.it.md). Il piano distingue i test implementati dai criteri di rilascio che richiedono ancora esecuzione su Fedora e integrazione end-to-end.
