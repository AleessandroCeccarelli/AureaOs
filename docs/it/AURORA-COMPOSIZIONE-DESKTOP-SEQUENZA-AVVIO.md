<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# Composizione desktop — Sequenza di avvio

**Stato:** sequenza attuale verificata sulle sorgenti e vincoli architetturali per la futura composizione. Non viene definita alcuna API di implementazione.

## 1. Ambito

Questo documento tratta soltanto l'ordine di avvio e i confini di readiness. La pulizia dopo un errore di avvio appartiene a un documento separato; l'arresto normale è un'altra decisione. Questo documento non autorizza l'implementazione.

## 2. Sequenza di avvio attualmente presente nel codice

### 2.1 Preparazione del processo — entry point desktop

Attualmente `components/aurea-desktop/src/main.rs`:

1. Inizializza, quando possibile, la diagnostica persistente.
2. Carica preferenze di lingua, layout tastiera e wallpaper/workspace, applicando i fallback previsti quando le preferenze opzionali non sono disponibili.
3. Crea il servizio opzionale per il layout tastiera usando il percorso configurato delle regole XKB.
4. Costruisce la factory del compositor e le fornisce lo stato persistito di workspace e wallpaper.
5. Invoca l'entry point dell'applicazione Shell.

Questi passaggi preparano il desktop. Non aprono Aurea Session e non avviano AURORA Runtime.

### 2.2 Preparazione Shell — prima della creazione del thread compositor

`Aurea-Shell/aurea-shell/src/app.rs` crea controller Shell, canali, ShellRuntime e le informazioni per la creazione del compositor. Collega le integrazioni di proprietà Shell e prepara il segnale di arresto e i canali per handshake di readiness e trasferimento della capability.

Questa preparazione crea gli oggetti scambiati tra Shell e compositor. Non significa che il compositor stia già eseguendo il dispatch delle richieste Wayland.

### 2.3 Costruzione del compositor e readiness

La Shell avvia `compositor_worker::run` su un thread dedicato. Su quel thread:

1. La factory crea il servizio compositor.
2. Il worker acquisisce la capability privata per l'input method.
3. Il worker trasferisce la capability alla Shell.
4. Il worker comunica la readiness.
5. Il worker attende il segnale esplicito di avvio prima di entrare nel dispatch del compositor.

L'handshake attuale certifica quindi la costruzione del compositor e il trasferimento della capability. Non certifica che l'event loop del compositor stia già eseguendo il dispatch.

Se il worker termina prima di comunicare la readiness, `readiness::await_compositor_ready` lo attende e restituisce un errore, senza lasciare il thread scollegato.

### 2.4 Shell Runtime e avvio del dispatch

Dopo la readiness del compositor e il trasferimento della capability, la Shell avvia il proprio `ShellRuntime`. Registra poi il gestore di arresto e invia al worker compositor il segnale di avvio.

Solo quando il worker inizia il dispatch del compositor, la Shell crea il client privato dell'input method: il suo primo roundtrip del registro Wayland richiede infatti un server che stia eseguendo il dispatch. Successivamente la Shell entra nel proprio event loop.

Questo ordine è una proprietà osservata dell'implementazione Shell attuale. Non deve essere generalizzato affermando che AURORA Runtime o Aurea Session facciano già parte dell'avvio desktop.

## 3. Vincoli per la futura composizione

Quando la composizione desktop nativa verrà ricostruita attorno ad AURORA e Aurea Session, dovranno essere rispettati questi confini:

1. **Costruire prima l'infrastruttura proprietaria del thread.** Event loop e contesto proprietario delle risorse di piattaforma non-`Send` devono essere stabiliti sul thread che le utilizzerà.
2. **Acquisire la sessione autorevole prima dei dispositivi che ne dipendono.** Una sola istanza di Aurea Session deve essere posseduta dal coordinatore della composizione. I consumatori dei dispositivi devono usare quella stessa istanza; nessun consumer può aprire nodi gestiti dal seat prima che la sessione conceda l'accesso.
3. **Registrare il dispatch degli eventi di sessione prima che i consumer dipendenti possano attenderlo.** Un'operazione di servizio che richiede lavoro sul thread proprietario non deve bloccare l'avvio prima che l'event loop possa eseguire il dispatch e gestire quel lavoro.
4. **Costruire i consumer prima di dichiararli pronti.** Un consumer che necessita di un dispositivo di sessione non è pronto per il solo fatto che il suo oggetto Rust esiste. Devono riuscire l'acquisizione delle risorse e la sua inizializzazione.
5. **Registrare la partecipazione alla pausa solo quando esiste il teardown.** Un consumer non deve essere dichiarato partecipante alla sessione finché non può fermare l'I/O, rilasciare i descrittori duplicati e chiudere la propria registrazione secondo i documenti 18 e 20.
6. **Avviare i servizi AURORA generici secondo le dipendenze.** Registrazione e validazione delle dipendenze precedono `AuroraRuntime::start_all()`. La readiness del Runtime riguarda soltanto i servizi registrati: non prova che le altre risorse del thread proprietario o la presentazione Shell siano pronte.
7. **Avviare la presentazione dopo le dipendenze necessarie.** La Shell non deve esporre controlli per servizi che non hanno raggiunto la propria condizione di readiness.
8. **Pubblicare la readiness desktop per ultima.** La readiness desktop è un risultato della composizione, non un sinonimo della costruzione del compositor, dell'acquisizione della sessione o dell'avvio del Runtime presi singolarmente.

## 4. Readiness a livelli distinti

Mantenere separati questi concetti:

- **Costruito:** l'oggetto esiste; non ne deriva alcuna garanzia operativa.
- **Risorse pronte:** il componente ha acquisito e verificato le risorse di propria competenza.
- **Dispatch pronto:** l'event loop proprietario sta effettivamente eseguendo il dispatch degli eventi necessari al componente.
- **Servizio pronto:** il servizio ha completato il proprio contratto di avvio.
- **Desktop pronto:** tutte le dipendenze obbligatorie della composizione sono pronte e il livello di presentazione può operare in sicurezza.

I servizi opzionali possono restare indisponibili senza bloccare la readiness desktop soltanto se la loro natura opzionale e il comportamento degradato sono dichiarati esplicitamente. Le dipendenze obbligatorie devono bloccare la readiness dei servizi che dipendono da esse.

## 5. Decisioni lasciate intenzionalmente aperte

Questa sequenza non sceglie:

- il futuro modulo di composition root di produzione o i nomi dei tipi Rust;
- la topologia esatta degli event loop o se tutti i servizi condivideranno un solo loop;
- un canale di comando tra thread prima che un consumer concreto ne abbia bisogno;
- l'inventario definitivo dei servizi obbligatori e opzionali;
- il punto d'integrazione tra Shell e AURORA Runtime;
- le meccaniche di rollback dell'avvio o l'ordine dell'arresto normale.

Queste decisioni appartengono ai rispettivi contratti dedicati. In particolare, non inserire `AureaSession` dentro `ServiceLifecycle: Send + Sync` e non confondere `DesktopSession` della Shell con la sessione libseat.

## 6. Stato delle sorgenti e blocco

Il manifest desktop attuale non dipende da `aurea-runtime` né da `aurea-session`; l'entry point desktop attuale non costruisce nessuno dei due. La sequenza distingue quindi l'avvio Shell osservato dai requisiti per la futura composizione AURORA.

La callback Disable di `AureaSession::open()` conferma ancora l'evento dentro la callback, prima della quiescenza dei consumer. I documenti 18 e 20 definiscono il comportamento richiesto per il target; questa discrepanza nelle sorgenti resta un blocco per dichiarare un avvio di produzione consapevole della sessione.

Questo documento non autorizza modifiche a codice, API, test, build, CI, ISO o hardware.

## 7. Contratti correlati

- [Composizione desktop — Mappa delle responsabilità attuali](21-DESKTOP-COMPOSITION-OWNERSHIP-MAP.md)
- [Sospensione e conferma Disable della sessione](18-SESSION-DISABLE-QUIESCENCE-ACKNOWLEDGEMENT.md)
- [Inventario dei partecipanti alla sospensione](19-SESSION-PAUSE-PARTICIPANT-INVENTORY.md)
- [Coordinatore sessione e politica di errore](20-SESSION-COORDINATOR-DISPATCH-AND-FAILURE-POLICY.md)
