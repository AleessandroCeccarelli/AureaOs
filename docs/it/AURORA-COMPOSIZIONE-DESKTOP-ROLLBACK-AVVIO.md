<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# Composizione desktop — Errori di avvio e rollback

**Stato:** inventario basato sul codice sorgente e vincoli architetturali. Il documento registra il comportamento attuale di Shell e AURORA Runtime e definisce i principi di rollback per la futura composizione. Non introduce API e non afferma che AURORA Runtime o Aurea Session siano integrati nel desktop di produzione.

## 1. Ambito

Questo documento tratta gli errori durante l'avvio e il rilascio delle risorse acquisite prima che il desktop raggiunga lo stato pronto. È distinto dalla sequenza di avvio riuscita descritta in [Sequenza di avvio della composizione desktop](22-DESKTOP-COMPOSITION-STARTUP-SEQUENCE.md) e dall'arresto normale.

L'attuale entry point desktop continua a invocare il percorso Shell esistente. Il codice esaminato non costruisce `AuroraRuntime` e non chiama `AureaSession::open()`. Il rollback Shell attuale e i requisiti della futura composition root devono quindi rimanere distinti.

## 2. Principi di rollback

1. **Non rilasciare ciò che non è stato acquisito.** Se una fase di costruzione fallisce, non esiste una risorsa da ripulire, salvo che il costruttore abbia trasferito esplicitamente una proprietà parziale o documenti il proprio rollback.
2. **La risorsa viene rilasciata dal suo proprietario.** Shell unisce il worker del compositor; il worker rilascia il compositor; AURORA Runtime arresta i servizi registrati; il proprietario della sessione chiude le registrazioni dei dispositivi libseat.
3. **Rilasciare nell'ordine inverso delle dipendenze.** Arrestare i consumatori prima dei provider e rilasciare i descrittori duplicati prima di chiudere la registrazione di sessione da cui dipendono.
4. **Tentare le pulizie indipendenti anche dopo un errore.** Conservare e segnalare tutti gli errori di pulizia quando il contratto del proprietario lo consente; non confondere una pulizia best-effort con un successo.
5. **Non ripulire due volte la stessa risorsa.** Il trasferimento di proprietà e il momento in cui un proprietario cessa di esserne responsabile devono essere espliciti.
6. **Mantenere distinta la causa iniziale del fallimento dagli errori di rollback.** Gli errori di pulizia non devono cancellare il motivo per cui l'avvio è fallito.
7. **Non dichiarare riuscito il rollback solo perché un thread è stato unito o un oggetto rilasciato.** Il proprietario competente deve riportare l'esito del proprio contratto di pulizia.

Sono requisiti architetturali, non un nuovo gestore universale del rollback.

## 3. Percorsi attuali di errore nell'avvio Shell

Le osservazioni seguenti derivano dai file esaminati: `Aurea-Shell/aurea-shell/src/app.rs`, `app/compositor_worker.rs`, `app/readiness.rs`, `app/shutdown.rs` e `runtime/lifecycle.rs`.

| Punto di errore | Comportamento attuale nel codice | Confine / cautela |
|---|---|---|
| Fallisce la creazione del compositor da parte della factory | Il worker restituisce l'errore prima della readiness; il canale readiness si chiude e `await_compositor_ready` unisce il worker. | La costruzione appartiene al worker; il dispatch del compositor non è iniziato. |
| Fallisce il trasferimento della capability o la notifica di readiness | Il worker restituisce un errore; se la readiness non è stata ricevuta, il relativo helper unisce il worker. | Un compositor già costruito viene rilasciato quando la funzione termina o restituisce l'errore. |
| Il worker termina prima della readiness | L'helper di readiness lo unisce e converte il risultato in un errore Shell. | In questo percorso il worker non rimane distaccato. |
| Il receiver della capability si chiude dopo la readiness | Shell richiede l'arresto, elimina lo start sender, unisce il worker e restituisce un errore di inizializzazione. | Il worker è ancora in attesa del segnale di avvio; l'eliminazione del sender sblocca l'attesa. |
| Fallisce `ShellRuntime::start()` | Shell elimina lo start sender e unisce il worker del compositor. | Il segnale che avvia il dispatch non è ancora stato inviato. `ShellRuntime::start()` avvia il proprio lifecycle e poi attiva la sessione; se l'attivazione fallisce, chiama lifecycle stop prima di restituire l'errore. È comportamento del lifecycle Shell, non rollback AURORA Runtime. |
| Fallisce la registrazione del gestore di arresto | Shell chiama `runtime.stop()`, elimina lo start sender e unisce il worker. | Gli errori di pulizia vengono propagati prima dell'errore di inizializzazione e possono oscurare la causa originale. |
| Fallisce l'invio del segnale di avvio al compositor | Shell chiama `runtime.stop()`, richiede l'arresto, elimina il sender e unisce il worker. | Vengono tentate sia la pulizia del runtime sia quella del worker; gli errori di pulizia possono prevalere sull'errore di avvio. |
| La capability input-method risulta assente dopo l'avvio del dispatch | Shell tenta `runtime.stop()`, richiede l'arresto del compositor e unisce il worker. | L'errore di stop del runtime viene ignorato; viene propagato l'eventuale errore del join del compositor. |
| Fallisce la creazione del client input-method | Shell tenta `runtime.stop()`, richiede l'arresto del compositor e unisce il worker. | L'errore di stop del runtime viene ignorato; l'errore di join può prevalere su quello di creazione del client. |
| Termina l'event loop Shell | Shell arresta il client input-method, richiede l'arresto del compositor e unisce il worker. | Se l'event loop restituisce un errore, questo viene propagato prima del risultato del compositor. |

