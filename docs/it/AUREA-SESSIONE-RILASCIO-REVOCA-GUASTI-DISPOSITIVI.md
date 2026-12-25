<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# Aurea Session — Rilascio dispositivi, revoca e gestione dei guasti parziali

**Stato:** contratto architetturale per il rilascio dei dispositivi e la revoca della sessione. Registra il comportamento attuale del sorgente e definisce la semantica di sicurezza desiderata. Non definisce API Rust né autorizza implementazioni. Non sono state eseguite né autorizzate modifiche al codice, build, test, CI, ISO o verifiche hardware.

## 1. Scopo

Questo contratto completa il ciclo di vita tra acquisizione dei dispositivi (documento 26), teardown dei consumatori, chiusura delle registrazioni libseat e revoca forzata della sessione.

Regola fondamentale:

**Una risorsa è rilasciata soltanto quando il proprietario può dimostrare che il descrittore del consumatore non è più utilizzabile e che la registrazione libseat corrispondente ha raggiunto un esito terminale noto.**

Una chiusura fallita, un token abbandonato, una voce rimossa da una mappa o un messaggio nei log non dimostrano il rilascio.

## 2. Comportamento attuale del sorgente su main

L'implementazione esaminata si comporta così:

1. `AureaSession::close_device()` estrae l'ID della registrazione, rilascia il `SessionDevice` ricevuto, rimuove il `libseat::Device` dalla mappa interna e poi chiama `seat.close_device()`. Se la chiamata fallisce, la voce è già stata rimossa.
2. `AureaSession::close_all_devices()` estrae l'intera mappa prima di tentare ogni chiusura. Prova tutte le voci, ma quelle fallite non restano nella mappa.
3. `AureaSession::Drop` tenta di chiudere le registrazioni rimanenti e scrive gli errori su stderr. Drop non può restituire un risultato strutturato alla composition root.
4. Se la duplicazione del descrittore fallisce in `open_device()`, il codice tenta di chiudere il dispositivo libseat appena aperto. Se falliscono sia duplicazione sia rollback, i due errori vengono combinati nella diagnostica restituita, ma la registrazione il cui rollback è fallito non viene conservata nella mappa della sessione.
5. L'adapter Input rilascia il descrittore di libinput prima di tentare il borrow di AureaSession e la chiusura del SessionDevice associato. Se il borrow fallisce, registra un errore; la registrazione resta trattenuta da AureaSession, ma l'adapter ha già rimosso la propria associazione locale e non dispone di un esito immediato per quel dispositivo.
6. L'attuale callback Disable conferma la disattivazione tramite `seat.disable()` prima che i consumatori siano in quiescenza. Il problema è già documentato nei documenti 18, 20 e 25.

Sono osservazioni del sorgente, non affermazioni che una chiusura sia già fallita su hardware. Evidenziano i casi in cui il codice attuale non conserva o non comunica l'intero esito della pulizia.

## 3. Stati delle risorse e prova del rilascio

L'architettura deve distinguere questi esiti concettuali per ogni registrazione gestita dalla sessione:

| Stato | Significato | È sicuro dichiararla rilasciata? |
|---|---|---|
| Acquired | Registrazione sessione e descrittore consumatore attivi | No |
| Quiescing | Il proprietario ha bloccato nuove operazioni e sta fermando l'uso | No |
| ConsumerReleased | Tutti i duplicati del consumatore e l'I/O dipendente sono terminati | Non ancora |
| ClosePending | Il proprietario sessione sta tentando la chiusura libseat | No |
| Released | Risorse del consumatore rilasciate e chiusura libseat riuscita | Sì |
| CloseFailed | La chiusura libseat ha restituito errore; esito/ripetibilità non accertati | No |
| RevokedExternally | Backend/libseat ha revocato l'accesso; i descrittori locali possono esistere ancora | Non da solo |
| Unknown | Proprietà o risultato della chiusura non dimostrabili | No |

Sono stati semantici, non varianti enum proposte né un obbligo di aggiungere un campo di stato a ogni tipo esistente.

La chiusura di un descrittore, la sua inutilizzabilità o il rilascio da parte di un proprietario non dimostrano che tutti i duplicati siano stati rilasciati. Allo stesso modo, abbandonare il token SessionDevice non chiude la registrazione libseat originale se l'operazione di chiusura corrispondente non è stata completata.

La composition root deve distinguere:
- rilascio del descrittore del consumatore;
- esito della chiusura della registrazione libseat;
- conferma di Disable/revoca dell'intera sessione;
- distruzione finale del proprietario della sessione.

Non ridurre questi risultati a un unico booleano come `closed`.

## 4. Protocollo di chiusura normale

Per un dispositivo, l'ordine semantico obbligatorio è:

