<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# Coordinatore sessione — Confine di integrazione nel desktop

**Stato:** contratto architetturale per integrare il futuro coordinatore Aurea Session nel desktop ricostruito. Questo documento definisce proprietà e semantica d'integrazione, non API Rust né un'implementazione. Non sono state eseguite né autorizzate build, test, CI, ISO o verifiche hardware.

## 1. Scopo e decisione

La composition root del desktop è l'unica proprietaria del coordinatore Aurea Session, della sua singola istanza AureaSession basata su libseat, della registrazione della relativa event source e delle registrazioni dei partecipanti effettivamente attivi.

Il coordinatore è un meccanismo d'integrazione della sessione di piattaforma. Non è:
- un servizio AURORA Runtime;
- un sottosistema Shell;
- un sostituto delle politiche dei domini Input, Display o Device Lighting;
- un event bus generico o un gestore universale del ciclo di vita.

La composition root collega questi proprietari senza fonderne le responsabilità.

## 2. Fatti del sorgente attuale e blocchi

Il sorgente attuale su `main` stabilisce che:

- `AureaSession` possiede `libseat::Seat` e le registrazioni dei dispositivi aperti tramite esso.
- `libseat::Seat` non è `Send` né `Sync`. L'attuale adapter Input usa intenzionalmente la stessa sessione tramite semantica `Rc<RefCell<AureaSession>>` sul medesimo thread.
- `AureaSession::create_event_source()` può creare una source generica Calloop per la readiness del FD libseat duplicato. Il proprietario deve comunque eseguire il dispatch della sessione quando la source diventa leggibile.
- `AureaSession::dispatch()` chiama `seat.dispatch(0)`, raccoglie gli eventi tradotti e aggiorna lo stato active della sessione.
- L'attuale callback Disable in `AureaSession::open()` chiama `seat.disable()` all'interno della callback e solo successivamente accoda `SessionEvent::Pause`. Questo viola il contratto di quiescenza prima della conferma definito nei documenti 18 e 20.
- Il manifest del desktop di produzione non dipende attualmente da `aurea-session` o `aurea-runtime`; l'entry point non apre Aurea Session né costruisce AuroraRuntime.
- La Shell attuale crea e possiede un worker compositor dedicato. Quel worker crea ed esegue il dispatch del compositor sul proprio thread. Questo non lo rende automaticamente il proprietario approvato di Aurea Session.

Sono osservazioni sul sorgente attuale, non prove di una composizione desktop nativa funzionante. L'ordine della callback è un blocco: l'implementazione corrente della sessione non può essere presentata come conforme al contratto del coordinatore finché quel comportamento non sarà riprogettato e verificato.

## 3. Proprietà e direzione delle dipendenze

La futura direzione delle dipendenze è:

```text
Aurea Desktop composition root
  |
  +-- Session coordinator
  |     +-- una AureaSession / libseat Seat
  |     +-- registrazione event source libseat
  |     +-- registrazioni dei partecipanti attivi
  |
  +-- AURORA Runtime
  |     +-- registrazione dei servizi di dominio
  |     +-- avvio / rollback / arresto per dipendenze
  |
  +-- proprietario dell'event loop di piattaforma
  |     +-- dispatch della source sessione sul thread proprietario del Seat
  |
  +-- consumatori di dominio
  |     +-- Input possiede politiche input e teardown libinput
  |     +-- Display possiede politiche DRM/KMS e teardown
  |     +-- un provider periferiche legato alla sessione possiede il proprio teardown
  |
  +-- Aurea Shell
        +-- presentazione e interazione utente
        +-- consuma readiness e proiezioni dei domini
```

La composition root possiede assemblaggio e coordinamento. Non assorbe le politiche dei domini.

Il coordinatore può invocare un confine ristretto del ciclo di vita di un partecipante, ma non decide come Input rilascia libinput, come Display mette in quiescenza DRM/KMS o come un provider periferico arresta il proprio protocollo. Queste operazioni restano di proprietà del dominio interessato.

La direzione delle dipendenze deve restare unidirezionale:
- il coordinatore non dipende da Shell;
- Aurea Session non dipende da Input, Display, Shell o AURORA Runtime;
- i servizi di dominio possono dipendere da un confine ristretto di accesso alla sessione fornito dalla composition, ma non creano un altro seat;
- Shell consuma stato dei servizi e della presentazione e invia richieste utente tramite i propri contratti; non possiede né fa da proxy al Seat grezzo.

## 4. Integrazione con thread proprietario ed event loop

Seat, AureaSession e le operazioni che prendono in prestito o modificano la sessione restano su un unico thread proprietario. L'event loop che esegue il dispatch del FD libseat deve operare sullo stesso thread.

La topologia definitiva dell'event loop resta intenzionalmente aperta perché il compositor è in ricostruzione. Non si deve presumere che l'attuale worker compositor Shell sia il proprietario permanente. Il proprietario potrà essere un futuro event loop della composition desktop o un altro loop di piattaforma esplicitamente selezionato, ma la decisione dovrà seguire la ricostruzione del compositor e il modello di threading dei servizi.