La tabella è un inventario, non un'approvazione del fatto che ogni ramo preservi allo stesso modo la causa primaria e tutti gli errori di pulizia. In particolare, il ramo di errore del trasferimento capability richiede l'arresto prima del join, mentre altri rami precedenti al dispatch si affidano all'eliminazione dello start sender per sbloccare il worker in attesa.

## 4. Comportamento attuale del rollback AURORA Runtime

L'attuale implementazione di `aurea-runtime` è indipendente dal percorso di avvio desktop esaminato.

Quando `AuroraRuntime::start_all()` avvia i servizi registrati:

1. Verifica che i servizi siano nello stato Registered e calcola l'ordine delle dipendenze.
2. Chiama `start()` per ciascun servizio seguendo tale ordine.
3. Se l'avvio di un servizio fallisce, lo marca Failed e chiama `stop()` sul servizio che ha fallito.
4. Arresta quindi i servizi completati in precedenza, in ordine inverso.
5. Registra gli errori di pulizia in `RuntimeError::StartFailed` e sigilla il runtime.

Il metodo `stop()` del servizio fallito viene tentato anche se il suo `start()` ha restituito un errore. Il contratto del servizio deve quindi definire il significato di `stop()` dopo un'inizializzazione parziale e renderlo sicuro in tale stato. Il runtime non può dedurre quali risorse interne siano state acquisite.

Il percorso separato `stop_all()` tenta di arrestare ogni servizio Ready in ordine inverso di avvio, registra gli errori, sigilla il runtime e svuota l'ordine di avvio. Non ritenta i servizi già marcati Failed da un rollback precedente.

Questi sono fatti dell'implementazione attuale. Non dimostrano che il runtime sia composto nel desktop o che le risorse della piattaforma esterne ai servizi registrati vengano ripristinate da esso.

## 5. Proprietà delle risorse Aurea Session

L'attuale `AureaSession` possiede le registrazioni dei dispositivi libseat nella propria mappa interna. `open_device()` restituisce un descrittore duplicato di proprietà del chiamante, mantenendo la registrazione originale libseat.

Il codice offre tre percorsi di pulizia:

- `close_device()` elimina il `SessionDevice` del consumatore e chiude la registrazione libseat corrispondente.
- `close_all_devices()` prende tutte le registrazioni e tenta di chiuderle una per una, restituendo il primo errore dopo averle tentate tutte.
- `Drop` tenta a sua volta di chiudere le registrazioni residue e registra gli errori.

Il contratto documentato di `close_all_devices()` richiede che i consumatori vengano prima arrestati e che i descrittori duplicati siano eliminati prima della chiusura delle registrazioni. `Drop` è un ripiego best-effort, non una prova di quiescenza ordinata dei consumatori.

L'entry point desktop esaminato non apre attualmente questa sessione. La sua pulizia non deve essere inserita nella descrizione del rollback Shell esistente come se fosse già eseguita in quel percorso.

## 6. Requisiti di rollback della futura composition root

Quando verrà implementata la composizione nativa, il rollback dovrà seguire il grafo reale di proprietà e dipendenze stabilito dal progetto approvato:

1. Interrompere l'accettazione di nuovo lavoro da parte dei componenti il cui avvio non è stato completato.
2. Arrestare solo i consumatori costruiti/avviati con successo o quelli che possiedono esplicitamente una pulizia per costruzione parziale.
3. Per ogni servizio avviato parzialmente, invocare una sola volta la pulizia documentata per quello stato.
4. Eseguire il rollback dei servizi AURORA avviati con successo in ordine inverso delle dipendenze.
5. Arrestare i consumatori della piattaforma e rilasciare i descrittori duplicati dei dispositivi di sessione.
6. Chiudere le registrazioni libseat residue attraverso l'unico proprietario di Aurea Session.
7. Rimuovere le sorgenti degli eventi della piattaforma e rilasciare le risorse della sessione/event loop nell'ordine definito dal rispettivo proprietario.
8. Unire i thread worker prima di rilasciare le risorse che potrebbero ancora utilizzare.

L'ordine esatto tra Shell, compositor, event loop della piattaforma e AURORA Runtime non può essere finalizzato finché il compositor ricostruito e la composition root di produzione non stabiliranno i reali confini di proprietà e thread. Non copiare automaticamente nella futura architettura l'ordine del worker legacy attuale.

## 7. Segnalazione degli errori e decisioni aperte

La futura composizione deve conservare almeno:

- la fase di avvio e la causa primaria;
- le risorse acquisite con successo;
- le azioni di pulizia tentate;
- le azioni di pulizia fallite;
- l'eventuale uso ancora in corso di una risorsa da parte di un proprietario o worker;
- se il sistema ha raggiunto uno stato terminale di errore sicuro.

Restano da decidere: rappresentazione degli errori a livello di composizione, modalità con cui una costruzione parziale segnala le risorse possedute, aggregazione degli errori di pulizia e modalità di join o terminazione dell'owner dell'event loop dopo un avvio fallito. Questi aspetti richiedono confini concreti dei proprietari; il documento non prescrive tipi Rust, trait, canali o enum di stato.

## 8. Contratti correlati

- [Mappa delle responsabilità della composizione desktop](21-DESKTOP-COMPOSITION-OWNERSHIP-MAP.md)
- [Sequenza di avvio della composizione desktop](22-DESKTOP-COMPOSITION-STARTUP-SEQUENCE.md)
- [Composition root desktop AURORA e proprietà della sessione](17-DESKTOP-COMPOSITION-SESSION-OWNERSHIP.md)
- [Coordinatore sessione e politica di errore](20-SESSION-COORDINATOR-DISPATCH-AND-FAILURE-POLICY.md)

Questo documento non autorizza modifiche a codice, API, test, build, CI, ISO o verifiche hardware.
