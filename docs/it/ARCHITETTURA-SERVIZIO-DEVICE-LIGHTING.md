<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# Servizio AureaOS Device Lighting

## Stato

**Stato:** contratto Rust pubblico e indipendente dall'hardware creato. Questa
modifica non implementa provider Linux, rilevamento dei dispositivi,
registrazione nel runtime, impostazioni grafiche, OSD o supporto hardware.
Non sono state eseguite build o prove.

## Proprietà

Device Lighting è l'unica autorità AureaOS per l'illuminazione delle
periferiche: retroilluminazione delle tastiere, RGB per singolo tasto o zona,
mouse, cuffie, controller, mousepad e strisce LED compatibili.

Input rimane responsabile dell'identità della tastiera, degli eventi, dei
layout e delle politiche di input. Può comunicare metadati verificati, ma non
invia comandi di illuminazione. Compositor, Shell e Impostazioni sono
consumatori: non possiedono lo stato dell'illuminazione e non comunicano
direttamente con i protocolli delle periferiche.

Il crate Rust senza dipendenze aurea-device-lighting definisce:
- identità opaca dell'endpoint e categoria generale del dispositivo;
- capacità rilevate positivamente e zone logiche;
- comandi tipizzati per attivazione, luminosità, colore, effetti e ripristino;
- snapshot dello stato ed errori indipendenti dal provider;
- confine per i provider di piattaforma.

## Regole per i provider

1. Dichiarare solo capacità confermate da descrittori o interrogazioni
   riuscite dell'interfaccia del dispositivo.
2. ID vendor/product e nomi commerciali possono aiutare l'identificazione,
   ma non autorizzano capacità o comandi.
3. Preferire interfacce standard quando espongono davvero i controlli
   necessari. I protocolli proprietari restano in provider isolati, con
   identificazione esplicita e controlli dei permessi.
4. I controlli sconosciuti restano indisponibili: mai inviare comandi
   proprietari indovinati.
5. Il provider valida ogni comando rispetto al profilo e allo stato correnti.
   La rimozione del dispositivo invalida l'endpoint e le operazioni pendenti.
6. Non presentare uno stato software simulato come stato hardware reale.
7. Il servizio non dipende da Input, Shell, compositor o da una specifica
   libreria Linux per dispositivi.

## Obiettivi di compatibilità

- Retroilluminazione delle tastiere integrate nei notebook, anche quando
  controllata da firmware o interfacce della piattaforma.
- Tastiere USB e Bluetooth quando espongono un'interfaccia controllabile.
- Ricevitori wireless solo per le funzionalità realmente osservabili.
- Tastiere gaming con RGB globale, a zone o per singolo tasto quando il
  provider può indirizzare quei controlli.
- Altre periferiche compatibili tramite lo stesso contratto.

Una tastiera può inviare eventi di input senza esporre alcun controllo per
l'illuminazione: è una condizione normale e non un errore del servizio Input.

## Dispositivi della famiglia Logitech MX Keys

Il nome del modello non garantisce la presenza di un'interfaccia controllabile.
Luminosità, sensori di prossimità/luce ambientale, batteria e cambio host
saranno esposti soltanto se il dispositivo collegato e il provider possono
verificarli e gestirli. Questa API non dichiara il supporto di protocolli
proprietari Logitech.

## Integrazione futura

1. Inventariare le interfacce Linux e i confini esistenti di device e sessione.
2. Implementare provider circoscritti per interfacce standard o di piattaforma
   verificate; mantenere isolati i protocolli proprietari.
3. Registrare provider e ciclo di vita degli endpoint nel runtime AURORA.
4. Aggiungere i controlli in Impostazioni e l'OSD Shell come client dell'API.
5. Gestire rimozione, permessi, capacità ed errori.
6. Solo dopo la ricostruzione architetturale, autorizzare verifiche e prove
   hardware.

Questo documento non autorizza build, test, CI, ISO o campagne hardware.


## Confine del provider Linux

Il contratto pubblico `aurea-device-lighting` resta indipendente da Linux e
senza dipendenze hardware. Rilevamento, accesso ai dispositivi e traduzione
dei protocolli appartengono a un adapter Linux separato.

Device Lighting non dipende da Input e non usa il suo registro dei dispositivi.
I due servizi possono osservare la stessa periferica, ma mantengono identità
runtime, capacità, stato e ciclo di vita indipendenti. La rimozione della
periferica deve essere gestita da ciascun servizio attraverso il proprio
percorso.

### Confini delle interfacce

- **LED Class (`/sys/class/leds`):** può esporre luminosità, accensione e
  trigger per singoli LED. Non garantisce RGB, illuminazione per tasto o zone.
- **Backlight Class (`/sys/class/backlight`):** riguarda la luminosità del
  display. Rimane di competenza Display e non costituisce un'API universale
  per la retroilluminazione delle tastiere.