La semantica d'integrazione richiesta è:

1. Stabilire l'event loop sul thread proprietario e il contesto del coordinatore.
2. Aprire esattamente una AureaSession su quel thread.
3. Registrare la readiness del FD libseat nello stesso event loop.
4. Eseguire il dispatch della sessione solo quando la source segnala readiness (oltre all'eventuale dispatch iniziale controllato durante l'avvio).
5. Mantenere il dispatch non bloccante rispetto alle altre attività desktop; niente polling continuo o busy loop.
6. Elaborare una transizione Disable pendente prima di ammettere un altro batch di lavoro che richiede la sessione.
7. Rimuovere la source di readiness prima di distruggere la sessione, sul thread proprietario.

La event source segnala soltanto la readiness. Non trasferisce la proprietà del Seat e non rende il Seat thread-safe. Ogni FD duplicato usato dalla source dell'event loop deve avere un ciclo di vita chiaramente posseduto e non deve essere confuso con una registrazione di dispositivo della sessione.

Questo contratto non seleziona framework dell'event loop, topologia dei thread, canali, tipi di callback o API Rust.

## 5. Integrazione della transizione Disable

Il coordinatore deve implementare la sequenza semantica definita nei documenti 18 e 20:

1. L'event loop proprietario segnala che la source libseat è leggibile.
2. Il proprietario esegue il dispatch libseat mantenendo soltanto il breve borrow della sessione necessario al dispatch.
3. La callback libseat esegue esclusivamente bookkeeping limitato: marca Disable come pendente e impedisce nuove aperture di dispositivi; non invoca i partecipanti di dominio e non conferma Disable prematuramente.
4. Il dispatch termina e il borrow mutabile della sessione viene rilasciato.
5. Il coordinatore invoca sul thread proprietario i partecipanti richiesti attualmente registrati.
6. Ogni partecipante blocca nuove operazioni e I/O, rilascia i descrittori duplicati e chiude le registrazioni della sessione di propria competenza; restituisce un risultato esplicito Quiesced o Failed.
7. Solo quando tutti i partecipanti richiesti restituiscono Quiesced il coordinatore riprende in prestito la sessione e conferma Disable.
8. Il coordinatore pubblica la transizione completata ai client della composition solo dopo il successo della conferma.

Le callback dei partecipanti devono essere eseguite fuori dal borrow mutabile `RefCell` usato per il dispatch. Questo evita il borrow reentrante quando il percorso di chiusura libinput deve accedere alla stessa AureaSession.

Il coordinatore non deve attendere attività che richiedono lo stesso event loop proprietario bloccato. Il lavoro dei partecipanti è limitato da un'unica deadline verificata; un timeout equivale a Failed, mai a successo. Se la quiescenza non può essere dimostrata, si applica il comportamento fail-closed del documento 20. Non dichiarare una pausa ordinata.

L'attuale implementazione della callback non soddisfa questa sequenza. Una futura implementazione dovrà conciliare i requisiti di conferma della callback libseat con il confine dei partecipanti; non basta spostare la chiamata esistente a `seat.disable()` in un altro punto senza dimostrare la correttezza della callback e della deadline rispetto alla versione/backend libseat selezionati.

## 6. Enable e recupero dei partecipanti

Dopo che Enable è stato eseguito in dispatch sul thread proprietario, il coordinatore può consentire ai partecipanti di tentare la riacquisizione. Ogni partecipante:
- ottiene nuovo accesso tramite la stessa autorità AureaSession;
- riapre i dispositivi necessari di propria competenza;
- verifica identità, capacità e stato operativo;
- pubblica la propria disponibilità soltanto dopo la verifica.

I vecchi descrittori duplicati e le vecchie generazioni di risorse non vengono mai riutilizzati. Il coordinatore non dichiara tutti i servizi pronti in seguito a un singolo evento Enable.

Un partecipante che non riesce a recuperare resta indisponibile. Una sessione nello stato Failed non viene ripristinata automaticamente da Enable; il recupero controllato deve ricostruire lo stato dei proprietari interessati secondo il documento 20.

## 7. Confine di registrazione dei partecipanti

La composition root/coordinatore registra soltanto consumatori effettivi che possiedono attualmente risorse gestite da libseat e dispongono di un percorso di teardown completo.

La registrazione può avvenire soltanto dopo che:
- il consumatore è stato costruito;
- le risorse gestite dalla sessione sono state acquisite;
- il consumatore può fermare il nuovo lavoro, mettere in quiescenza l'I/O, rilasciare i descrittori duplicati e chiudere le proprie registrazioni.

La registrazione viene rimossa dopo il completamento del teardown. Non registrare partecipanti segnaposto in base al catalogo dei servizi, al nome di un crate o a una voce della roadmap futura.

