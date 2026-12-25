<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# Aurea Session — Accesso ai dispositivi e proprietà delle risorse

**Stato:** contratto architetturale per l'accesso mediato dalla sessione ai dispositivi dei domini AureaOS. Definisce proprietà delle risorse e semantica del ciclo di vita, non nuove API Rust né un'implementazione. Non sono state eseguite né autorizzate modifiche al codice, build, test, CI, ISO o verifiche hardware.

## 1. Decisione

Aurea Session è l'unica autorità per aprire e registrare i nodi dispositivo regolati dalla sessione libseat attiva. Non diventa un gestore generico dei dispositivi e non possiede il comportamento dei domini.

Ogni servizio di dominio possiede i propri consumatori dei dispositivi, lo stato dei provider, l'elaborazione degli eventi, le politiche e il teardown. Richiede l'accesso tramite l'unica autorità Aurea Session e mantiene la responsabilità di rilasciare ogni descrittore ricevuto.

La composition root fornisce la stessa autorità di sessione ai consumatori che ne hanno bisogno. Non distribuisce la proprietà del Seat grezzo, non crea istanze di sessione duplicate e non fonde i registri dei domini.

## 2. Evidenze del sorgente attuale

Il sorgente attuale di `aurea-session` fornisce:

- `AureaSession::open_device()`: apre un percorso tramite libseat soltanto quando la sessione è attiva.
- Una registrazione libseat `Device` conservata internamente da AureaSession.
- Un `SessionDevice` che contiene un descrittore posseduto e duplicato e un ID stabile della registrazione di sessione.
- `SessionDevice::try_clone_fd()`: consente a un consumatore, come libinput, di ricevere un proprio descrittore posseduto.
- `AureaSession::close_device()`: rilascia il SessionDevice ricevuto e chiude la registrazione libseat Device corrispondente.
- `AureaSession::close_all_devices()`: tenta di chiudere tutte le registrazioni, con la precondizione documentata che i consumatori fermino prima l'attività e rilascino i propri descrittori duplicati.
- Un ripiego best-effort in Drop per le registrazioni ancora trattenute dalla sessione.

L'attuale adapter Linux Input implementa `LinuxInputSession` e `AureaSessionInputAccess`. Apre tramite la stessa `Rc<RefCell<AureaSession>>`, duplica un descrittore per libinput, conserva la registrazione SessionDevice associata e la restituisce ad Aurea Session quando libinput chiude il descrittore.

L'attuale crate compositor non contiene un'implementazione DRM/KMS operativa né dipendenze per essa. L'entry point desktop esaminato non compone AureaSession o AURORA Runtime. Questi fatti non dimostrano un accesso ai dispositivi integrato e pronto per la produzione.

## 3. Modello di proprietà delle risorse

Un'apertura gestita dalla sessione produce due risorse correlate ma distinte:

1. **Registrazione libseat:** il `libseat::Device` originale, conservato da AureaSession. Rappresenta la responsabilità dell'autorità di sessione di chiudere il dispositivo.
2. **Descrittore del consumatore:** un descrittore posseduto e duplicato, consegnato al consumatore di dominio. Il consumatore usa e chiude questo descrittore secondo il proprio ciclo di vita.

Il `SessionDevice` è il token di consegna/restituzione che collega il ciclo di vita del descrittore del consumatore alla registrazione di sessione. Non è un'identità pubblica del dispositivo, un'identità hardware persistente né un'autorizzazione a condividere il descrittore con domini non correlati.

Regole obbligatorie:

- AureaSession possiede il Seat libseat e le registrazioni originali Device.
- Il consumatore di dominio possiede il descrittore duplicato ricevuto e lo stato del provider costruito attorno a esso.
- Il consumatore deve fermare l'I/O e rilasciare il descrittore duplicato prima di restituire la registrazione SessionDevice per la chiusura.
- AureaSession chiude la registrazione libseat originale soltanto dopo che il consumatore ha rinunciato al proprio duplicato.
- La composition root coordina l'ordine; non si appropria del descrittore del consumatore e non chiude silenziosamente registrazioni mentre un consumatore potrebbe ancora usarle.
- I descrittori grezzi, i percorsi dei dispositivi e i nomi dei nodi kernel restano dettagli privati della piattaforma. Non sono ID di dominio né chiavi di preferenze persistenti.