- **HIDRAW (`/dev/hidraw*`):** fornisce report HID grezzi, non un protocollo
  universale RGB. Ogni provider deve conoscere e verificare il protocollo
  esatto, i modelli/revisioni supportati e i limiti dei report.
- **udev/sysfs:** consentono rilevamento e osservazione del ciclo di vita;
  non sono protocolli di comando per l'illuminazione.

Gli ID vendor/product possono selezionare un'implementazione di protocollo
già documentata, ma non dimostrano da soli che una funzione sia disponibile.

### Permessi e sessione

Aurea Session gestisce l'accesso ai nodi dispositivo attraverso libseat.
Questo percorso può essere utilizzato per HIDRAW quando il nodo è soggetto
alla politica della sessione.

Gli attributi sysfs non sono nodi dispositivo a caratteri: non devono essere
aperti tramite `AureaSession::open_device`. La loro autorizzazione richiede
un meccanismo distinto, esplicito e circoscritto. Non sono ammessi processi
desktop eseguiti come root, permessi di scrittura generalizzati su `/sys` o
accessi indiscriminati a `/dev/hidraw*`.

### Decisione architetturale

La direzione dipendenze è:

```text
Settings / Shell
       |
       v
Contratto pubblico Device Lighting
       |
       v
Servizio Device Lighting
       |
       v
Interfaccia provider circoscritta
       |
       v
Adapter Linux
       +-- provider LED Class
       +-- provider backlight di piattaforma verificato
       +-- provider HID specifici e isolati

Input e relativo adapter Linux: dominio indipendente
```

Non creare ora crate vuoti per provider ipotetici, un registro hardware
universale o dipendenze Linux nel contratto pubblico. Prima vanno definiti
generazioni degli endpoint, hotplug, riconciliazione degli snapshot,
sospensione/ripresa della sessione e comportamento dei comandi in caso di
rimozione della periferica.

La specifica completa del confine Linux è in
[ AURORA Device Lighting — Linux Provider Boundary
](../architecture/AURORA/13-DEVICE-LIGHTING-LINUX-PROVIDER-BOUNDARY.md).

Questa fase è architetturale: non autorizza build, test, CI, ISO o prove
hardware.


## Identità degli endpoint e ciclo di vita

Device Lighting è l'unico proprietario del ciclo di vita e dello stato degli
endpoint di illuminazione. Il provider Linux comunica osservazioni ed esegue
operazioni hardware verificate, ma non possiede il registro pubblico degli
endpoint. Il runtime AURORA coordina avvio, registrazione dei provider e
arresto, senza duplicare lo stato del servizio.

### Identità distinte

Occorre distinguere:

1. **Osservazione fisica:** riferimento temporaneo e privato del provider al
   dispositivo o all'interfaccia del kernel.
2. **Istanza del servizio:** una specifica esecuzione di Device Lighting.
3. **Identità endpoint:** un endpoint di illuminazione pubblicato dal servizio.
4. **Generazione endpoint:** l'incarnazione valida delle capacità e
   dell'accesso a quell'endpoint.
5. **Identità persistente delle preferenze:** eventuale identificatore
   separato, con una politica esplicita di stabilità e privacy.

L'attuale `DeviceLightingId(u64)` non è un'identità hardware né una chiave
persistente. Gli ID sono assegnati dal servizio, non vengono riutilizzati
durante la stessa istanza e non devono essere salvati. Il riavvio del servizio
invalida tutti i riferimenti precedenti. Ogni comando e interrogazione deve
presentare un riferimento valido per istanza e generazione correnti.

La rimozione e il successivo ricollegamento creano una nuova identità
endpoint. La ripresa dopo una pausa della sessione richiede nuova
autorizzazione, nuova verifica e una nuova generazione. Non si presume che un
dispositivo ricomparso sia fisicamente lo stesso senza una politica separata
e approvata.

Prima di implementare il gestore, l'API deve scegliere una sola forma
canonica: riferimento opaco che contiene istanza, endpoint e generazione,
oppure identità opaca accompagnata da un token di generazione obbligatorio.
Non vanno introdotte entrambe le rappresentazioni.

### Stati e transizioni

| Stato | Significato | Comandi |
|---|---|---|
| Rilevato | Osservazione iniziale non ancora verificata | Non esposti |
| Disponibile | Interfaccia, capacità e accesso verificati | Consentiti nei limiti dichiarati |
| Non disponibile | Accesso o stato temporaneamente non verificabile | Rifiutati |
| Rimosso | Ciclo di vita terminato | Rifiutati definitivamente |

Un candidato non diventa un endpoint disponibile soltanto perché udev lo
rileva o perché esiste un nodo di input. Il provider deve verificare
l'interfaccia reale, le capacità e i permessi.

Transizioni ammesse:

- Rilevato → Disponibile dopo verifica e autorizzazione.
- Rilevato → scartato se non esiste un'interfaccia supportata.
- Disponibile → Non disponibile per pausa, perdita dei permessi o errore che
  rende incerto lo stato.
