<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# Composizione desktop — Arresto normale

**Stato:** inventario basato sul codice sorgente e vincoli architetturali. Questo documento distingue l'attuale percorso di arresto Shell dal contratto di arresto richiesto per la futura composizione nativa. Non introduce API e non afferma che AURORA Runtime o Aurea Session siano integrati nel desktop di produzione.

## 1. Ambito

Questo documento tratta l'arresto ordinato dopo che il desktop ha raggiunto il proprio stato operativo. Non riguarda il rollback di un avvio fallito, descritto in [Errori di avvio e rollback della composizione desktop](23-DESKTOP-COMPOSITION-STARTUP-ROLLBACK.md), né la transizione temporanea libseat Disable descritta nei documenti 18 e 20.

Un arresto normale è un rilascio coordinato delle risorse secondo la proprietà: interrompere l'accettazione di nuovo lavoro, fermare i consumatori, rilasciare le loro risorse e infine liberare le risorse della piattaforma da cui dipendono. La conferma di un evento Seat Disable è un protocollo diverso e non deve essere usata come sinonimo di arresto dell'applicazione.

Il percorso desktop di produzione esaminato non costruisce ancora `AuroraRuntime` e non chiama `AureaSession::open()`. Il comportamento Shell attuale e i requisiti della futura composizione sono quindi documentati separatamente.

## 2. Percorso attuale di arresto Shell

Le sorgenti esaminate sono `Aurea-Shell/aurea-shell/src/app.rs`, `app/compositor_worker.rs`, `runtime/lifecycle.rs`, `session.rs` e `state.rs`.

### 2.1 Richiesta di arresto ed event loop Shell

- Il gestore di arresto pubblica `ShellEvent::ShutdownRequested` nell'event bus Shell.
- Anche il worker del compositor pubblica l'evento quando il dispatch termina o genera un panic.
- Il dispatcher Shell associa l'evento a `ShellRuntime::stop()`.
- Se il receiver degli eventi si disconnette, anche in quel caso l'event loop Shell chiama `stop()`.

### 2.2 Ciclo di vita dell'interfaccia Shell

L'attuale `ShellRuntime::stop()`:

1. Porta la `DesktopSession` Shell da Active o Locked attraverso Stopping fino a Stopped.
2. Elimina le risposte pendenti per l'inserimento del testo e gli incolla dalla cronologia Clipboard.
3. Elimina le richieste di consenso applicativo pendenti e rimuove i relativi riferimenti di presentazione/adapter, così le richieste senza risposta vengono annullate e non approvate.
4. Arresta lo stato del lifecycle Shell.

La `DesktopSession` Shell è un tracciatore del ciclo di vita dell'interfaccia. Questa operazione non chiude libseat, non arresta AURORA Runtime e non rilascia una sessione della piattaforma.

### 2.3 Client input-method e worker compositor

Dopo il ritorno dell'event loop Shell, `app.rs`:

1. Arresta il client input-method privato.
2. Richiede l'arresto del compositor tramite lo `ShutdownSignal` condiviso.
3. Esegue il join del worker compositor.
4. Restituisce prima il risultato dell'event loop Shell e, se questo è riuscito, il risultato del compositor.

Il worker possiede l'istanza del compositor sul proprio thread. Esegue il dispatch fino alla terminazione e poi ritorna, consentendo il rilascio dell'istanza sul thread proprietario. Il join è il punto di sincronizzazione lato Shell prima che il chiamante prosegua.

Questa è l'attuale organizzazione legacy Shell/compositor. Non deve essere assunta come topologia dei thread del futuro compositor dopo la ricostruzione.

## 3. Contratto attuale di arresto AURORA Runtime

L'attuale crate `aurea-runtime` non viene chiamato dal percorso di avvio desktop esaminato. La sua implementazione indipendente di `stop_all()`:

- percorre in ordine inverso l'ordine di avvio completato;
- invoca `stop()` solo sui servizi che si trovano nello stato Ready;
- tenta di arrestare gli altri servizi idonei anche se uno stop fallisce;
- marca i servizi arrestati correttamente come Stopped e quelli con errore come Failed;
- sigilla il runtime, svuota l'ordine di avvio e restituisce un errore aggregato se necessario.

Questo è l'arresto dei servizi secondo le dipendenze, non l'arresto della sessione della piattaforma. Non chiude Aurea Session, non rimuove una sorgente esterna dell'event loop, non esegue il join del worker compositor e non arresta la presentazione Shell. Queste risorse restano di proprietà dei rispettivi componenti.

## 4. Contratto attuale di rilascio Aurea Session

L'attuale `AureaSession` possiede il `Seat` libseat e le registrazioni originali dei dispositivi libseat. I consumatori ricevono descrittori duplicati di proprietà tramite `open_device()`.

Il codice della sessione offre:

- `close_device()` per eliminare il `SessionDevice` del consumatore e chiudere la registrazione libseat corrispondente;
- `close_all_devices()` per tentare la chiusura di tutte le registrazioni residue e restituire il primo errore;
- `Drop` come ripiego best-effort per le registrazioni ancora presenti.

La precondizione documentata per `close_all_devices()` è che i consumatori siano già stati arrestati e abbiano eliminato i descrittori duplicati. `Drop` non dimostra che i consumatori siano stati messi in quiescenza né che le chiusure esplicite siano riuscite.

Nel codice esaminato il tipo sessione non espone un metodo esplicito separato `close()`. Il futuro proprietario dovrà quindi definire la sequenza di rimozione delle sorgenti evento, chiusura delle registrazioni dei dispositivi e distruzione finale del Seat, senza inventare un secondo proprietario.

## 5. Sequenza richiesta per l'arresto della futura composizione

La futura composition root dovrà coordinare le responsabilità seguenti preservando la proprietà di ciascuna risorsa:

1. **Interrompere l'accettazione di nuovo lavoro.** Impedire che nuove operazioni desktop, richieste ai servizi e aperture di dispositivi di sessione entrino nel grafo di arresto.
2. **Fermare l'attività di presentazione.** Shell smette di accettare nuove interazioni utente e risolve o annulla le richieste pendenti secondo il contratto di proprietà di ciascuna richiesta.
3. **Arrestare client e consumatori dipendenti.** Fermare client come l'integrazione input-method prima delle risorse compositor/display che utilizzano. Arrestare i consumatori di dominio prima dei provider.
4. **Arrestare i servizi AURORA.** Arrestare i servizi registrati in ordine inverso delle dipendenze. Ogni servizio rilascia le risorse di cui è proprietario e segnala eventuali errori tramite il proprio risultato lifecycle.
5. **Mettere in quiescenza i consumatori dei dispositivi della piattaforma.** Garantire che Input, Display/KMS e ogni provider di periferiche gestito dalla sessione abbiano interrotto l'I/O ed eliminato i descrittori duplicati. Partecipano solo i componenti che possiedono effettivamente dispositivi gestiti dalla sessione.
6. **Chiudere le registrazioni dei dispositivi di sessione.** L'unico proprietario di Aurea Session chiude le registrazioni libseat residue dopo che i consumatori hanno rilasciato i duplicati.
7. **Rimuovere le sorgenti degli eventi della piattaforma.** Rimuovere le sorgenti libseat e le altre sorgenti della piattaforma dall'event loop solo quando nessun consumatore ancora attivo ne richiede il dispatch.
8. **Rilasciare sessione ed event loop.** Distruggere l'unica Aurea Session sul suo thread proprietario e poi rilasciare l'infrastruttura event loop secondo la sua effettiva proprietà.
9. **Eseguire il join dei worker posseduti.** Unire ogni worker prima di rilasciare risorse che potrebbe ancora utilizzare. La posizione esatta dei join rispetto agli stop dei servizi dipende dal grafo definitivo di thread e proprietà.

Questi sono vincoli di ordinamento, non un ordine totale già deciso. I servizi indipendenti possono essere arrestati secondo il proprio grafo di dipendenze. Il rapporto definitivo tra Shell, compositor, event loop della piattaforma e AURORA Runtime dovrà essere stabilito dopo che la ricostruzione del compositor avrà definito i proprietari effettivi.

## 6. Gestione degli errori durante l'arresto normale

L'arresto normale non deve trasformare un errore di pulizia in un falso successo:

- Tentare le operazioni di pulizia indipendenti anche se una precedente fallisce.
- Conservare l'identità del proprietario e della risorsa associata a ogni errore.
- Non chiudere Aurea Session mentre un consumatore potrebbe ancora usare un descrittore duplicato.
- Non distruggere un event loop mentre una sorgente registrata o un worker ne richiede ancora l'esistenza.
- Non ripetere alla cieca uno stop fallito, salvo che il contratto del servizio definisca esplicitamente la sicurezza dei tentativi successivi.
- Non dichiarare il desktop completamente arrestato mentre un worker di proprietà potrebbe essere ancora attivo o una risorsa necessaria si trova in uno stato incerto.

AURORA Runtime tenta già di arrestare tutti i servizi Ready idonei durante `stop_all()`, ma registra gli errori e svuota il proprio ordine di avvio. Non coordina autonomamente tentativi successivi né risorse della piattaforma. La segnalazione a livello di composizione e il recupero dopo un arresto parziale restano decisioni aperte.

## 7. Distinzione tra arresto e Seat Disable

Un evento libseat Disable indica una perdita temporanea dell'accesso al seat, non una richiesta di terminare il desktop. Richiede il contratto di quiescenza limitata e conferma dei partecipanti descritto nei documenti 18 e 20.

L'arresto normale è terminale per la composizione desktop corrente: arresta i servizi, rilascia le registrazioni dei dispositivi, rimuove le sorgenti evento e distrugge la sessione. Non chiamare `Seat::disable()` come sostituto di questa sequenza e non trattare il blocco/sblocco dell'interfaccia Shell come una transizione del seat.

## 8. Decisioni lasciate intenzionalmente aperte

Questo documento non sceglie:

- il tipo o la struttura modulare della futura composition root;
- la topologia definitiva dei thread e il proprietario dell'event loop;
- l'handshake esatto di arresto Shell/compositor dopo la ricostruzione del compositor;
- quali servizi specifici siano obbligatori o facoltativi durante l'arresto;
- una nuova API di arresto dei servizi, un supervisore globale o un event bus tra servizi;
- una politica di retry o una deadline numerica senza un contratto verificato del proprietario interessato.

Queste decisioni richiedono confini concreti dei servizi e dei thread. Mantenere modulare l'implementazione e definire il contratto di pulizia di ciascun proprietario prima di integrarlo nella composizione.

## 9. Contratti correlati

- [Mappa delle responsabilità della composizione desktop](21-DESKTOP-COMPOSITION-OWNERSHIP-MAP.md)
- [Sequenza di avvio della composizione desktop](22-DESKTOP-COMPOSITION-STARTUP-SEQUENCE.md)
- [Errori di avvio e rollback della composizione desktop](23-DESKTOP-COMPOSITION-STARTUP-ROLLBACK.md)
- [Composition root desktop AURORA e proprietà della sessione](17-DESKTOP-COMPOSITION-SESSION-OWNERSHIP.md)
- [Coordinatore sessione e politica di errore](20-SESSION-COORDINATOR-DISPATCH-AND-FAILURE-POLICY.md)

Questo documento non autorizza modifiche a codice, API, test, build, CI, ISO o verifiche hardware.