1. Bloccare nuove operazioni e nuove duplicazioni per il consumatore interessato.
2. Mettere in quiescenza l'I/O in corso secondo la politica di teardown limitata del dominio.
3. Distruggere o scollegare il provider/contesto proprietario del descrittore.
4. Rilasciare ogni descrittore duplicato posseduto dal consumatore e dagli oggetti subordinati.
5. Restituire il token della registrazione corrispondente al proprietario Aurea Session.
6. Tentare la chiusura della registrazione libseat sul thread proprietario del Seat.
7. Registrare l'esito esplicito prima di dichiarare il dispositivo completamente rilasciato.
8. Rimuovere il tracciamento del partecipante/risorsa soltanto quando l'esito è noto e il proprietario non ha più responsabilità sulla risorsa.

Il consumatore di dominio possiede i passaggi 1–5. Aurea Session possiede il passaggio 6 e l'esito della registrazione. Il coordinatore composition/session osserva e coordina la transizione complessiva; non chiude descrittori dietro le spalle di un consumatore attivo.

Un dominio può dichiarare conclusa la quiescenza I/O prima della chiusura libseat, ma il coordinatore non deve interpretarla come rilascio completo della registrazione. La distinzione è importante per Disable e arresto.

## 5. Chiusura fallita e sicurezza dei tentativi ripetuti

Un errore di chiusura libseat deve essere trattato come operazione terminale incerta, salvo che il contratto dell'API/backend libseat selezionato dimostri esplicitamente il contrario.

Regole obbligatorie:

- Non rimuovere silenziosamente l'unica traccia di una registrazione prima di conoscerne l'esito di chiusura.
- Non presumere che una chiusura fallita possa essere ripetuta con lo stesso `Device`: la chiamata potrebbe consumare la proprietà o eseguire parzialmente l'operazione backend.
- Non riprovare riaprendo il percorso. Si crea una nuova registrazione senza risolvere quella precedente.
- Non dichiarare Released soltanto perché il descrittore del consumatore è stato rilasciato.
- Conservare l'errore originale e l'identità della registrazione interessata nella diagnostica privata e nella segnalazione dei guasti della composition.
- Se l'API consuma la registrazione anche in caso di errore, registrare che l'handle locale non è più disponibile e classificare l'esito come incerto; non inventare un handle per il retry.
- Se il contratto API dimostra che la registrazione resta valida dopo uno specifico errore, un eventuale retry deve essere esplicito, limitato e specifico per quel caso verificato.
- Le chiusure indipendenti e sicure devono comunque essere tentate; un errore non deve saltare silenziosamente la pulizia delle altre risorse.
- Una chiusura fallita lascia la sessione/composition in uno stato degradato o Failed. Le nuove aperture devono restare bloccate dove la sicurezza della proprietà non è dimostrabile.

Questo documento non seleziona un ciclo universale di retry, un timeout o un'API di recupero.

## 6. Guasti parziali nella pulizia di più dispositivi

Una sessione può possedere più registrazioni. La pulizia deve conservare un esito per ogni registrazione, invece di ridurre tutto al solo primo errore.

Il risultato semantico di un ciclo di pulizia deve distinguere:
- registrazioni chiuse con successo;
- registrazioni la cui chiusura ha restituito errore;
- registrazioni non tentate perché il proprietario non poteva procedere in sicurezza;
- registrazioni il cui consumatore mantiene un duplicato attivo o incerto;
- registrazioni revocate forzatamente dal backend;
- registrazioni il cui stato è sconosciuto.

Il proprietario deve tentare le chiusure indipendenti sicure e conservare un rapporto completo dei guasti. Non deve svuotare tutti i record di proprietà prima di averne registrato gli esiti.

Se alcuni dispositivi vengono chiusi e altri falliscono:
- le registrazioni rilasciate correttamente restano Released;
- quelle fallite o incerte restano visibili al proprietario come irrisolte;
- il partecipante non dichiara quiescenza completa se possiede ancora una risorsa sessione irrisolta;
- il coordinatore segue la politica fail-closed del documento 20;
- l'arresto prosegue per le pulizie indipendenti, ma non può dichiarare il rilascio completo di tutte le risorse.

Struttura dati ed error type pubblici restano da decidere.

## 7. Duplicazione dei descrittori e uso scorretto dei token

Il token SessionDevice e il suo descrittore sono correlati ma non intercambiabili.

Invarianti obbligatori:

- Ogni descrittore duplicato ha un proprietario esplicito.
- Il proprietario chiude il proprio duplicato prima di restituire la registrazione SessionDevice.
- Il token non deve essere abbandonato mentre un duplicato del consumatore è ancora attivo.
- Spostare fuori dal token il descrittore originale non chiude la registrazione libseat.
- Il numero grezzo del file descriptor non è mai una chiave stabile di registrazione: i numeri possono essere riutilizzati.
- SessionDeviceId è soltanto un'identità locale di registrazione, non un'identità fisica o un endpoint di dominio.
- Un duplicato consegnato a un consumatore deve essere tracciato fino al completamento del percorso di chiusura.
- Callback di chiusura sconosciute o duplicate sono incoerenze di proprietà da segnalare, non successi da ignorare.