- Non disponibile → Disponibile solo dopo nuova verifica e nuova generazione.
- Disponibile/Non disponibile → Rimosso dopo conferma della rimozione.
- Rimosso è terminale: una ricomparsa crea un nuovo endpoint.

Una modifica del profilo viene pubblicata come modifica verificata. Se rende
non validi i riferimenti precedenti, deve cambiare la generazione.

### Rilevamento e pubblicazione

Il percorso è diviso in due fasi:

1. **Osservazione:** l'adapter Linux riceve un evento di aggiunta, modifica o
   rimozione e conserva il riferimento privato del provider.
2. **Verifica:** il provider controlla descrittori, attributi, report,
   capacità e permessi effettivi.

Solo dopo la verifica Device Lighting assegna l'identità pubblica e rende
disponibile l'endpoint. Una periferica fisica può esporre più interfacce e
un'interfaccia più zone: non bisogna accorparle arbitrariamente.

Gli eventi hotplug sono notifiche di cambiamento, non l'unica fonte di verità.
Uno snapshot completo deve consentire la riconciliazione dopo riavvii,
perdita di eventi o recupero del provider.

### Comandi e concorrenza

Prima di inviare un comando il servizio verifica:

1. endpoint esistente e disponibile;
2. istanza e generazione correnti;
3. validità del comando;
4. capacità e zona presenti nel profilo;
5. autorizzazione ancora valida;
6. handle e interfaccia del provider ancora validi.

I comandi sullo stesso endpoint sono serializzati; endpoint indipendenti
possono procedere separatamente. Se rimozione o invalidazione avvengono
durante un'operazione, nessun comando successivo può usare il vecchio
riferimento.

Se una scrittura viene interrotta dopo che il dispositivo potrebbe averla
applicata, il risultato è indeterminato: non si dichiara falsamente che lo
stato hardware sia rimasto invariato. L'endpoint torna Non disponibile e
richiede riconciliazione e nuovo snapshot.

Una scrittura riuscita non equivale automaticamente a una lettura di ritorno
verificata. Il servizio comunica soltanto lo stato effettivamente confermato.

Il contratto provider attuale è sincrono: non si introducono ora code
asincrone, bus universali o meccanismi generici di retry. L'I/O bloccante
dovrà comunque avere limiti e non fermare il ciclo eventi del desktop.

### Eventi e snapshot

Device Lighting è l'unico produttore degli eventi pubblici:

- EndpointAvailable;
- EndpointProfileChanged;
- EndpointUnavailable;
- EndpointRemoved;
- EndpointRevalidated.

Sono nomi semantici, non un obbligo di creare un file o un trasporto per
ciascuno. Ogni evento deve avere istanza, generazione e sequenza ordinata.
L'evento di rimozione identifica la generazione ritirata e non autorizza
comandi successivi.

Il servizio deve offrire uno snapshot completo. I client lo richiedono
all'avvio, dopo riconnessione o riavvio, dopo overflow o perdita di sequenza,
dopo un risultato indeterminato e dopo il recupero del provider.

Le notifiche devono avere limiti. Se la coda trabocca, il client deve sapere
che serve una riconciliazione: non è ammesso perdere silenziosamente una
rimozione e conservare uno stato obsoleto.

### Pausa, ripresa e arresto

**Pausa della sessione**

1. Bloccare nuovi comandi che richiedono accesso alla sessione.
2. Invalidare subito le generazioni dipendenti dall'accesso.
3. Marcare gli endpoint interessati come Non disponibili.
4. Interrompere o drenare le operazioni pendenti secondo i limiti I/O.
5. Rilasciare descrittori, watch e registrazioni nell'ordine corretto.
6. Pubblicare lo stato risultante.

**Ripresa**

1. Riottenere l'accesso tramite l'autorità corretta.
2. Eseguire un nuovo rilevamento e una riconciliazione.
3. Rileggere capacità, zone e stato hardware.
4. Assegnare nuovi riferimenti/generazioni.
5. Pubblicare soltanto endpoint verificati.

I comandi precedenti alla pausa non vengono riprodotti automaticamente:
l'intenzione dell'utente deve essere inviata nuovamente sul riferimento nuovo.

**Arresto**

Il servizio smette di accettare comandi, invalida gli endpoint, arresta i
watch, drena le operazioni limitate, rilascia le risorse e si deregistra dal
runtime. L'arresto termina solo dopo il rilascio delle risorse possedute.

### Lacune del contratto corrente

Il tipo `DeviceLightingId(u64)` e `LightingError` non distinguono ancora
istanza, generazione obsoleta, indisponibilità temporanea, rimozione e
risultato indeterminato. Queste lacune devono essere risolte nella revisione
dell'API prima dell'implementazione.

Il prossimo passaggio architetturale è scegliere la rappresentazione
canonica del riferimento endpoint, la tassonomia degli errori, il confine
degli eventi del provider e il punto di composizione nel runtime AURORA.
Solo dopo si potrà modificare il contratto Rust e implementare un blocco
alla volta.