Non esporre un Seat grezzo o una mappa di sessione senza restrizioni a Shell o a servizi non correlati.

## 4. Confini dei domini

### 4.1 Input

Input possiede identità indipendenti dall'hardware, capacità, eventi normalizzati, politiche tastiera e ciclo di vita dei dispositivi di input. L'adapter Linux Input possiede libinput, l'interazione udev, la conversione degli eventi specifica di Linux e i descrittori dei dispositivi libinput che riceve.

L'attuale `AureaSessionInputAccess` è un confine concreto:
- libinput richiede l'apertura tramite `LinuxInputSession`;
- l'adapter apre tramite la AureaSession condivisa;
- conserva la registrazione SessionDevice mentre libinput possiede il duplicato;
- la chiusura libinput restituisce il descrittore all'adapter, che chiude la registrazione di sessione associata.

Input non deve creare un altro Seat né usare come propria registrazione un descrittore aperto da Display o Device Lighting. Se due domini richiedono accesso indipendente allo stesso hardware fisico, ciascun dominio deve disporre di un'interfaccia supportata esplicita e di un proprio ciclo di vita; condividere un descrittore grezzo non è una scorciatoia implicita.

L'adapter attuale presenta un percorso di chiusura sensibile agli errori: se non riesce a ottenere un borrow mutabile di AureaSession durante la chiusura libinput, registra un errore. La registrazione resta trattenuta da AureaSession fino a una successiva pulizia della sessione, senza dimostrare la chiusura immediata del singolo dispositivo. È un rischio del ciclo di vita da risolvere quando saranno implementati coordinatore e teardown; non va nascosto dichiarando riuscita la chiusura.

### 4.2 Display e DRM/KMS

Il futuro proprietario Display/DRM-KMS è responsabile delle risorse DRM, modesetting, gestione page-flip, stato di rendering/dispositivo e proprio teardown. Quando apre un nodo DRM gestito dalla sessione, deve farlo tramite la stessa autorità AureaSession.

Display possiede il descrittore DRM duplicato e tutte le risorse che ne dipendono. Durante pausa o arresto deve fermare gli invii e le operazioni dispositivo in corso, rilasciare le risorse dipendenti in ordine sicuro, rilasciare il proprio duplicato e restituire la registrazione SessionDevice prima che il coordinatore confermi la quiescenza.

L'attuale confine compositor non contiene un proprietario DRM/KMS attivo. Pertanto:
- attualmente non è registrato alcun partecipante DRM;
- qui non viene approvata alcuna API concreta di apertura/chiusura DRM o progettazione di condivisione descrittori;
- la futura implementazione deve definire il grafo reale delle risorse DRM prima di stabilire il teardown.

Display non deve dipendere da Input per ottenere accesso ai dispositivi e Input non possiede il ciclo di vita DRM.

### 4.3 Device Lighting

Device Lighting resta indipendente da Input. I suoi provider Linux possiedono handle specifici del protocollo, osservazioni dei dispositivi e teardown dei provider.

Usare AureaSession soltanto quando un provider concreto apre un nodo dispositivo regolato dalla sessione libseat attiva, ad esempio un nodo HIDRAW supportato e gestito dalla sessione. Il provider possiede il descrittore duplicato e restituisce la registrazione di sessione dopo aver fermato l'I/O.

Gli attributi sysfs non sono nodi dispositivo gestiti da libseat. Non devono essere aperti tramite `AureaSession::open_device()`. L'autorizzazione e il ciclo di vita sysfs restano un meccanismo di piattaforma separato e circoscritto. Un provider che usa soltanto sysfs non è un partecipante libseat per il solo fatto di controllare una periferica.

Un provider misto partecipa alla quiescenza della sessione soltanto per le risorse il cui accesso è realmente gestito da AureaSession. Deve comunque gestire le proprie risorse non-libseat secondo contratti separati di autorizzazione e arresto.

## 5. Accesso, politiche e identità del dispositivo sono distinti

Aurea Session risponde a una domanda circoscritta di piattaforma: questo proprietario può aprire ora un nodo dispositivo gestito dalla sessione e quale registrazione dovrà essere chiusa in seguito?