Un componente che usa esclusivamente sysfs o un'altra risorsa non gestita da libseat non è automaticamente un partecipante della sessione. Un provider misto partecipa soltanto per le risorse il cui accesso è gestito da questa autorità AureaSession. L'inventario del documento 19 resta autorevole per le evidenze attuali e la partecipazione futura condizionale.

## 8. Confini AURORA Runtime e Shell

AURORA Runtime conserva il contratto tecnologicamente neutrale `ServiceLifecycle: Send + Sync`, con `start()` e `stop()`. AureaSession non deve essere forzata dentro questo contratto: libseat Seat è vincolato al thread proprietario e non è Send/Sync.

La composition root coordina il coordinatore di sessione attorno ad avvio, rollback e arresto di AURORA Runtime. La readiness del Runtime significa soltanto che i servizi registrati hanno raggiunto il proprio stato di ciclo di vita; non implica readiness della sessione, dell'event loop o del desktop.

Shell resta un consumatore di presentazione e interazione. Non deve:
- costruire o possedere AureaSession;
- eseguire il dispatch del FD libseat;
- confermare Disable;
- registrare partecipanti segnaposto;
- diventare una dipendenza del coordinatore di sessione.

La composition root potrà esporre a Shell readiness dei servizi e stato a livello di dominio tramite un futuro confine esplicitamente progettato. La proiezione o il trasporto dei comandi restano da decidere finché non saranno noti il compositor ricostruito e il modello di threading Shell. Non introdurre ora un bus globale o un canale cross-thread speculativo.

## 9. Avvio, rollback e arresto normale

L'avvio segue i vincoli di proprietà dei documenti 22 e 23:
- stabilire l'event loop proprietario prima che i consumatori legati alla sessione possano attendere il suo intervento;
- aprire una sola AureaSession e registrare la sua source;
- eseguire il dispatch dello stato iniziale della sessione;
- costruire i consumatori usando la stessa autorità;
- registrare i partecipanti soltanto quando il teardown è disponibile;
- avviare i servizi AURORA nell'ordine delle dipendenze;
- pubblicare ogni stato di readiness soltanto dopo che il proprietario ha verificato le proprie risorse;
- avviare la presentazione dopo che le dipendenze richieste sono pronte.

In caso di errore durante l'avvio, eseguire il rollback soltanto delle risorse realmente acquisite, in ordine inverso alle dipendenze, mantenendo la sessione finché i consumatori non hanno rilasciato i descrittori.

L'arresto normale segue il documento 24: bloccare nuove richieste e presentazione, arrestare consumatori e servizi dipendenti, rilasciare descrittori e registrazioni gestiti dalla sessione, rimuovere la source libseat e infine distruggere AureaSession sul thread proprietario. I worker devono essere terminati prima di rilasciare le risorse a cui potrebbero ancora accedere. L'ordine esatto tra compositor ricostruito, Shell, Runtime e loop di piattaforma dipende dal grafo definitivo delle responsabilità.

## 10. Decisioni lasciate intenzionalmente aperte

Questo contratto non seleziona:
- framework, topologia o modulo proprietario definitivo dell'event loop;
- tipo Rust, trait, callback o rappresentazione interna del coordinatore;
- interfaccia definitiva di readiness/proiezione verso Shell;
- canali per richieste cross-thread;
- timeout numerico prima della verifica del contratto libseat/backend supportato;
- ordine dei partecipanti oltre all'esecuzione deterministica e alla deadline condivisa;
- supervisor generico, event bus o API pause/resume del Runtime.

Ogni decisione va risolta soltanto quando il relativo proprietario e consumatore concreto saranno ricostruiti. Non implementare interfacce speculative.

## 11. Contratti correlati

- [Composizione desktop — Proprietà della sessione](../architecture/AURORA/17-DESKTOP-COMPOSITION-SESSION-OWNERSHIP.md)
- [Sessione Disable — Quiescenza e conferma](../architecture/AURORA/18-SESSION-DISABLE-QUIESCENCE-ACKNOWLEDGEMENT.md)
- [Sessione Pause — Inventario dei partecipanti](../architecture/AURORA/19-SESSION-PAUSE-PARTICIPANT-INVENTORY.md)
- [Coordinatore sessione — Dispatch e politica degli errori](../architecture/AURORA/20-SESSION-COORDINATOR-DISPATCH-AND-FAILURE-POLICY.md)
- [Composizione desktop — Mappa delle responsabilità](../architecture/AURORA/21-DESKTOP-COMPOSITION-OWNERSHIP-MAP.md)
- [Composizione desktop — Sequenza di avvio](../architecture/AURORA/22-DESKTOP-COMPOSITION-STARTUP-SEQUENCE.md)
- [Composizione desktop — Errori di avvio e rollback](../architecture/AURORA/23-DESKTOP-COMPOSITION-STARTUP-ROLLBACK.md)
- [Composizione desktop — Arresto normale](../architecture/AURORA/24-DESKTOP-COMPOSITION-NORMAL-SHUTDOWN.md)

Questo documento non autorizza modifiche a codice o API, test, build, CI, ISO o verifiche hardware.