Questa specifica non autorizza build, test, CI, ISO o prove hardware.


## Confine di composizione con AURORA Runtime

La revisione del codice attuale di `aurea-runtime` conferma che il runtime è
una base tecnologicamente neutrale per composizione e ciclo di vita dei
servizi. Offre registrazione preventiva, dipendenze obbligatorie/facoltative,
ordine deterministico di avvio, rollback e arresto inverso.

Il contratto `ServiceLifecycle` espone soltanto `start()` e `stop()`.
Il runtime non gestisce registrazioni dinamiche, riavvio, hotplug dei provider,
pause/resume dei servizi, distribuzione degli eventi di sessione o un event
bus globale. Dopo un avvio fallito o un arresto completato, l'istanza runtime
viene sigillata.

### Decisione

Device Lighting deve essere registrato come un unico servizio AURORA. I
provider LED, backlight e HID sono componenti interni del servizio, non
servizi AURORA indipendenti.

Il proprietario della composizione costruisce il servizio e i provider prima
dell'avvio del runtime. Il runtime avvia e arresta il servizio secondo le
dipendenze dichiarate.

Device Lighting possiede registro dei provider, endpoint, identità,
generazioni, rilevamento, riconciliazione, validazione dei comandi e rilascio
delle risorse. AURORA Runtime possiede soltanto il ciclo di vita esterno.

### Dipendenze

- Nessuna dipendenza da Input o dal suo adapter Linux.
- Nessuna dipendenza da compositor, Shell, Impostazioni o interfaccia Display.
- Aurea Session è una dipendenza soltanto per provider che richiedono nodi
  dispositivo gestiti dalla sessione e solo se Session è effettivamente
  registrato nel runtime.
- Un provider che utilizza esclusivamente sysfs non dipende automaticamente
  da Aurea Session.
- L'assenza di periferiche supportate non impedisce al servizio di essere
  pronto.
- Il fallimento di un provider va classificato in base alla configurazione
  richiesta; non deve essere mascherato come supporto hardware.

Il repository non dimostra ancora una composizione di produzione che registri
insieme Aurea Session e Device Lighting. La lista esatta delle dipendenze
runtime resta quindi da approvare.

### Pausa e ripresa della sessione: punto ancora da definire

Aurea Session possiede l'attivazione del seat e le registrazioni dei
dispositivi. La sua API consegna gli eventi di sessione al componente che
esegue il dispatch, ma AURORA Runtime non li distribuisce.

Prima di implementare Device Lighting occorre identificare:

1. Chi possiede l'istanza autorevole di Aurea Session e ne esegue il dispatch.
2. Come le transizioni vengono consegnate ai servizi che dipendono davvero
   dalla sessione.
3. Come vengono ordinate rispetto all'I/O dei provider e alla chiusura dei
   descrittori.
4. Come i servizi confermano la fine della pausa prima della revoca
   dell'accesso.
5. Come viene ordinata la riattivazione dopo il ripristino dell'accesso.
6. Come evitare dipendenze inutili nei servizi senza provider legati alla
   sessione.

Il contratto generico `ServiceLifecycle` non rappresenta queste transizioni.
Non aggiungere `pause()` e `resume()` al runtime finché non esiste una
necessità condivisa e documentata da più servizi. Preferire un coordinamento
esplicito e circoscritto al confine di composizione; nessun event bus globale.

### Avvio e arresto

All'avvio il proprietario della composizione costruisce il servizio e i suoi
provider. AURORA Runtime ne invoca `start()`; Device Lighting inizializza le
risorse necessarie, avvia l'osservazione e verifica i candidati. Zero
periferiche compatibili è uno stato valido di servizio pronto.

All'arresto il runtime invoca `stop()`. Device Lighting rifiuta nuovi
comandi, invalida i riferimenti, arresta il rilevamento, drena o interrompe
l'I/O limitato e rilascia tutte le risorse prima di dichiarare concluso
l'arresto.

Il runtime attuale non riavvia automaticamente i servizi. Un provider può
recuperare una propria indisponibilità soltanto entro il ciclo di vita del
servizio e con proprietà delle risorse ben definita. Il recupero di un
servizio fallito richiede una decisione architetturale separata.

### Prossime decisioni

Prima di scrivere il costruttore o l'implementazione `ServiceLifecycle` di
Device Lighting dobbiamo:

1. Tracciare il punto di composizione effettivo del desktop.
2. Identificare il proprietario reale di `AuroraRuntime` e `AureaSession`.
3. Stabilire se Aurea Session è registrato nel runtime o resta una risorsa
   posseduta dal compositore della sessione.
4. Definire consegna ordinata e conferma delle transizioni pausa/ripresa.
5. Confermare le dipendenze obbligatorie e facoltative di Device Lighting.