Non decide:
- che significato abbia il dispositivo per Input, Display o Device Lighting;
- se un dispositivo sia supportato da un protocollo di dominio;
- quali capacità debba pubblicare un dominio;
- come un dominio identifichi endpoint attraverso hotplug o riavvio del servizio;
- come le preferenze utente corrispondano all'hardware;
- come un dominio normalizzi eventi o gestisca comandi.

Ogni dominio crea e possiede le proprie identità runtime opache e generazioni. L'ID di registrazione sessione serve soltanto al tracciamento locale della chiusura. Non deve essere riutilizzato come identità di un dispositivo Input, identità di un output Display, identità endpoint Device Lighting o chiave di preferenza persistente.

Un dispositivo fisico può esporre più interfacce. Servizi differenti possono osservare indipendentemente lo stesso dispositivo fisico. Ciò non giustifica un registro globale condiviso, a meno che non siano prima identificati un secondo consumatore concreto e un contratto di ciclo di vita comune.

## 6. Ciclo di apertura, uso e chiusura

Per ogni registrazione dispositivo gestita dalla sessione, il proprietario deve rispettare questo ordine semantico:

1. Confermare che la sessione sia attiva e che il consumatore possa richiedere il dispositivo.
2. Aprire il dispositivo tramite l'unica autorità AureaSession.
3. Conservare il token di registrazione SessionDevice nello stesso proprietario che gestisce il descrittore del consumatore.
4. Consegnare al consumatore soltanto il descrittore posseduto necessario; non esporre il Seat.
5. Durante rimozione, pausa o arresto, fermare nuove operazioni e mettere in quiescenza l'I/O in corso.
6. Fermare o distruggere il provider/contesto proprietario del descrittore.
7. Rilasciare ogni descrittore duplicato posseduto dal consumatore.
8. Restituire il token SessionDevice corrispondente ad AureaSession e chiudere la registrazione libseat originale.
9. Dichiarare riuscito il rilascio soltanto quando il proprietario può dimostrare che descrittori e registrazione sono stati abbandonati.

Un consumatore non deve rilasciare il token SessionDevice continuando a usare un descrittore duplicato. Al contrario, rilasciare soltanto il duplicato non chiude la registrazione libseat originale.

Se la chiusura fallisce o la proprietà è incerta, segnalare un errore al coordinatore e mantenere lo stato della risorsa come indisponibile/incerto. Non trasformare silenziosamente un errore registrato nei log in una quiescenza riuscita.

`close_all_devices()` della sessione è un'operazione finale di pulizia del proprietario, da eseguire dopo l'arresto dei consumatori. Non sostituisce il teardown ordinario di ciascun dominio e non deve nascondere descrittori dei consumatori ancora attivi o non rilasciati.

## 7. Pausa, ripresa e arresto

### Pausa

Il coordinatore della sessione blocca nuove aperture gestite dalla sessione e invoca soltanto i consumatori attualmente registrati che possiedono tali risorse.

Ogni dominio:
- blocca nuove operazioni sul dispositivo;
- ferma il dispatch degli eventi o l'I/O del provider che dipendono dal dispositivo;
- invalida handle e stato dipendenti dall'accesso;
- rilascia descrittori duplicati e registrazioni SessionDevice associate;
- restituisce Quiesced soltanto dopo il completamento del confine di rilascio.

Il coordinatore conferma la sessione soltanto dopo che tutti i partecipanti richiesti restituiscono Quiesced, secondo il contratto di callback/deadline dei documenti 18, 20 e 25. Il teardown del dominio deve avvenire fuori dal borrow mutabile della sessione usato per il dispatch libseat.

### Ripresa

Ogni dominio riapre autonomamente i dispositivi necessari tramite la stessa autorità AureaSession, verifica interfaccia e capacità, crea nuove generazioni delle proprie risorse di dominio e pubblica la disponibilità soltanto dopo la verifica.

I vecchi descrittori e gli handle di dominio obsoleti non vengono riutilizzati. Il recupero riuscito di un dominio non implica che un altro sia pronto.

### Arresto