L'attuale adapter Input usa il numero grezzo del descrittore restituito a libinput come chiave della propria mappa di registrazioni. Il ciclo di vita deve garantire che il descrittore sia stato rilasciato e che la chiusura della registrazione sia terminata prima di dimenticare tale associazione. L'attuale percorso di borrow fallito non fornisce questa conferma.

### Rischio di proprietà dell'API pubblica `into_fd()`

L'attuale `SessionDevice::into_fd(self)` consuma il token e restituisce soltanto il suo `OwnedFd`. Di conseguenza il chiamante perde `SessionDeviceId`, necessario a `AureaSession::close_device()`. Nel repository non risultano chiamate al metodo: è presente soltanto la sua definizione.

Fino alla revisione dell'API, i consumatori non devono usare questo metodo per dispositivi gestiti dalla sessione. Qualsiasi sostituzione futura dovrà preservare il percorso di restituzione dell'identità della registrazione e rendere esplicita la proprietà del descrittore. È un punto da revisionare nell'API, non un'autorizzazione ad aggiungere ora wrapper o nuovi tipi di token.

### Rischio di associazione del token alla sessione

L'attuale `SessionDeviceId` contiene soltanto un ID numerico allocato localmente da ogni `AureaSession`; ogni nuova sessione inizializza il contatore allo stesso valore. `SessionDevice` non porta un'identità dell'istanza di sessione che lo ha creato. `AureaSession::close_device()` accetta il token, lo rilascia e rimuove dalla propria mappa la registrazione con lo stesso ID numerico.

Di conseguenza, passare un token della sessione A alla sessione B può rilasciare il descrittore del consumatore di A e, se B possiede una registrazione con lo stesso ID numerico, chiudere la registrazione libseat non correlata di B. La registrazione originale di A resta aperta. È un rischio di proprietà tra sessioni confermato dal sorgente, anche se la composizione prevista utilizza una sola sessione autorevole.

Una futura revisione API deve rendere verificabile l'appartenenza del token alla sessione che lo ha creato prima di consentirne la restituzione per la chiusura. Questo contratto non sceglie nonce di sessione, ID generazionali, wrapper o altre rappresentazioni concrete. La regola di composizione a sessione unica non sostituisce la verifica della provenienza del token al confine di proprietà.

## 8. Callback di chiusura Input e reentrancy

La callback di chiusura libinput di Input richiede attualmente un borrow mutabile della stessa AureaSession usata dal coordinatore. Un borrow fallito produce un log e lascia la registrazione per la successiva pulizia della sessione.

L'architettura target deve garantire che il teardown normale di libinput avvenga:
- sul thread proprietario corretto;
- fuori da ogni borrow mutabile attivo usato per il dispatch libseat;
- mentre AureaSession è ancora viva;
- prima che il coordinatore rimuova il tracciamento del partecipante/risorsa corrispondente.

Se una callback di chiusura non può completare la chiusura della registrazione, deve restituire o registrare un errore strutturato al proprio percorso di teardown. Non deve cancellare l'unica associazione locale e fingere successo.

Non risolvere il problema creando un secondo Seat, un lock globale attorno a libseat, forzando Seat a Send/Sync o invocando il teardown del consumatore dall'interno della callback libseat.

## 9. Disable e revoca forzata

Il percorso Disable regolare resta definito dai documenti 18, 20 e 25:

1. Impostare PausePending e rifiutare nuove aperture sessione.
2. Uscire dal dispatch libseat e rilasciare il borrow della sessione.
3. Mettere in quiescenza ogni partecipante sessione attivo.
4. Ogni partecipante ferma l'I/O, rilascia i duplicati e chiude le proprie registrazioni.
5. Raccogliere gli esiti espliciti dei partecipanti.
6. Confermare Disable soltanto dopo le condizioni regolari richieste, entro il contratto libseat verificato di deadline/fail-safe.

Se un partecipante non può dimostrare la quiescenza prima della deadline libseat, l'architettura deve distinguere la conferma regolare dalla revoca forzata del backend.

La revoca forzata è una perdita d'accesso d'emergenza, non una pulizia riuscita del consumatore. Il coordinatore deve:
- marcare la sessione e le risorse interessate come indisponibili/Failed;
- impedire nuove aperture e il riuso di descrittori obsoleti;
- conservare quali partecipanti e registrazioni hanno una pulizia incerta;
- notificare a ogni dominio di invalidare lo stato dipendente dall'accesso;
- richiedere teardown/ricostruzione controllati prima del recupero;
- non convertire mai una revoca forzata in un risultato Quiesced.