Non modificare il contratto generico del runtime soltanto per questo servizio,
non introdurre un registro provider in `aurea-runtime` e non creare un event
bus o un supervisore di riavvio prematuro.

La specifica completa è in
[ AURORA Device Lighting — Runtime Composition Boundary
](../architecture/AURORA/15-DEVICE-LIGHTING-RUNTIME-COMPOSITION.md).

Questa fase non autorizza build, test, CI, ISO o prove hardware.


## Blocco di integrazione: composizione del desktop AURORA

L'analisi dei sorgenti di `main` ha individuato un impedimento concreto:
il desktop di produzione non compone ancora i servizi attraverso
`AuroraRuntime` e non stabilisce un proprietario autorevole dell'istanza
`AureaSession`.

### Composizione desktop attuale

`components/aurea-desktop/src/main.rs` carica configurazioni e preferenze,
crea il servizio di layout tastiera tramite `aurea-input-linux`, costruisce
`DesktopCompositorFactory` e avvia
`aurea_shell::app::run_with_keyboard_layout_manager`.

La Shell costruisce il proprio `ShellRuntime`, controller, canali e servizi
di piattaforma, avvia il worker del compositor e coordina il proprio arresto.
Questo è il percorso di composizione attuale, non ancora la composizione
servizi AURORA.

### Lacune verificate

- Il manifest di `aurea-desktop` non dipende da `aurea-runtime`.
- Il manifest di `aurea-shell` non dipende da `aurea-runtime`.
- La ricerca dei sorgenti non individua un uso di produzione di
  `AuroraRuntime` o `ServiceRegistration`.
- `aurea-session` è usato da `aurea-input-linux` per adattare un'istanza
  di sessione già creata, ma il desktop esaminato non crea tale istanza.
- Non è stata individuata una chiamata di produzione a
  `AureaSession::open()`.
- L'EventBus della Shell è un meccanismo locale e non deve diventare un bus
  globale per gli eventi hardware o di sessione.

Quindi i fondamenti di AURORA Runtime e Aurea Session esistono, ma la loro
composizione effettiva nel desktop non è ancora stabilita.

### Conseguenza

Non possiamo integrare in sicurezza Device Lighting nel desktop di
produzione. Prima dobbiamo sapere chi possiede:

- l'unica istanza autorevole di Aurea Session;
- il dispatch degli eventi di sessione e l'ordine pausa/ripresa;
- la chiusura e la riacquisizione delle risorse dei provider;
- la costruzione e registrazione dei servizi AURORA;
- la prontezza dei servizi e l'arresto in ordine inverso.

Creare ora una seconda sessione, un callback privato o un percorso parallelo
alla composizione AURORA produrrebbe debito architetturale.

### Decisione

Il prossimo blocco è la definizione del confine di composizione desktop
AURORA. Occorre individuare un unico proprietario della creazione e del
dispatch della sessione, della registrazione dei servizi, dell'iniezione
delle dipendenze e dell'arresto.

Non aggiungere dipendenze `aurea-runtime` o `aurea-session` al contratto
pubblico Device Lighting. Non creare una seconda `AureaSession` nel
servizio. Non aggiungere un event bus globale o API generiche di pausa/ripresa
per aggirare il problema.

### Sequenza obbligatoria

1. Mappare il ciclo di vita della Shell, del worker compositor e del relativo
   arresto.
2. Definire il proprietario della composizione AURORA senza trasformare la
   Shell nel proprietario dei domini.
3. Decidere se Aurea Session è un servizio registrato nel runtime o una
   risorsa posseduta dalla composizione, mantenendo una sola istanza.
4. Definire la consegna ordinata delle transizioni di sessione e la conferma
   della pausa, senza bus globale.
5. Definire costruzione e registrazione dei servizi in `AuroraRuntime`.
6. Definire avvio, rollback e arresto dei servizi desktop effettivi.
7. Tornare a Device Lighting solo dopo l'approvazione di queste fondamenta.

Non riconnettere tutti i servizi in un'unica modifica: completare prima il
contratto di composizione, poi migrare un servizio alla volta.

La revisione tecnica completa è in
[ AURORA Desktop Composition — Device Lighting Integration Blocker
](../architecture/AURORA/16-DESKTOP-COMPOSITION-DEVICE-LIGHTING-BLOCKER.md).

Nessuna build, test, CI, ISO o prova hardware è stata eseguita o autorizzata.


## Decisione: composizione desktop e proprietà della sessione

L'analisi dei sorgenti attuali ha chiarito un punto ulteriore: il vecchio
compositor è stato rimosso. `aurea-compositor` contiene soltanto il confine
di ricostruzione; il punto d'ingresso desktop conserva ancora riferimenti
all'API precedente. Non è quindi una composizione desktop funzionante da
estendere.

La Shell possiede un proprio `ShellRuntime` e una `DesktopSession`, ma
questi rappresentano il ciclo di vita dell'interfaccia. Non sono il
proprietario del seat Linux e non devono sostituire `AureaSession`.

