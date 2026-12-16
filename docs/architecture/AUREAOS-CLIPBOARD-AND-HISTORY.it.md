<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# Architettura Clipboard e Cronologia di AureaOS

## Stato

Il provider Clipboard condiviso, il percorso Wayland standard `wl_data_device`, i contratti API per le applicazioni, la pipeline di acquisizione asincrona e l'adattatore generico verso Aurea Storage sono implementati. Il Compositor registra i client Wayland autenticati, associa loro identità provider e instrada le offerte e le letture attraverso il provider centrale. Le offerte native restano gestite da Smithay; quelle create tramite `ApplicationClipboard` vengono riconosciute come offerte di un client API e proiettate nel data-device Wayland con il relativo `ClipboardOfferId`, senza creare eco delle selezioni native. Il protocollo IPC Unix, il server autenticato, il client limitato e l'adattatore `UnixClipboardApplication` sono implementati come componenti. La Shell ora contiene `ClipboardSecurityRuntime`, che compone il listener con `PermissionBrokerService`, repository durevole dei grant in Aurea Storage, clock e generatore di ID fidati, oltre al canale di consenso della Shell. Il runtime richiede esplicitamente un `UnixPeerSessionProvider` e un `InstalledUnixApplicationResolver` fidati: non crea identità di ripiego. La composizione non è ancora avviata dal bootstrap di produzione perché manca un catalogo install-app effettivo per i pacchetti RPM AureaOS/Fedora; il catalogo Flatpak disponibile richiede a sua volta una sorgente di deployment verificata. È stato aggiunto `CompositeTrustedInstalledApplicationCatalog`, che combina più backend fidati sulla stessa evidenza kernel e fallisce in modo chiuso in caso di errore o identità ambigue; non sostituisce però i cataloghi di backend mancanti. Le app proprietarie non ricevono ancora l'adattatore autenticato all'avvio. Il percorso Wayland e l'interoperabilità tra client richiedono ancora build e verifiche su Fedora/hardware. La cronologia resta volatile, limitata alla sessione e disabilitata per impostazione predefinita; mancano un backend persistente concreto, le impostazioni Shell e il pannello Cronologia. Questo documento distingue il codice implementato dal comportamento verificato. È stato aggiunto anche `parse_flatpak_origin_policy`, con formato limitato a un solo `remote` e una sola impronta completa `signer`: il modello corrente non rappresenta ancora associazioni multiple repository/firmatario e il parser rifiuta quindi configurazioni ambigue. Il parser non attribuisce fiducia ai byte letti: resta necessario un caricatore che apra una policy root-owned e non modificabile da utenti non privilegiati tramite descrittori ancorati. La sorgente concreta che enumera i deployment e collega in modo verificabile ref, checkout attivo e firma OSTree è ancora da implementare. È stato aggiunto `load_system_flatpak_origin_policy`, che legge `/etc/aureaos/flatpak-origin.conf` tramite `openat` con `O_NOFOLLOW`, controlla ownership root, permessi, tipo e numero di link, limita la dimensione e ricontrolla l'inode dopo la lettura. Il loader fallisce se directory o file non esistono o non rispettano la policy; non crea configurazioni predefinite e non avvia autonomamente il resolver. La traversata della directory `/var/lib/flatpak/app` è stata estesa con enumerazione tramite `nix::dir::Dir` su descrittori aperti: espone identificativi applicazione, architetture e branch soltanto dopo aver riaperto ogni voce con `openat(O_NOFOLLOW | O_DIRECTORY)` e verificato ownership e permessi. La scansione è limitata a 16.384 voci per directory e l'output a 4.096 directory valide. Questa enumerazione non risolve ancora `active`, non dimostra l'origine del deployment e non costituisce da sola un catalogo attendibile.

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

Questo backend è un componente della catena di fiducia, non equivale ancora all'avvio del servizio IPC Clipboard. Shell ora compone il provider di sessione logind, il catalogo delle applicazioni native dell'immagine, il catalogo Flatpak opzionale, lo storage locale dei grant e il listener IPC per-sessione. Il consenso viene proiettato nel modal di sistema. Aurea Terminal riceve il client IPC e dichiara nel manifesto immagine le capability Clipboard di lettura e scrittura; il server verifica SO_PEERCRED, sessione attiva, digest dell'eseguibile e identità inode/device prima di autorizzare il broker. L'attribuzione Flatpak resta disabilitata finché non è installata una policy remota/chiave protetta. Questi collegamenti sono implementati nel codice, ma non ancora validati con build e prove su hardware.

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
6. Aggiungere nelle impostazioni Shell attivazione, retention, limiti e pannello Cronologia.
7. Aurea Terminal è collegato alla stessa API pubblica; le altre app proprietarie dovranno essere aggiunte al manifesto immagine e avviate con il medesimo contesto capability.
8. Validare recupero della persistenza, revoca, trasferimenti grandi, interoperabilità tra app ed esclusione dei contenuti sensibili.

Il motore, l'adattatore storage, il trasporto IPC e l'integrazione Terminal/Shell sono ora collegati nel codice. La cronologia resta disattivata per impostazione predefinita e usa uno store volatile di sessione; la persistenza durevole, il pannello Cronologia e le impostazioni di retention restano da completare. Il blocco Clipboard non va dichiarato pronto per la ISO prima della build --locked e delle prove di integrazione su sessione reale.


## Piano di verifica

La matrice dettagliata dei test sul ciclo di vita, sicurezza, integrità, perdita/recupero, MIME e incollaggio è mantenuta nel [Piano di verifica Clipboard](../testing/CLIPBOARD-VERIFICATION-PLAN.it.md). Il piano distingue i test implementati dai criteri di rilascio che richiedono ancora esecuzione su Fedora e integrazione end-to-end.
