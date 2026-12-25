<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# Aurea Session — Proprietà e accesso ai dispositivi dei domini

**Stato:** versione italiana del contratto architetturale 26. Definisce proprietà delle risorse e semantica del ciclo di vita, non nuove API Rust né un'implementazione. Non sono state eseguite né autorizzate modifiche al codice, build, test, CI, ISO o verifiche hardware.

## Decisione

Aurea Session è l'unica autorità per aprire e registrare i nodi dispositivo regolati dalla sessione libseat attiva. Non diventa un gestore hardware generico e non possiede le politiche dei domini. Ogni servizio possiede i propri consumatori, descrittori duplicati, provider, stato ed operazioni di teardown.

La composition root fornisce la stessa istanza AureaSession ai consumatori che ne hanno bisogno. Non crea Seat duplicati e non distribuisce la proprietà del Seat grezzo.

## Evidenze attuali

Il sorgente di Aurea Session offre `open_device()`, che conserva la registrazione libseat originale e restituisce un `SessionDevice` con un descrittore duplicato e un ID di registrazione. `try_clone_fd()` consente al consumatore di ottenere un proprio descrittore. `close_device()` rilascia il token e chiude la registrazione originale. `close_all_devices()` presuppone che i consumatori abbiano prima fermato l'I/O e rilasciato i duplicati.

L'adapter Linux Input usa `AureaSessionInputAccess`: apre attraverso la sessione condivisa, conserva il token SessionDevice mentre libinput usa il descrittore duplicato e restituisce la registrazione alla chiusura libinput. Se il borrow mutabile della sessione fallisce nel percorso di chiusura, il codice attuale registra un errore; non dimostra la chiusura immediata della registrazione, che resta trattenuta dalla sessione fino alla pulizia successiva.

Il compositor attuale è soltanto un confine di ricostruzione: non esiste un proprietario DRM/KMS operativo. Il desktop non compone ancora AureaSession o AURORA Runtime.

## Proprietà delle risorse

- AureaSession possiede Seat e registrazioni libseat originali.
- Il consumatore possiede il descrittore duplicato e lo stato del provider.
- Il consumatore ferma l'I/O e rilascia il duplicato prima di restituire SessionDevice.
- AureaSession chiude la registrazione originale soltanto dopo il rilascio del duplicato.
- I descrittori, i percorsi e i nomi dei nodi kernel restano dettagli privati; non sono identità persistenti.
- Un errore di chiusura o un'incertezza sulla proprietà non può essere dichiarato come rilascio riuscito.

## Confini dei domini

### Input
Input possiede identità, capacità, eventi normalizzati e politiche. L'adapter Linux possiede libinput, udev e descrittori ricevuti. Non crea un altro Seat e non usa implicitamente descrittori aperti da altri domini.

#### Disallineamento sui flag di accesso Input

L'attuale contratto `LinuxInputSession::open_device()` riceve i flag di accesso richiesti da libinput, ma `AureaSessionInputAccess::open_device()` chiama il parametro `_flags` e non lo utilizza. Invoca `AureaSession::open_device(path)`, la cui interfaccia attuale non prevede a sua volta un parametro per i flag.

È un disallineamento concreto tra contratti. Il sorgente esaminato non dimostra se il backend libseat selezionato garantisca già la modalità di accesso attesa da libinput, né come applicare la modalità richiesta senza aggirare la proprietà della sessione. Non bisogna presumere che i comportamenti siano equivalenti. Prima di implementare il percorso Input occorre verificare la semantica di libseat 0.2.4 e del backend, quindi definire come la modalità richiesta da libinput venga rispettata o rifiutata. Questa osservazione non autorizza un'apertura diretta alternativa.

### Display / DRM-KMS
Il futuro proprietario Display gestirà le proprie risorse DRM e il proprio teardown. Quando usa un nodo gestito da libseat, apre tramite la stessa AureaSession. Ferma invii e I/O, rilascia risorse dipendenti e duplicato, quindi restituisce SessionDevice. Al momento non esiste un partecipante DRM operativo.

### Device Lighting
Un provider usa AureaSession soltanto per nodi dispositivo gestiti dalla sessione, ad esempio un HIDRAW supportato. Gli attributi sysfs non sono nodi libseat e richiedono un meccanismo di autorizzazione separato. Un provider solo sysfs non è un partecipante libseat per questo motivo.

## Ciclo di vita obbligatorio

1. Verificare che la sessione sia attiva.
2. Aprire il dispositivo tramite AureaSession.
3. Conservare SessionDevice presso il proprietario del consumatore.
4. Consegnare soltanto il descrittore duplicato necessario.
5. Fermare nuove operazioni e mettere in quiescenza l'I/O.
6. Arrestare il provider o contesto che usa il descrittore.
7. Rilasciare tutti i descrittori duplicati.
8. Restituire SessionDevice e chiudere la registrazione originale.
9. Dichiarare il rilascio riuscito soltanto se tutte le risorse sono state effettivamente rilasciate.

`close_all_devices()` è una pulizia finale della sessione, non sostituisce il teardown dei domini e non deve nascondere consumatori ancora attivi.

## Pausa, ripresa e arresto

Durante Disable il coordinatore blocca nuove aperture e invoca i soli consumatori registrati. Ogni dominio ferma I/O e dispatch, invalida gli handle dipendenti dall'accesso, rilascia duplicati e registrazioni e restituisce Quiesced soltanto dopo il completamento. Il coordinatore conferma la pausa solo dopo tutti i risultati richiesti, secondo i documenti 18, 20 e 25.

Dopo Enable ogni dominio riapre autonomamente i dispositivi tramite la stessa AureaSession, verifica interfaccia e capacità e crea nuove generazioni. I vecchi descrittori non vengono riutilizzati.

Durante l'arresto ogni consumatore rilascia le proprie risorse prima che la sessione chiuda le registrazioni residue e venga distrutta sul thread proprietario. Si applicano i documenti 23 e 24.

## Dipendenze

Aurea Session non dipende da Input, Display, Device Lighting, Shell o AURORA Runtime. I domini dipendono soltanto dal confine ristretto di accesso fornito dalla composition. AURORA Runtime gestisce start/rollback/stop dei servizi, non i descrittori libseat. Shell consuma contratti di dominio e non riceve descrittori grezzi. Non introdurre registri globali, condivisione di descrittori o gestori hardware generici senza una decisione separata supportata da un'esigenza concreta.

AureaSession non va forzata in `ServiceLifecycle: Send + Sync`; il proprietario libseat resta sul proprio thread.

## Decisioni aperte

Non sono definiti nuovi trait, struct, canali, token, meccanismi cross-thread, grafo DRM definitivo o recupero esatto dalla reentrancy di chiusura Input. Saranno valutati quando i relativi consumatori verranno ricostruiti. Nessuna API speculativa o spostamento di file è autorizzato in questa fase.

## Riferimenti

- [Contratto inglese 26 — Aurea Session Domain Device Access](../architecture/AURORA/26-SESSION-DOMAIN-DEVICE-ACCESS-OWNERSHIP.md)
- [Coordinatore sessione — Integrazione desktop](../architecture/AURORA/25-SESSION-COORDINATOR-DESKTOP-INTEGRATION.md)
- [Confini del servizio Input](../architecture/AURORA/10-INPUT-SERVICE-BOUNDARIES.md)
- [Confine provider Linux Device Lighting](../architecture/AURORA/13-DEVICE-LIGHTING-LINUX-PROVIDER-BOUNDARY.md)

Questo documento non autorizza modifiche a codice o API, test, build, CI, ISO o verifiche hardware.