### Proprietà approvata

Il desktop ricostruito deve avere un unico proprietario della composizione,
responsabile di costruire le risorse di piattaforma, una sola istanza
`AureaSession`, i servizi, le dipendenze e il ciclo dell'event loop.

- Aurea Session possiede il seat e le registrazioni dei dispositivi.
- AURORA Runtime possiede registrazione, dipendenze, avvio, rollback e
  arresto dei servizi di dominio.
- Il proprietario della composizione coordina la sessione e il runtime.
- Ogni servizio possiede la propria politica e le proprie risorse.
- Shell possiede presentazione e interazioni, non la gestione delle periferiche.

### Vincolo di thread

Il tipo Rust `libseat::Seat` non implementa `Send` né `Sync`. Anche
l'adapter Input usa intenzionalmente `Rc<RefCell<AureaSession>>` sul thread
dell'event loop. Non dobbiamo spostare la sessione in un `Arc<Mutex<_>>`
per adattarla artificialmente al contratto generico
`ServiceLifecycle: Send + Sync`.

La sessione e il suo event source sono risorse di piattaforma possedute dal
contesto che esegue il dispatch. AURORA Runtime non deve possedere
direttamente il tipo libseat.

### Disattivazione: problema concreto

La callback libseat Disable deve essere riconosciuta rapidamente, ma soltanto
dopo che il client ha smesso di utilizzare i dispositivi della sessione.

Nel codice attuale `AureaSession::open()` chiama immediatamente
`seat.disable()` nella callback e soltanto dopo invia
`SessionEvent::Pause` sul canale. I consumatori ricevono quindi la notifica
dopo l'acknowledgement: non è dimostrato che DRM/KMS, Input o altri
consumatori abbiano già interrotto l'I/O.

La sequenza richiesta è:

1. libseat consegna Disable al proprietario della sessione.
2. Il coordinatore invoca sincronicamente i partecipanti che possiedono
   consumatori di dispositivi.
3. Ogni partecipante interrompe nuovi I/O, invalida i riferimenti e rilascia
   o mette in quiescenza i descrittori duplicati.
4. I partecipanti confermano il completamento entro un limite definito.
5. Solo allora viene chiamato `Seat::disable()`.
6. La sessione pubblica lo stato di pausa completata.

Il coordinamento deve essere limitato e non può attendere indefinitamente o
aspettare una callback che potrebbe essere eseguita soltanto dal thread
bloccato. Se un partecipante non riesce a sospendersi, serve una politica
fail-safe esplicita: non si dichiara completata una pausa non sicura.

La callback Enable richiede invece nuova acquisizione e verifica dei
dispositivi: non si riutilizzano automaticamente descrittori o stati
precedenti. Ogni servizio pubblica la propria disponibilità soltanto dopo
la verifica.

### Rapporto con AURORA Runtime

La sessione e il suo event source restano risorse di piattaforma possedute
dalla composizione. Il runtime generico mantiene il proprio contratto
`Send + Sync`, `start()` e `stop()`; non aggiungiamo dipendenze libseat,
metodi generici pause/resume o un bus globale.

Il proprietario della composizione avvia la sessione, registra e avvia i
servizi nel runtime, gestisce rollback e arresta i servizi in ordine inverso.
La sessione viene chiusa per ultima, dopo il rilascio delle risorse da parte
di tutti i consumatori.

### Prossimo blocco

Prima di collegare Device Lighting occorre definire il coordinatore della
sessione sul thread proprietario, la conferma limitata della pausa, il
dispatch del file descriptor libseat, la chiusura e il rapporto con
l'avvio/rollback/arresto di AURORA Runtime.

Non si crea una seconda sessione, non si sposta libseat nel runtime e non si
migra tutto il desktop in un'unica modifica.

La specifica completa è in
[ AURORA Desktop Composition — Session Ownership
](../architecture/AURORA/17-DESKTOP-COMPOSITION-SESSION-OWNERSHIP.md).

Nessuna build, test, CI, ISO o prova hardware è stata eseguita o autorizzata.


## Contratto di sospensione e conferma Disable di libseat

L'evento Disable richiede una conferma rapida, ma il client deve prima
smettere di utilizzare i dispositivi della sessione. Il codice attuale
chiama `seat.disable()` nella callback e solo successivamente pubblica
`SessionEvent::Pause`: l'ordine non dimostra che i consumatori abbiano già
interrotto l'I/O.

Esiste anche un problema di borrow: l'adapter Input usa
`Rc<RefCell<AureaSession>>`. Se il coordinatore distrugge libinput mentre
mantiene il borrow mutabile usato per il dispatch, la callback di chiusura
dei dispositivi tenta un secondo borrow mutabile e può fallire nel chiudere
la registrazione libseat.

### Sequenza richiesta

1. Il dispatch libseat riceve Disable e registra subito lo stato
   `PausePending`.