Il comportamento libseat esatto e la deadline devono essere verificati sulla versione/backend selezionati prima dell'implementazione. Questo documento non inventa una deadline numerica e non presume che una revoca forzata chiuda tutti i duplicati userspace.

## 10. Hot-unplug e scomparsa del dispositivo

La rimozione fisica e la revoca della sessione sono eventi differenti.

Durante hot-unplug:
- il dominio proprietario blocca nuove operazioni sul dispositivo interessato;
- invalida identità/generazione e cancella o risolve il lavoro in corso secondo il contratto del provider;
- il consumatore rilascia il descrittore e restituisce la registrazione sessione;
- il proprietario sessione registra l'esito della chiusura;
- il dominio pubblica la rimozione soltanto dopo che la propria transizione di stato è autorevole.

Un percorso rimosso non deve essere riaperto come se fosse lo stesso dispositivo. Una ricomparsa è una nuova osservazione di dominio e deve essere verificata nuovamente.

Se hot-unplug coincide con Disable o arresto, il coordinatore deve serializzare le transizioni sul thread proprietario ed evitare doppie chiusure o perdita dell'associazione con la registrazione. L'ordine specifico degli eventi resta da definire nell'integrazione del provider concreto.

## 11. Arresto normale e Drop finale

L'arresto normale è un'operazione esplicita, non una dipendenza da Drop:

1. Bloccare nuove richieste.
2. Fermare presentazione e consumatori dipendenti secondo il grafo di composizione.
3. Mettere in quiescenza ogni partecipante sessione.
4. Rilasciare descrittori dei consumatori e chiudere ogni registrazione, registrando tutti gli esiti.
5. Risolvere o mantenere esplicitamente lo stato di pulizia irrisolto secondo la politica approvata.
6. Rimuovere la event source libseat.
7. Distruggere AureaSession sul thread proprietario soltanto quando nessun consumatore attivo può usarla.
8. Unire i worker prima di distruggere le risorse che potrebbero utilizzare.

Drop resta una salvaguardia best-effort finale. Non sostituisce l'arresto esplicito, non può restituire un successo aggregato strutturato e non deve essere usato per dichiarare che tutti i descrittori o le registrazioni sono stati rilasciati correttamente.

Se il processo deve terminare mentre lo stato backend resta incerto, la diagnostica deve dirlo. Non dichiarare un arresto pulito.

## 12. Confini di proprietà e dipendenza

- I consumatori di dominio possiedono provider/contesto e descrittori duplicati.
- Aurea Session possiede Seat e handle delle registrazioni libseat.
- Il coordinatore possiede sequenziamento delle transizioni e tracciamento degli esiti aggregati.
- AURORA Runtime possiede start/rollback/stop generici, non la politica di chiusura dei dispositivi sessione.
- Shell possiede la presentazione e non riceve descrittori grezzi.
- Nessun dominio chiude la registrazione di un altro dominio.
- Non sono implicati gestori hardware generici, registri globali o condivisione di descrittori tra domini.

## 13. Decisioni lasciate aperte

Questo contratto non seleziona:
- tipi risultato o enum Rust definitivi;
- se una versione/backend libseat futura offra errori di chiusura ripetibili in sicurezza;
- la strategia concreta per conservare i record quando l'handle viene consumato in caso di errore;
- la struttura finale per aggregare/segnalare la pulizia di più dispositivi;
- deadline numerica Disable o meccanica della revoca forzata;
- ordine degli eventi per un provider hotplug concreto.

Ogni punto deve essere risolto sulla versione/backend libseat selezionati e sul grafo reale delle risorse dei consumatori prima dell'implementazione. Non sono autorizzate API speculative di retry o framework generici di cleanup.

## 14. Contratti correlati

- [Sessione Disable — Quiescenza e conferma](18-SESSION-DISABLE-QUIESCENCE-ACKNOWLEDGEMENT.md)
- [Coordinatore sessione — Dispatch e politica degli errori](20-SESSION-COORDINATOR-DISPATCH-AND-FAILURE-POLICY.md)
- [Composizione desktop — Rollback avvio](23-DESKTOP-COMPOSITION-STARTUP-ROLLBACK.md)
- [Composizione desktop — Arresto normale](24-DESKTOP-COMPOSITION-NORMAL-SHUTDOWN.md)
- [Coordinatore sessione — Integrazione desktop](25-SESSION-COORDINATOR-DESKTOP-INTEGRATION.md)
- [Aurea Session — Proprietà e accesso ai dispositivi dei domini](26-SESSION-DOMAIN-DEVICE-ACCESS-OWNERSHIP.md)

Questo documento non autorizza modifiche a codice o API, test, build, CI, ISO o verifiche hardware.