La composition root blocca nuove richieste e coordina l'arresto dei servizi/consumatori. Ogni consumatore rilascia i propri descrittori e restituisce la registrazione prima che AureaSession chiuda le registrazioni rimanenti e venga distrutta sul thread proprietario. La event source viene rimossa prima della distruzione della sessione.

L'ordine dell'arresto normale resta regolato dal documento 24; il rollback dell'avvio resta regolato dal documento 23.

## 8. Segnalazione di errori e proprietà

Il confine deve conservare informazioni sufficienti per distinguere:
- sessione inattiva o accesso non concesso;
- errore di apertura dispositivo;
- errore di duplicazione del descrittore;
- errore I/O del consumatore o del provider;
- errore di rilascio del descrittore;
- errore di chiusura della registrazione sessione;
- conflitto di proprietà/borrow che impedisce la chiusura immediata;
- rimozione del dispositivo o generazione di dominio obsoleta.

errno grezzi, percorsi dei dispositivi e diagnostica del backend restano nei log privati della piattaforma. Gli errori esposti ai domini devono descrivere l'esito rilevante senza rivelare dettagli d'implementazione Linux.

Una chiusura fallita non deve essere segnalata come rilascio riuscito. Se un consumatore non può dimostrare di aver smesso di usare un dispositivo, il coordinatore deve adottare il comportamento fail-closed del documento 20.

## 9. Regole di composizione e dipendenza

- Aurea Session non dipende da Input, Display, Device Lighting, Shell o AURORA Runtime.
- I servizi di dominio dipendono soltanto dal confine ristretto di accesso alla sessione di cui hanno bisogno, fornito dalla composition.
- La composition root possiede l'unica sessione e inietta l'accesso negli adapter di piattaforma concreti.
- AURORA Runtime possiede avvio/arresto/rollback generici dei servizi; non possiede registrazioni libseat né descrittori grezzi.
- Shell consuma contratti di dominio e stato di presentazione; non riceve descrittori grezzi della sessione.
- Non introdurre condivisione di descrittori tra domini, registro globale dispositivi, gestore hardware generico o event bus globale senza una decisione architetturale separata e supportata dal sorgente.

Il confine di accesso non deve forzare AureaSession dentro `ServiceLifecycle: Send + Sync`. Il proprietario libseat resta sul proprio thread, come definito nei documenti 17 e 25.

## 10. Decisioni lasciate intenzionalmente aperte

Questo contratto non seleziona:
- nuovi trait, struct, canali o tipi di token Rust;
- se un futuro consumatore su un altro thread richieda un meccanismo ristretto di richiesta/risposta;
- il grafo definitivo delle risorse DRM e il ciclo di vita dei descrittori;
- il meccanismo esatto per recuperare dalla reentrancy di chiusura Input;
- il provider Device Lighting concreto che userà la sessione;
- un inventario dispositivi condiviso, poiché non è dimostrato un proprietario comune del ciclo di vita.

Questi aspetti saranno risolti soltanto quando il consumatore corrispondente verrà ricostruito. In questa fase architetturale non introdurre API speculative né spostare file.

## 11. Contratti correlati

- [Composizione desktop — Proprietà della sessione](17-DESKTOP-COMPOSITION-SESSION-OWNERSHIP.md)
- [Sessione Disable — Quiescenza e conferma](18-SESSION-DISABLE-QUIESCENCE-ACKNOWLEDGEMENT.md)
- [Sessione Pause — Inventario dei partecipanti](19-SESSION-PAUSE-PARTICIPANT-INVENTORY.md)
- [Coordinatore sessione — Dispatch e politica degli errori](20-SESSION-COORDINATOR-DISPATCH-AND-FAILURE-POLICY.md)
- [Coordinatore sessione — Integrazione desktop](25-SESSION-COORDINATOR-DESKTOP-INTEGRATION.md)
- [Confine provider Linux Device Lighting](13-DEVICE-LIGHTING-LINUX-PROVIDER-BOUNDARY.md)
- [Ciclo di vita endpoint Device Lighting](14-DEVICE-LIGHTING-ENDPOINT-LIFECYCLE.md)
- [Confini del servizio Input](10-INPUT-SERVICE-BOUNDARIES.md)

Questo documento non autorizza modifiche a codice o API, test, build, CI, ISO o verifiche hardware.