2. Nuove aperture di dispositivi vengono rifiutate.
3. Il dispatch termina e il borrow mutabile della sessione viene rilasciato.
4. Il coordinatore invoca i partecipanti che possiedono dispositivi legati
   al seat.
5. Ogni partecipante interrompe nuovi I/O, invalida i riferimenti, rilascia
   i descrittori duplicati e chiude le registrazioni della sessione.
6. I partecipanti confermano la quiescenza entro un limite definito.
7. Il proprietario della sessione riacquisisce il borrow e chiama
   `Seat::disable()`.
8. La sessione pubblica la disattivazione confermata.

La conferma deve avvenire rapidamente, senza attendere indefinitamente,
senza bloccare su un canale il cui destinatario dipende dallo stesso thread
e senza invocare la chiusura dei consumatori durante il borrow del dispatch.

### Stati

| Stato | Nuove aperture | Chiusura dispositivi |
|---|---|---|
| Inactive | Rifiutate | Consentita per pulizia |
| Active | Consentite | Consentita |
| PausePending | Rifiutate subito | Consentita |
| DisableAcknowledged | Rifiutate | Solo pulizia |
| Failed | Rifiutate | Pulizia best-effort |

La ripresa non riutilizza ciecamente i vecchi descrittori. Ogni partecipante
riacquisisce e verifica le proprie risorse; ogni servizio pubblica la
disponibilità solo dopo la verifica.

### Proprietà dei partecipanti

Il coordinatore della composizione/sessione possiede l'elenco dei
partecipanti. Non è un registro nel runtime e non è un event bus globale.
Partecipano soltanto i componenti che possiedono dispositivi aperti tramite
libseat, come il proprietario DRM/KMS e il contesto libinput. Un provider
lighting basato solo su sysfs non diventa automaticamente un partecipante
libseat.

I partecipanti non chiamano `Seat::disable()`: non possiedono il seat né
la conferma. Se un partecipante non riesce a sospendersi, serve una politica
fail-safe esplicita che consideri la revoca forzata da parte di libseat.
Non si dichiara completata una pausa non sicura.

### Rapporto con AURORA Runtime

AURORA Runtime mantiene il contratto generico `ServiceLifecycle: Send +
Sync`, con `start()` e `stop()`. Non possiede libseat e non riceve
metodi generici pause/resume.

La sessione resta una risorsa di piattaforma posseduta dal coordinatore
sul thread proprietario. Se un servizio lavora su un altro thread, riceve
soltanto una capacità ristretta che inoltra le richieste al proprietario:
mai `Seat`, `RefCell<AureaSession>` o descrittori grezzi. L'avvio deve
evitare richieste sincrone che aspettano un event loop non ancora avviato.

### Decisioni ancora necessarie

1. Elencare i partecipanti obbligatori nella prima ricostruzione di
   compositor, Input e Display.
2. Definire limiti temporali e politica fail-safe.
3. Definire dispatch e stato `PausePending`.
4. Definire il rilascio delle registrazioni dopo il dispatch.
5. Definire conferma Disable e gestione degli errori.
6. Definire la riacquisizione dopo Enable.
7. Verificare la concorrenza dei servizi rispetto al vincolo
   `Send + Sync` del runtime.

Non modificare ancora `aurea-session`, Input o AURORA Runtime: prima va
approvato un contratto coerente.

La specifica tecnica è in
[ AURORA Session Disable — Quiescence and Acknowledgement Contract
](../architecture/AURORA/18-SESSION-DISABLE-QUIESCENCE-ACKNOWLEDGEMENT.md).

Nessuna build, test, CI, ISO o prova hardware è stata eseguita o autorizzata.


## Inventario dei partecipanti alla sospensione della sessione

L'inventario dei sorgenti distingue i componenti presenti nel repository da
quelli effettivamente creati dal desktop. Il backend Input e il relativo
adapter Aurea Session esistono, ma il punto d'ingresso desktop esaminato non
crea ancora la sessione né il contesto libinput. Il crate compositor è un
confine di ricostruzione e non contiene un proprietario DRM/KMS attivo.

### Partecipanti previsti

- **Display / DRM-KMS:** partecipante obbligatorio quando il backend nativo
  sarà composto e possiederà un dispositivo DRM aperto tramite Aurea Session.
  Deve fermare l'I/O, invalidare lo stato dipendente dal dispositivo e
  rilasciare descrittori e registrazioni.
- **Input Linux:** partecipante obbligatorio quando
  `LinuxInputBackend` sarà composto tramite
  `AureaSessionInputAccess`. Deve fermare il dispatch, distruggere o
  sospendere il contesto libinput e confermare la chiusura delle registrazioni.
- **Device Lighting HID:** partecipante condizionale soltanto se un provider
  concreto apre un nodo dispositivo tramite Aurea Session.
- **Provider sysfs:** non è automaticamente un partecipante libseat.
  Richiede comunque una propria politica di permessi, pausa e ripresa.

La composizione registra solo partecipanti realmente creati e proprietari
di risorse session-managed. Non si registrano placeholder per servizi futuri.
Shell e AURORA Runtime non diventano proprietari del seat.

### Obblighi comuni

Ogni partecipante deve restituire un esito esplicito e limitato nel tempo:
quiescenza confermata oppure errore. La quiescenza richiede blocco di nuove
operazioni, gestione dell'I/O in corso e rilascio dei descrittori duplicati
e delle registrazioni della sessione.

Il coordinatore non deve invocare i partecipanti mentre mantiene il borrow
mutabile di `RefCell<AureaSession>` usato per il dispatch: le callback di
chiusura Input devono poter riacquisire quel borrow per chiudere le
registrazioni.

Se un partecipante non riesce a sospendersi, non si dichiara completata una
pausa sicura. La politica fail-safe e i limiti temporali restano decisioni
aperte da approvare prima dell'implementazione.

### Ordine della prima ricostruzione

1. Proprietario unico di Aurea Session e confine di dispatch sul thread owner.
2. Proprietario Display/DRM-KMS e percorso di rilascio.
3. Composizione Input sulla stessa sessione e percorso di distruzione/
   ricreazione libinput.
4. Registrazione dei soli partecipanti effettivamente attivi.
5. Partecipazione Device Lighting solo dopo la scelta di un provider
   session-managed concreto.

La specifica tecnica è in
[ AURORA Session Pause — Participant Inventory
](../architecture/AURORA/19-SESSION-PAUSE-PARTICIPANT-INVENTORY.md).

Questa è una ricognizione architetturale dei sorgenti: non sono state
modificate implementazioni e non sono state eseguite build, test, CI, ISO
o prove hardware.


## Coordinatore della sessione: dispatch e politica di errore

La composizione desktop possiede un unico coordinatore sul thread proprietario
di Aurea Session. Il coordinatore gestisce il dispatch libseat e l'elenco dei
partecipanti effettivamente attivi. AURORA Runtime non possiede il seat e non
gestisce la conferma Disable.

### Sequenza Disable

1. Il loop eventi rileva il descrittore libseat.
2. Il proprietario esegue il dispatch con un borrow mutabile breve.
3. La callback registra `PausePending`, rifiuta nuove aperture e non invoca
   codice dei partecipanti.
4. Il dispatch termina e il borrow viene rilasciato.
5. Il coordinatore invoca in modo sincrono i partecipanti registrati.
6. Ogni partecipante interrompe le nuove operazioni, arresta l'I/O,
   rilascia descrittori duplicati e chiude le registrazioni Aurea Session.
7. Solo se tutti confermano `Quiesced`, il coordinatore riacquisisce il
   borrow e chiama `Seat::disable()`.
8. La sessione pubblica la pausa confermata.

Le callback dei partecipanti non possono essere invocate durante il borrow
usato per il dispatch: le callback di chiusura libinput devono poter
riacquisire la sessione per chiudere le registrazioni.

### Limiti e fallimento

Ogni partecipante restituisce `Quiesced` oppure `Failed`. Un timeout è
sempre un fallimento, mai una conferma implicita. I limiti dei partecipanti
devono derivare da un'unica scadenza condivisa, lasciando margine per il
dispatch e la chiamata di conferma.

Non viene fissato un numero arbitrario di millisecondi: prima va verificata
la scadenza prevista dal contratto libseat e dal backend effettivamente
selezionato.

Se un partecipante fallisce o supera il proprio limite:

- la sessione resta in stato di errore/sospensione non confermata;
- nuove aperture e operazioni dipendenti dal seat restano bloccate;
- non si chiama `Seat::disable()` fingendo che la quiescenza sia riuscita;
- il desktop entra in recupero controllato o arresto;
- un'eventuale revoca forzata libseat viene trattata come emergenza, non come
  sospensione riuscita.

Se fallisce la stessa chiamata `Seat::disable()`, la sessione entra in
`Failed` e non riattiva automaticamente i partecipanti.

### Ripresa e arresto

Dopo Enable, ogni partecipante riacquisisce e verifica autonomamente le
risorse. Non riutilizza descrittori o generazioni precedenti e pubblica la
disponibilità soltanto dopo la verifica.

All'avvio il loop eventi deve essere operativo prima che un servizio possa
attendere sincronicamente una richiesta al thread proprietario. All'arresto
si fermano prima i consumatori, si chiudono le registrazioni e si rimuove
l'event source; Aurea Session viene chiusa per ultima.

La specifica completa è in
[ AURORA Session Coordinator — Owner-Thread Dispatch and Failure Policy
](../architecture/AURORA/20-SESSION-COORDINATOR-DISPATCH-AND-FAILURE-POLICY.md).

Questa decisione non introduce API Rust speculative, event bus globale o
metodi generici pause/resume nel runtime. Non sono state eseguite build,
test, CI, ISO o prove hardware.
