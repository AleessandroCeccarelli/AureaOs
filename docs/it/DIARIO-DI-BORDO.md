# Diario di bordo AureaOS — archivio storico

> **Documento storico, non stato operativo corrente.** Le note seguenti fotografano attività e verifiche fino al 4 dicembre 2026. Le istruzioni, le priorità e le dichiarazioni di mancato avvio riportate sotto sono superate dagli aggiornamenti successivi. Il desktop è stato osservato in esecuzione su hardware Lenovo il 7–8 dicembre 2026; questo non certifica una ISO corrente identificata da checksum né il completamento di tutte le funzioni. Per lo stato attuale consultare la [roadmap](ROADMAP.md), la [ISO Factory](ISO-FACTORY.md) e la [politica di manutenzione della documentazione](../development/DOCUMENTATION-MAINTENANCE.md).

Ultimo aggiornamento del contenuto storico: 4 dicembre 2026  
Branch riportato nello snapshot storico: `main`  
Base di sistema: Fedora Linux 45, x86_64  
Image factory: KIWI NG

## Gate di rilascio — checkpoint storico del 4 dicembre 2026 (superato)

La priorità allora prevista, con scadenza 5 dicembre, era produrre una Live ISO Fedora 45 da `main`, superare il validatore e avviarla sul Lenovo. Questa scadenza è trascorsa e il piano è conservato solo come cronologia. Non aggiungere nuove funzioni Launcher/Dock prima di questo risultato. Il run CI `47326881718` ha superato tutti e quattro i job sul commit `888a42c58c87a70205a1c9d504b03b9f8634fb3f`; il run `47327314321` verifica la successiva correzione dei metadati KIWI. Nessuna ISO attuale è stata ancora costruita e avviata con successo. La precedente prova USB diretta si è bloccata dopo l'avvio del kernel; l'errore Ventoy nel Live-root è un caso distinto. Non attribuire una causa senza log della nuova prova.

La catena di accettazione è: `main` pulito → KIWI `system prepare` → compilazione nativa in `config.sh` → KIWI `system create` → `validate-live-image.sh` → SHA-256 → scrittura USB diretta → avvio UEFI Lenovo → desktop visibile. Conservare workspace e log. Output ISO: `~/Documenti`.

## Stato tecnico registrato al 4 dicembre 2026 (storico)

La sessione grafica era configurata per essere avviata da `aurea-desktop.service` su tty1. Il wrapper `aurea-live-session` attende fino a 20 secondi la comparsa di un dispositivo DRM e poi concede fino a 5 secondi a udev per completare l'inventario dei dispositivi. Se una delle due fasi fallisce, il wrapper interrompe l'avvio e registra il motivo su journald/tty1. Il servizio usa `Restart=no`: un compositor che fallisce non viene rilanciato in un ciclo automatico; la console indipendente tty2 resta disponibile per diagnosi.

AureaOS è una distribuzione Linux con livello desktop proprietario. Il sistema base fornisce kernel, firmware, servizi e pacchetti; l'esperienza desktop e le applicazioni di sistema sono sviluppate dal progetto.

Vincoli tecnici:
- Rust.
- Wayland esclusivo.
- OpenGL ES tramite EGL come percorso grafico esclusivo.
- AURORA come architettura dei servizi e del backend AureaOS.
- Nessun server X11, XWayland o ambiente desktop GNOME, KDE o Xfce. Il rendering del compositor utilizza OpenGL ES 2 tramite EGL con l'implementazione grafica AureaOS.
- Flatpak è incluso come infrastruttura Fedora; nell'immagine Live attuale non sono configurati Flathub né altri remoti di terze parti.
- Architettura modulare e responsabilità separate.

## Cambio della strategia ISO — 29 novembre 2026

È stata adottata Fedora Linux 45 come base di AureaOS Roma 1.0 e KIWI NG come unica image factory iniziale.

La nuova catena è:
1. Descrizione immagine in `tools/iso/fedora/config.xml`.
2. Bootstrap root tree tramite `kiwi-ng system prepare`.
3. Hook `config.sh` per compilare il desktop Rust, generare asset e configurare la sessione.
4. Creazione ISO tramite `kiwi-ng system create`.
5. Validazione della voce El Torito UEFI, SquashFS Live e payload AureaOS.
6. Prova QEMU/OVMF e prova fisica diretta sul Lenovo con Fedora Media Writer; Ventoy resta un test secondario facoltativo.

Bootloader: GRUB2. Live initramfs: dracut con modulo `dracut-kiwi-live`. Filesystem Live: SquashFS con overlay. Secure Boot non rientra nella prima verifica di Roma 1.0.

## Implementazione pubblicata

- `tools/iso/fedora/config.xml`: Fedora 45, DNF5, repository firmati, pacchetti runtime/build, KIWI Live, GRUB2 UEFI.
- `tools/iso/fedora/config.sh`: compilazione desktop, HEIF, asset cursore/menu, sessione systemd/PAM, controllo librerie e rimozione degli strumenti di build.
- `tools/build/bootstrap-fedora.sh`: fase KIWI prepare.
- `tools/iso/build-live-iso.sh`: snapshot Git immutabile, workspace persistente, prepare/create separati, ripresa controllata e pubblicazione artefatti.
- `tools/iso/validate-live-image.sh`: controlli strutturali ISO e payload desktop.
- `.github/workflows/iso-build.yml`: workflow manuale di build diagnostica remota; la build di produzione resta nativa sulla workstation Fedora e deposita la ISO in `~/Documenti`.
- Documentazione aggiornata in italiano e inglese.

## Stato delle verifiche

La prima esecuzione GitHub Actions del 29 novembre ha raggiunto il container Fedora 45 e installato i prerequisiti, ma il build script è terminato prima del bootstrap perché il checkout montato nel container privilegiato non era marcato come directory Git sicura.

Correzione: aggiunto il passaggio `git config --global --add safe.directory "$GITHUB_WORKSPACE"` nel workflow.

La CI Rust sul commit `888a42c58c87a70205a1c9d504b03b9f8634fb3f` è terminata con successo il 4 dicembre 2026: tutti e quattro i job (workspace Fedora 45, compatibilità media/desktop, rustfmt e audit dipendenze) sono verdi nel run `47326881718`. Il successivo run `47327314321` verifica i metadati dell'immagine e la modifica più recente alla politica di riavvio del servizio desktop è stata validata con tutti e quattro i job verdi nel run `47327640207` sul commit `4116a7e1ff339fc83f1f94fa15b20f7bb65bd8cd`. Questi risultati non equivalgono a una build KIWI o a una ISO avviata. Non risulta ancora una nuova ISO strutturalmente validata o verificata sul Lenovo.

Restano da verificare:
- KIWI prepare sul commit corrente;
- compilazione del desktop nel root tree;
- KIWI create;
- validazione ISO;
- boot QEMU/OVMF;
- boot fisico diretto sul Lenovo.

## Priorità successive

1. Ottenere la prima ISO Fedora/KIWI completa e strutturalmente validata.
2. Correggere eventuali errori reali del bootstrap o della composizione immagine.
3. Avviare la stessa ISO in QEMU/OVMF e poi direttamente da USB creata con Fedora Media Writer.
4. Solo dopo la prova di boot, completare il blocco puntatore, touchpad, touchscreen, tablet, DRM/KMS ed EGL/OpenGL ES su hardware.
5. Continuare con le rifiniture della UI.

## Regola di consegna

Non dichiarare una build, un test o un boot riuscito senza output verificabile. Conservare workspace, log, checksum e ISO candidate delle esecuzioni fallite.

### Correzioni Fedora 45 emerse dal primo prepare

Il primo tentativo KIWI ha identificato due problemi concreti: i nomi dei pacchetti Wayland runtime erano errati (ora `libwayland-client` e `libwayland-server`) e il backend DNF5 di KIWI passava nomi di plugin legacy non disponibili in Fedora 45. È stato aggiunto uno shim Python locale e limitato al processo che rimuove soltanto quell'argomento obsoleto. È stata inoltre disattivata la verifica delle firme dei metadati repository, mantenendo la verifica delle firme dei pacchetti RPM.


### Primo avanzamento reale della build Fedora 45

La build successiva ha superato la risoluzione pacchetti e l'installazione del root tree KIWI, arrivando alla compilazione Rust del desktop nativo. La compilazione si è fermata per un riferimento errato alla variabile `_format` nel ramo AVIF del decoder. La correzione è stata pubblicata; il nuovo run deve verificare compilazione, completamento prepare/create e validazione strutturale ISO.


## Aggiornamento desktop — 3 dicembre 2026

### Dock e Launcher: stato del codice

Il lavoro è passato dai soli modelli di stato a un primo percorso di artwork nel compositor OpenGL ES/EGL:

- La Dock dispone di una superficie grafica compositor-owned a larghezza output e del marchio Aurea sovradimensionato.
- Lo Shell conserva lo stato di apertura/chiusura del Launcher e lo pubblica al compositor tramite il controller condiviso.
- Il compositor disegna un pannello Launcher ampio, ancorato alla A e sviluppato verso destra. Il marchio Aurea viene composto davanti al pannello.
- Dock e Launcher condividono il materiale attuale: tema chiaro neutro `#F3F3F3`, tema scuro neutro `#202020`, opacità base 78%, bordo tenue adattato al tema.
- Il raggio degli angoli è di 22 px logici per entrambi. L'ombra del Launcher è spostata, ma non aumenta il raggio.

### Cosa non è ancora pronto

Il pannello Launcher è ancora una superficie grafica senza campo di ricerca, applicazioni, risultati Quaero, gestione del focus o navigazione da tastiera completa. Anche le sezioni della Dock, le anteprime delle finestre, gli indicatori di stato reali e Quick Settings non costituiscono ancora un'interfaccia completa.

È stata definita l'animazione desiderata: sobria, ispirata a macOS, con dissolvenza e movimento/ingrandimento minimo che parte dalla A, chiusura simmetrica e inversione fluida senza rimbalzi. **Non è ancora implementata nel runtime**: mancano controller temporale, campionamento per frame e richieste di redraw fino al termine.

### Verifica

I commit grafici più recenti sono `01a2388`, `bcdc24c`, `14a8cb9`, `f1f1cef`, `48380fa`, `3c6c65f` e `442f419`. Per questo blocco non è stata ancora eseguita una verifica raggruppata di rustfmt, Cargo build/test o CI. Non sono state eseguite una nuova build ISO né una verifica visiva su monitor fisico. Non dichiarare quindi Dock/Launcher conclusi o hardware-validati.

### Prossimi passi

1. Implementare l'animazione reale del Launcher e la pianificazione dei frame.
2. Consolidare la composizione visiva del pannello prima di introdurre ricerca e applicazioni.
3. Completare le sezioni e le interazioni della Dock.
4. Collegare Quick Settings e indicatori ai servizi Fedora reali.
5. Eseguire una verifica raggruppata e poi una prova visiva sulla macchina target.


## Rafforzamento dell'avvio della sessione grafica — 3 dicembre 2026

Il lavoro immediato è concentrato sul raggiungimento affidabile della sessione grafica nativa, senza introdurre un desktop dimostrativo o un client Welcome.

- `aurea-desktop.service` resta il punto d'ingresso della sessione su `tty1`: utente dedicato `aurea`, sessione PAM `aurea-desktop`, registrazione `pam_systemd`, backend libseat `logind` e variabili d'ambiente Wayland.
- Il launcher Live attende fino a 60 secondi la comparsa di un dispositivo DRM prima di avviare `aurea-desktop`. In assenza del dispositivo, l'errore resta visibile sul terminale e nel journal.
- Il servizio systemd riprova un avvio fallito con pausa di 3 secondi, per un massimo di tre tentativi nella finestra configurata. Non viene sostituito il compositor con una shell o una finestra dimostrativa.
- Il validatore della ISO ispeziona il contenuto effettivo di SquashFS e controlla unità systemd, PAM/logind, launcher Live, attivazione del servizio e attesa DRM.
- Corretti due test del contratto Dock: coordinate di presentazione coerenti con il bordo inferiore dell'output e tempo di transizione deterministico.
- Applicata la formattazione Rust all'intero workspace.

### Verifica CI

Il run `47062565335` ha completato con successo compilazione del workspace Fedora 45, compilazione del compositor con DRM/GLES, test del workspace e test del compositor con DRM/GLES. Il controllo di formattazione di quel run apparteneva al commit precedente all'applicazione di rustfmt e non costituisce la verifica della versione formattata.

Nota storica del 3 dicembre: il run `47062976634` aveva evidenziato ShellCheck `SC2016`, poi corretto nel commit `6b65c737`; il run `47063220841` risultò successivamente verde. Questa sequenza è superata dalle verifiche del 4 dicembre riportate nel checkpoint di rilascio all'inizio del documento. Il raggiungimento della schermata AureaOS sul monitor resta il criterio di accettazione: la compilazione e i test non lo sostituiscono.


## Verifica raggruppata completata — 3 dicembre 2026

Il run GitHub Actions `47063220841`, sul commit sorgente `6b65c737ef4b20b97865becccba7ed7dae67bdac`, è concluso con esito positivo in tutti i quattro job:

- Fedora 45 build and test workspace: success.
- Fedora 45 native media and desktop compatibility: success.
- Rust formatting: success.
- Rust dependency security audit: success.

Lo stato aggiornato al 4 dicembre 2026 è documentato nel README e nella Roadmap: il commit desktop `ac146624a1c86d6759c88bb310f95825689bf355` ha superato tutti e quattro i job CI nel run `47324276950`. La build KIWI e il boot fisico restano da eseguire.

**La build KIWI non è stata eseguita da questo run:** `.github/workflows/iso-build.yml` è manuale e destinato a diagnostica remota; la produzione della ISO resta sulla workstation Fedora 45, con output predefinito `~/Documenti`. Non dichiarare una ISO generata o validata.

### Prossimo gate operativo

Sul laptop Fedora 45, aggiornare `main`, verificare il checkout pulito e lanciare `bash tools/iso/build-live-iso.sh`. Conservare integralmente workspace e log. Se prepare e create completano e il validatore passa, verificare checksum, poi provare la stessa ISO prima in QEMU/OVMF e successivamente con Fedora Media Writer sul Lenovo. La prima schermata accettata è wallpaper AureaOS visibile e puntatore fisicamente funzionante.


## Diagnostica della catena grafica — 7 dicembre 2026

Il compositor registra ora checkpoint espliciti durante la costruzione del server: inventario DRM ricevuto da udev, dispositivi acquisiti tramite libseat, dispositivi GBM inizializzati, renderer GLES2/EGL inizializzati e presenter KMS attivi. In caso di avvio incompleto, l'ultimo checkpoint nel journal restringe la diagnosi alla transizione successiva senza confondere la semplice presenza di `/dev/dri/card*` con una presentazione grafica riuscita.

La catena da distinguere nei log è: nodo DRM creato → proprietà udev disponibili → sessione libseat attiva → FD DRM acquisito → GBM pronto → EGL/GLES2 pronto → superficie/presenter KMS inizializzato → primo frame e VBlank. La presenza dei checkpoint non sostituisce la prova su hardware: al momento non viene dichiarato alcun nuovo boot fisico, build ISO o test. La prossima verifica consolidata sarà eseguita nativamente su Fedora 45 prima della produzione ISO, come concordato.


## Aggiornamento — 10 dicembre 2026

### Desktop su hardware reale

Nella sessione di sviluppo del 7–8 dicembre il desktop AureaOS è stato osservato avviato sul Lenovo. L'utente ha riportato assenza di sfarfallii, apertura del Launcher con il tasto A e con Super. Il menu contestuale è visibile ma le sue voci non sono ancora operative. Sul touchpad è stata rilevata una semantica non corretta del tap: l'obiettivo è apertura/chiusura con un singolo tap. Il Launcher richiede un redesign visivo e correzioni di interazione; il Dock non corrisponde ancora al disegno concordato. Il tiling non è stato ancora verificato trascinando una finestra reale.

Questo risultato aggiorna le precedenti note del 4 dicembre che descrivevano il desktop come non ancora visibile. Non implica che tutte le funzioni desktop, la ISO o la compatibilità hardware siano state validate.

### Aurea Terminal

Al momento di questa nota storica, lo sviluppo proseguiva sul branch `feature/aurea-terminal-development`, separato da `main`. Questa indicazione è superata: dall'11 dicembre 2026 AureaOS utilizza esclusivamente `main`, senza branch alternativi. I blocchi implementati nel runtime includono sessioni PTY indipendenti, gestione e riordino schede, snapshot per UI, preferenze validate, ponte verso il Clipboard condiviso di AureaOS, catalogo semantico dei comandi e mappa scorciatoie. Restano da integrare l'interfaccia nativa, menu e dispatch effettivi, schermata preferenze e persistenza. La ricerca output deve riutilizzare i modelli già presenti in `aurea-terminal-screen`; l'esportazione è limitata allo scrollback ancora conservato.

La decisione operativa è completare il blocco Terminal prima di avviare il ciclo complessivo di test e correzioni. Non sono dichiarati test eseguiti per i commit del branch finché non viene lanciata la relativa verifica.


---

# Checkpoint operativo — 26 dicembre 2026

Questa sezione aggiorna lo stato operativo dopo l'archivio storico del 4 dicembre. Le note storiche precedenti restano conservate e non costituiscono lo stato corrente. La fonte primaria per i dettagli tecnici resta il codice su `main` e la specifica [Display/KMS Route Transitions](../architecture/AUREA-DISPLAY-KMS-ROUTE-TRANSITIONS.md).

## Decisioni confermate

- Lavorare esclusivamente sul branch `main`; non creare branch temporanei o paralleli.
- Mantenere AureaOS e i suoi servizi proprietari in Rust, senza introdurre C++, Java, bridge o linguaggi aggiuntivi.
- Procedere in sequenza architetturale, completando un blocco prima di passare al successivo. Prima di ogni modifica leggere i sorgenti correnti e rispettare ownership, contratti e API esistenti.
- Privilegiare modularità: cartelle e file piccoli con manager e responsabilità esplicite; evitare file monolitici.
- Sicurezza e privacy sono requisiti trasversali: validazione fail-closed, confini di fiducia e device identity espliciti, ownership delle risorse non ambigua, errori e rollback visibili, nessuna divulgazione non necessaria di dati hardware o identità fisiche.
- Non eseguire build, test, CI, ISO o verifiche hardware durante il completamento del blocco. La verifica sarà raggruppata dopo che il blocco concordato sarà completato e collegato.

## Lavoro DRM/KMS registrato in questo checkpoint

Il lavoro su `main` ha costruito progressivamente le basi per una transizione Display/KMS con ownership esplicita:

- Slot di transizione per-device, piani scoped per device e contenitori di risorse preparate validati.
- Registro forte dei framebuffer guard, con ritiro consentito solo dopo conferma del detach scanout e ripristino dell'ownership in caso di distruzione fallita.
- Allocazione GBM per device con controlli su dimensioni, formato, usage e modifier; allocatore scanout che registra framebuffer KMS e guard posseduti.
- Associazione dei framebuffer KMS preparati al contenitore di risorse della transizione.
- Registrazione batch atomica dei framebuffer guard e delle generazioni output.
- Preparazione e pubblicazione staged del registro output Display, con ID logici assegnati senza mutare lo stato pubblico durante la fase di prepare.
- Coordinamento transazionale per-device fra Display, generation authority e KMS presentation: preflight, commit generazioni, registrazione KMS, pubblicazione Display e rollback circoscritto ai record non ancora presentati.
- Discovery DRM read-only per device, con inventario, stato connector, EDID, percorso sysfs canonico e osservazioni encoder/CRTC. I fallimenti di arricchimento restano espliciti e non vengono trasformati in identità o route inventate.
- Join fra snapshot discovery e allocazioni KMS, con controlli di appartenenza device/connector, modalità supportata, encoder, compatibilità CRTC, clone group e conflitti di ownership.
- Reconciliation topologica globale e partizionamento dei piani di transizione per device.

## Avanzamento del 26 dicembre

Sono stati pubblicati su `main` i seguenti collegamenti:

1. `DisplayTopologyInput::registrations_for_device` converte esclusivamente i nuovi output del piano topologico in registrazioni non ancora pubblicate per un singolo device. Ogni registrazione deve corrispondere all'osservazione originale e a una sola route KMS validata; identità, CRTC, encoder, modalità e clone group provengono dai dati già verificati.
2. `DisplayDeviceRuntime::register_topology_outputs_batch` è il punto di ingresso per-device: deriva il batch dal piano e lo passa alla transazione Display/KMS già esistente.
3. Il batch vuoto resta un no-op e non incrementa la revisione del registro.
4. La specifica architetturale è stata aggiornata con la sezione 24, che descrive il collegamento discovery/topology → registrazione transazionale.

Commit di questo checkpoint:
- `9d31251671d131c7e22da4b80766e647f81c2453` — conversione del piano topologico in registrazioni per-device.
- `fb34bf62bfc1d0c43dfc598ef67575225f12c273` — collegamento al runtime Display.
- `cef5fa6c6aa6c401c0bf5a5205df7eb89d88b804` — sezione 24 della specifica architetturale.
- `27ecef339350eb211a412e5529868f29e6899649` — semantica no-op per batch vuoto.

I quattro file interessati sono stati riletti da `main` dopo la scrittura e la presenza delle nuove API/sezioni è stata confermata. **Questo è un controllo statico dei contenuti pubblicati, non una verifica di compilazione o runtime.** In questo checkpoint non sono state eseguite build, test, CI, creazione ISO o prove hardware.

## Stato e prossimo blocco

**Implementato nel codice:** conversione del piano topologico in registrazioni per-device e collegamento al coordinatore transazionale di registrazione output.

**Non ancora integrato end-to-end:** allocazione concreta delle risorse di transizione per ogni route (buffer GBM, framebuffer KMS, import/lease del renderer) e assemblaggio completo nel percorso del compositor/event loop. La registrazione logica degli output non equivale a un modeset o a uno scanout attivo.

**Prossimo lavoro:** collegare la preparazione delle risorse fisiche GBM/framebuffer alle transizioni Display, riutilizzando i manager e i guard già esistenti. La fase Prepare dovrà mantenere ownership completa delle risorse nuove, validare la corrispondenza uno-a-uno con le route target e poter essere abortita senza toccare lo scanout corrente. Nessuna submission KMS o attivazione scanout finché l'intera catena di ownership, conferma, pubblicazione e retirement non sarà completata e revisionata.


### Integrazione delle risorse GBM/KMS nella Prepare — 26 dicembre 2026

Ulteriore avanzamento sul blocco DRM/KMS:

- `DisplayPreparedResources::from_kms_framebuffers` associa i framebuffer GBM/KMS già allocati alle route di aggiunta/riconfigurazione del piano immutabile. Riutilizza la validazione completa già esistente: una risorsa per ogni route attesa, nessuna risorsa inattesa o duplicata e corrispondenza esatta dei metadati di route.
- `DisplayDeviceRuntime::mark_transition_kms_framebuffers_prepared` trasferisce il bundle validato nello slot della transizione per-device, delegando anche il controllo di identità e piano allo slot esistente.
- Gli errori di validazione delle risorse preparate sono ora rappresentati esplicitamente in `DisplayDeviceError`.
- La sezione 25 della specifica Display/KMS descrive questo confine e chiarisce che il percorso copre soltanto il framebuffer: gli import/lease del renderer non sono ancora integrati.

Commit:
- `93909018432b359cac6709dd7bbada2f35857429` — costruzione del bundle validato da framebuffer GBM/KMS.
- `7bf81fa01a4a61dc5e3552eb9c4d64b350fcd350` — errore esplicito nel runtime Display.
- `448b72e68b71e2c98896dad7ca6627bf5752d99f` — trasferimento nel transition slot per-device.
- `e2e05363f6c5d334d313058f09c00dc87918fed4` — documentazione sezione 25.

Il percorso riceve framebuffer già allocati e registrati tramite il manager KMS esistente: non introduce un secondo allocator, non effettua modeset, non invia richieste atomiche e non modifica lo scanout corrente. Nessuna build, test, CI, ISO o prova hardware è stata eseguita.

Prossimo punto: verificare e progettare l'integrazione dei renderer import/lease nello stesso pacchetto opaco di risorse, mantenendo ownership e teardown separati e senza introdurre dipendenze premature fra Display, KMS e renderer.


### Audit del confine renderer e correlazione eventi KMS — 26 dicembre 2026

La verifica dei contratti reali ha corretto la sequenza del prossimo lavoro: non si introduce ancora un renderer lease o un adapter EGL/GLES. La specifica Wayland dichiara che `aurea-wayland/src/core.rs` è soltanto uno scaffold e non implementa buffer attachment, stato pending/current, buffer-use lease, import, rendering o release. La specifica Native Scene conferma inoltre che il crate compositor è una frontiera architetturale ricostruita e che il renderer nativo non è ancora implementato. Un adapter renderer adesso sarebbe quindi prematuro e rischierebbe di dipendere da API transitorie o inesistenti.

L'audit ha anche trovato documentazione KMS non allineata al codice corrente. Il sorgente effettivo mostra che:
- `aurea-kms/src/atomic/linux_uapi.rs` (tramite l'API esportata `submit_atomic_request_with_token`) effettua la submission con token nonzero;
- `events/kernel.rs` conserva il `user_data` a 64 bit negli eventi DRM grezzi;
- `events/router.rs` contiene `KmsTokenPageFlipRouter`, che risolve il token esatto e usa il CRTC solo come controllo;
- `presentation/coordinator.rs` usa il router token-based, prevalida lifecycle/generazioni e consuma il completamento soltanto dopo le verifiche;
- `KmsManager` espone il percorso al dominio Display.

Sono state quindi corrette le specifiche `AUREA-KMS-PRESENTATION-EVENT-IDENTITY.md` e `AUREA-WAYLAND-SURFACE-TO-KMS-HANDOFF.md`: la correlazione token è implementata al confine del servizio KMS; resta da collegare il dispatch degli eventi al loop compositor, legare l'attivazione/disattivazione della generation authority al ciclo reale Session/device e completare il retirement dei guard Display e le lease Wayland.

Fonti sorgente rilette su `main`:
- `aurea-kms/src/events/router.rs` — router token e router CRTC legacy.
- `aurea-kms/src/events/kernel.rs` — decoder grezzo e sorgente Calloop duplicata.
- `aurea-kms/src/presentation/coordinator.rs` — submission, token e completamento attivi.
- `aurea-kms/src/manager/kms.rs` — facade pubblica.
- `aurea-display/src/device.rs` — generazioni, manager KMS e gate di chiusura.
- `aurea-compositor/src/event_loop.rs` — loop Calloop owner-thread.
- `aurea-wayland/src/core.rs` — scaffold protocollo incompleto.

Commit documentazione:
- `9e6c845b34075fa3034b872ab5cf4eab24366d23` — stato KMS event identity corretto.
- `dbf38419816964f852aaee6661efe97622ed9afa` — handoff Wayland/KMS corretto.

Nessuna build, test, CI, ISO o prova hardware è stata eseguita.

**Ordine aggiornato:** prima integrare la sorgente eventi KMS nel loop owner-thread e rendere esplicita la sua rimozione prima del close del descriptor; poi completare l'ownership/retirement dei framebuffer Display; solo dopo affrontare il contratto Wayland buffer-use e renderer read lease. Non implementare import o direct scanout prima che le lease e la sincronizzazione siano definite.


### Ingresso eventi DRM nel proprietario Display — 26 dicembre 2026

È stato aggiunto `DisplayDeviceRuntime::dispatch_kms_event` in `Aurea-Platform/aurea-display/src/device.rs`. Il metodo accetta un `KmsKernelEvent` già decodificato, rifiuta l'invocazione quando il dispositivo non è `Active` e inoltra l'evento al `KmsManager` posseduto da quel runtime, passando la sua `KmsGenerationAuthority`. Gli errori del coordinatore KMS sono preservati come `DisplayDeviceError::Kms`; gli eventi non-page-flip continuano a produrre `Ok(None)` secondo il contratto KMS. Il callback futuro non dovrà quindi accedere direttamente a `kms_manager_mut()` né procurarsi un'autorità esterna.

La sorgente Calloop non è stata ancora registrata: `aurea-kms::create_event_source` fornisce attualmente il `Generic<OwnedFd>` duplicato, ma non esiste ancora un proprietario di registrazione integrato con il ciclo di vita Session/Display. Non è sicuro aggiungere un adapter che prometta la rimozione automatica senza avere il composition root e il partecipante Session reali. Il prossimo passaggio deve definire la registrazione sul loop owner-thread e rendere obbligatoria la rimozione della sorgente prima di `DisplayDeviceRuntime::begin_close` e della chiusura del descriptor autorevole.

Aggiornata anche `AUREA-DISPLAY-KMS-GENERATION-OWNERSHIP.md` per distinguere il nuovo ingresso Display dal collegamento Calloop ancora mancante.

Commit:
- `d70944cbde3ca4a8a56a49b52ba0608ac008374a` — dispatch evento KMS attraverso Display.
- `83d5178bb2629b44538e1a4f19fc89edb908a5e8` — contratto generazioni aggiornato.

Nessuna build, test, CI, ISO o prova hardware eseguita.


### Verifica ownership per la sorgente DRM Calloop — 26 dicembre 2026

Il passo successivo non è stato implementato come adapter isolato: l'ispezione dei manifest e dei proprietari reali ha dimostrato che manca la composizione necessaria per farlo in sicurezza.

Fatti verificati su `main`:
- `components/aurea-desktop/Cargo.toml` dipende da Shell e Compositor, ma non da `aurea-session`, `aurea-display` o `aurea-runtime`.
- `Aurea-Shell/aurea-shell/Cargo.toml` non dipende da Session o Display.
- `aurea-compositor` dipende da Calloop e Wayland, non da Display/KMS. Il suo `CompositorEventLoop<T>` è owner-thread; `WaylandEventSources` conserva token espliciti e richiede `unregister` esplicito.
- `AureaSession` possiede Seat e registrazioni libseat; il callback Disable accoda l'evento, `dispatch()` aggiorna lo stato e `acknowledge_disable()` resta un'operazione esplicita. Manca il coordinatore di composizione che ordina la quiescenza dei partecipanti.
- `DisplayDeviceRuntime::begin_close` non contabilizza ancora sorgenti Calloop registrate. Un flag locale o un adapter che si limita a rimuovere il token non risolve da solo il collegamento al lifecycle Session.
- `aurea-kms::create_event_source` e `receive_kernel_events` esistono; `DisplayDeviceRuntime::dispatch_kms_event` è già l'ingresso che usa KMS Manager e generazione posseduti da Display.

Aggiornati:
- `docs/architecture/AURORA/21-DESKTOP-COMPOSITION-OWNERSHIP-MAP.md`: corretta anche una descrizione obsoleta del callback Disable e registrato il blocker DRM.
- `docs/architecture/AURORA/29-DISPLAY-DRM-KMS-RESOURCE-OWNERSHIP.md`: definita la rimozione esplicita della registration token sul thread owner e registrato il checkpoint di composizione mancante.

Decisione: non aggiungere dipendenze compositor→Display/KMS né sorgenti Calloop non tracciate finché il composition root non costruisce la singola AureaSession, acquisisce il SessionDevice, crea Display sullo stesso owner thread e registra Display come partecipante solo dopo averne completato il teardown. Prossimo blocco: definire e implementare la composizione Session/Display in modo incrementale, senza introdurre un secondo loop o un manager globale.

Commit:
- `66778c1df10927433bf7ee350900f5671b0e8d3f` — ownership map e fatti Session aggiornati.
- `c53b83302f3524c7ac54c812ac57613738802ac0` — contratto Display/KMS event-source aggiornato.

Nessuna build, test, CI, ISO o verifica hardware eseguita.


### Allineamento del contratto Session con il codice reale — 26 dicembre 2026

Verificati nuovamente `aurea-session/src/session.rs`, il worker del compositor, il desktop factory e i contratti di composizione. È emersa documentazione obsoleta: `17-DESKTOP-COMPOSITION-SESSION-OWNERSHIP.md` descriveva ancora il callback Disable come immediatamente acknowledged. Il sorgente attuale invece accoda `SessionEvent::Pause`; `dispatch()` aggiorna `active=false` e `disable_pending=true`; `acknowledge_disable()` è separata e invocabile dopo la quiescenza. La documentazione è stata corretta per riflettere il codice e non attribuire al callback un comportamento non più presente.

È stato anche aggiornato `28-DESKTOP-COMPOSITION-MODULE-BOUNDARIES.md`: il confine di deferred acknowledgement e il loop owner-thread del compositor sono fondazioni già presenti. Rimangono da implementare il coordinatore di composizione, l'inventario dei partecipanti, gli esiti di quiescenza/close parziale e il dispatch Session sul loop. Il callback dei partecipanti deve avvenire dopo il rilascio del borrow mutabile usato da `AureaSession::dispatch()`, così gli adapter Input possono chiudere i propri dispositivi senza reentrancy della RefCell.

Decisione del prossimo passaggio: realizzare il piccolo modulo di composizione Session sul worker compositor, con proprietà esplicita di AureaSession e registrazione del suo readiness source; definire il coordinator soltanto dopo aver verificato il contratto temporale del backend libseat 0.2.4. Non aggiungere ancora Display come partecipante finché il suo teardown concreto non è completo. La sorgente DRM verrà agganciata successivamente allo stesso loop e allo stesso proprietario.

Commit:
- `441c079b5a3b053c99b1903c959c024aac31fcc4` — contratto Session corretto.
- `6173d3cb6707c7f3761648b37f25f93a574a935c` — sequenza e confini composizione aggiornati.

Nessuna build, test, CI, ISO o verifica hardware eseguita.


### Verifica del contratto Disable libseat 0.2.4 — 26 dicembre 2026

Consultata la documentazione e la sorgente esatta della versione bloccata `libseat 0.2.4` (non una versione generica/latest). Il callback FFI Disable dichiara che l'evento deve essere acknowledged con `libseat_disable_seat` «shortly after receiving»; se il destinatario non risponde in tempo, il provider può revocare forzatamente i device. La documentazione pubblica di `Seat::disable()` specifica che, dopo l'acknowledgement, i device non devono essere usati fino a Enable. `Seat::dispatch(0)` è non bloccante.

La documentazione pubblica non fornisce un numero di millisecondi né un termine portabile indipendente dal backend. Poiché libseat può usare il backend selezionato tramite `LIBSEAT_BACKEND` o scegliere automaticamente il primo disponibile, non è corretto inventare un timeout numerico dal solo pin 0.2.4. La policy ora distingue esplicitamente: un partecipante fallito non è Quiesced; la composizione resta fail-closed; la gestione dell'obbligo di acknowledgement in caso di fallimento richiede una policy d'emergenza specifica per i backend supportati, senza attese indefinite e senza dichiarare teardown riuscito.

Aggiornati:
- `20-SESSION-COORDINATOR-DISPATCH-AND-FAILURE-POLICY.md` — evidenza precisa 0.2.4, limiti del contratto pubblico e policy di fallimento.
- `17-DESKTOP-COMPOSITION-SESSION-OWNERSHIP.md` — stessa evidenza al confine di ownership.

Fonti consultate:
- `https://docs.rs/libseat/0.2.4/src/libseat/ffi_seat_listener.rs.html`
- `https://docs.rs/libseat/0.2.4/libseat/struct.Seat.html`

Commit:
- `5ced851d8e8adf071bf0e30d6b655e843e033783` — coordinatore Disable.
- `41f7608b69af3880e5278e034cce1b21f44aa00f` — ownership Session.

Nessuna build, test, CI, ISO o verifica hardware eseguita.


### Verifica della sorgente Session e del punto d'innesto compositor — 26 dicembre 2026

La rilettura dei sorgenti su `main` ha individuato una primitiva già disponibile e un blocker d'integrazione che impedisce di aggiungere in sicurezza il coordinatore al percorso runtime.

**Primitiva Session già implementata**
- `AureaSession::event_fd()` espone un borrow del descriptor libseat.
- `AureaSession::create_event_source()` duplica il descriptor con `try_clone_to_owned()` e crea `calloop::generic::Generic<OwnedFd>` in modalità READ/Level.
- `AureaSession::dispatch()` esegue `Seat::dispatch(0)`, raccoglie gli eventi accodati dal callback e restituisce le transizioni. Non prende un timeout come argomento.
- `acknowledge_disable()` resta separata e richiede una transizione Disable pendente.
- Il crate Session dipende già da Calloop 0.14.5. Non serve introdurre una seconda API per duplicare il descriptor né una dipendenza nuova per questo passaggio.

**Punto d'innesto compositor non dimostrato**
- `aurea-compositor/src/lib.rs` esporta soltanto `event_loop` e `wayland`.
- `aurea-compositor/src/event_loop.rs` definisce `CompositorEventLoop<T>`, con handle owner-thread e dispatch, ma il repository search non trova un suo costruttore utilizzato nel percorso runtime.
- `aurea-compositor/src/wayland.rs` mostra il modello corretto di registrazione Calloop: descriptor duplicati, token conservati e rimozione esplicita con `unregister`.
- `components/aurea-desktop/src/compositor_factory.rs` importa `aurea_compositor::service::WaylandCompositorFactory`, ma il modulo `service` non è esportato dal `lib.rs` corrente e il percorso `src/service.rs` non esiste. La ricerca del simbolo non ha individuato una definizione concreta nel codice indicizzato.
- Il worker Shell crea il servizio tramite `CompositorFactory::create` e successivamente chiama `CompositorService::run`; non espone direttamente il loop Calloop al composition root Desktop.

**Decisione**
Non creare ancora `SessionEventSources`, il coordinatore o dipendenze Desktop→Session sulla base di un loop non raggiungibile nel percorso effettivo. Il passo necessario è ricostruire e rendere coerente il servizio compositor concreto: deve possedere il singolo `CompositorEventLoop`, consentire al composition root sul worker di registrare sorgenti di dominio sullo stesso loop e garantire il teardown esplicito delle registration token prima del rilascio dei descriptor. La sorgente Session già esistente sarà riutilizzata; il callback dovrà chiamare `dispatch()`, rilasciare ogni borrow Session e solo dopo inoltrare gli eventi al coordinatore.

File riletti:
- `Aurea-Platform/aurea-session/src/session.rs`
- `Aurea-Platform/aurea-session/src/lib.rs`
- `Aurea-Platform/aurea-session/Cargo.toml`
- `Aurea-Platform/aurea-compositor/src/lib.rs`
- `Aurea-Platform/aurea-compositor/src/event_loop.rs`
- `Aurea-Platform/aurea-compositor/src/wayland.rs`
- `Aurea-Platform/aurea-compositor/Cargo.toml`
- `Aurea-Shell/aurea-shell/src/app/compositor_worker.rs`
- `Aurea-Shell/aurea-shell/src/app.rs`
- `components/aurea-desktop/Cargo.toml`
- `components/aurea-desktop/src/compositor_factory.rs`

Nessuna build, test, CI, ISO o verifica hardware eseguita. Questa è una verifica statica dei sorgenti e delle definizioni presenti su `main`.

### Primo servizio runtime Wayland del compositor — 26 dicembre 2026

È stato aggiunto il primo assemblaggio runtime concreto delle primitive già presenti, mantenendo la separazione fra trasporto Wayland e coordinamento del compositor.

**Codice aggiunto**
- `aurea-compositor/src/service/mod.rs` esporta il servizio runtime senza aggiungere un file monolitico.
- `aurea-compositor/src/service/runtime.rs` definisce `WaylandCompositorService`: possiede il singolo `CompositorEventLoop<WaylandCoreState>`, il `WaylandServer<WaylandCoreState>`, lo stato protocollo persistente e i token delle sorgenti.
- `bind(socket_name)` crea il server Wayland, installa il global `wl_compositor` sul display e registra listener/display sul loop owner-thread riutilizzando `WaylandEventSources`.
- `run_until` dispatcha il loop fino alla richiesta di arresto. Le registrazioni vengono rimosse esplicitamente prima del ritorno, anche quando il dispatch restituisce un errore.
- `aurea-compositor/src/lib.rs` esporta il nuovo modulo `service`.
- Il README e la specifica `AUREA-COMPOSITOR-MODULE-BOUNDARIES.md` descrivono il servizio e ne delimitano chiaramente la portata.

**Confini non superati**
Questo servizio è soltanto il primo runtime del trasporto: non implementa ancora il ciclo di vita buffer delle superfici, input/seat, Windowing, renderer, Display/DRM/KMS o composizione Aurea Session. Non sostituisce ancora il vecchio `WaylandCompositorFactory` atteso dal Desktop: quel riferimento e gli altri import legacy nel Desktop restano da migrare in una fase successiva, senza ricreare il vecchio mega-bundle `CompositorCreateInfo`.

**Commit**
- `e31b0648e661e13a3893e19d17e352b9d8803e6d` — modulo service.
- `58ac2a00230d9554519ad88942e0a3e362177726` — runtime service.
- `9f4636de01fad1d7b86c6d18876726b3b50a9847` — stato Wayland persistente fra dispatch.
- `549640872f17b88966e59375ef2f1e3b7e3db81d` — export del modulo.
- `b3beb7f185d65e5642a10f612d06ec03be63eeb1` — README aggiornato.
- `87883563fb0cfe703811b55f97a9b7439d0e39ef` — confine architetturale aggiornato.

Le modifiche sono state pubblicate su `main`. Non sono state eseguite build, test, CI, ISO o prove hardware; la correttezza di compilazione e runtime non è quindi dichiarata. Il prossimo blocco è definire il lifecycle del servizio e il suo contratto di composizione con Aurea Session, prima di collegare Shell o Display.

Aggiornamento statico successivo: `WaylandCompositorService::run_until` rifiuta ora una seconda esecuzione dopo che le sorgenti sono state rimosse, evitando un ciclo apparentemente attivo ma privo di descriptor registrati. Commit `ba9f4525704e8933018b504e02921f3cf601f74d`. Anche questa correzione non è stata compilata né testata.


### Verifica del runtime Wayland e del confine di composizione — 26 dicembre 2026

Riletti su `main` il nuovo `WaylandCompositorService`, il loop Calloop, le sorgenti Wayland, `AureaSession`, il Desktop factory, il worker Shell e i documenti di composizione. La verifica ha confermato che il servizio concreto esiste e possiede server, stato Wayland persistente, loop owner-thread e token delle sorgenti; tuttavia non è ancora raggiunto dal percorso Desktop effettivo.

**Integrazione ancora mancante**
- `components/aurea-desktop/src/compositor_factory.rs` importa `aurea_compositor::service::WaylandCompositorFactory`, ma `aurea-compositor/src/service/mod.rs` esporta soltanto `WaylandCompositorService`.
- Il Desktop importa ancora `aurea_compositor::desktop::{WallpaperAsset, WallpaperFitMode}`, non presenti nell'attuale `aurea-compositor/src/lib.rs`.
- Shell crea il compositor tramite `CompositorFactory::create(CompositorCreateInfo)` e invoca `CompositorService::run`; non possiede un accesso di composizione per aggiungere sorgenti Session/Display al loop concreto.
- `WaylandCompositorService` non dipende da Session (correttamente), ma la sua API pubblica attuale non espone ancora un punto d'innesto controllato per le sorgenti di dominio.

**Conferma Session**
`AureaSession::open()` accoda `SessionEvent::Pause` nel callback Disable; `dispatch()` aggiorna `active=false` e `disable_pending=true`; `acknowledge_disable()` è separata. La precedente descrizione nell'ownership map che attribuiva l'acknowledgement al callback era errata ed è stata corretta. La sorgente `create_event_source()` già disponibile resta quella da riutilizzare.

**Decisione**
Il prossimo blocco è la migrazione minima del confine factory/worker: Desktop deve poter costruire il runtime concreto sul worker esistente e collegare in modo controllato le sorgenti owner-thread allo stesso loop. Non rinominare o ricreare `CompositorCreateInfo` come nuovo mega-bundle; non aggiungere una dipendenza compositor→Session; non introdurre un secondo loop o un secondo Seat. Solo dopo questo confine si potrà comporre AureaSession e il suo coordinatore. Display/DRM/KMS rimane successivo, non ancora un partecipante Session.

**Documentazione aggiornata**
- `21-DESKTOP-COMPOSITION-OWNERSHIP-MAP.md`: corretto il comportamento reale del callback Disable e registrato lo stato effettivo del nuovo runtime.
- `28-DESKTOP-COMPOSITION-MODULE-BOUNDARIES.md`: distinta l'esistenza del runtime dall'accesso di composizione ancora mancante e aggiornata la sequenza d'implementazione.

Nessuna build, test, CI, ISO o verifica hardware eseguita. La verifica è esclusivamente statica; non si dichiara che il nuovo servizio compili o sia già utilizzato dal Desktop.


### Contratto di migrazione del worker compositor — 26 dicembre 2026

Completata la ricostruzione statica del percorso Desktop → Shell → worker → compositor e del tracciamento campo per campo di `CompositorCreateInfo` in `09-SHARED-API-INVENTORY.md`. Il worker crea il compositor sul proprio thread, trasferisce una capability UnixStream separata per l'input method, attende il segnale di avvio Shell e poi esegue `CompositorService::run`. Il nuovo `WaylandCompositorService` possiede invece loop Calloop, server e sorgenti Wayland, ma non implementa i contratti legacy né espone ancora un punto controllato per registrare sorgenti di dominio.

È stata creata `docs/architecture/AURORA/26-COMPOSITOR-WORKER-MIGRATION-CONTRACT.md`, che stabilisce:
- il confine minimo di registrazione/rimozione delle sorgenti owner-thread sul singolo loop;
- il mantenimento della creazione runtime sul worker esistente;
- l'ownership esclusiva AureaSession/Display/Input nei rispettivi domini;
- la capability Input Method separata e non inserita in un nuovo bundle;
- la migrazione progressiva dei campi legacy secondo i proprietari effettivi;
- la rimozione dei contratti legacy solo dopo la scomparsa di tutti i consumer.

Aggiornata anche `28-DESKTOP-COMPOSITION-MODULE-BOUNDARIES.md` con il collegamento e il prossimo confine d'implementazione. Nessun codice runtime è stato cambiato in questo blocco: prima di implementare la registration API occorre verificare esattamente i vincoli generici di Calloop 0.14.5, inclusi callback, token, rimozione e gestione degli errori. Nessuna build, test, CI, ISO o verifica hardware eseguita.


### Registro delle sorgenti Calloop del runtime compositor — 26 dicembre 2026

Implementato il seam owner-thread per registrare sorgenti di dominio sul singolo loop Calloop di `WaylandCompositorService`, senza esporre il raw `LoopHandle`, trasferire token Calloop ai domini o aggiungere dipendenze Session/Display al compositor.

**Struttura modulare**
- `service/source_registry/id.rs`: identità opaca `CompositorSourceId`, locale al runtime.
- `service/source_registry/error.rs`: errori per registry chiuso, esaurimento identità, inserimento fallito e ID sconosciuto.
- `service/source_registry/registry.rs`: manager interno che associa ID opachi ai `RegistrationToken`, registra sorgenti concrete, rimuove singole registrazioni e chiude/rimuove quelle residue.
- `service/source_registry/mod.rs`: confine del modulo ed export dei soli tipi pubblici necessari.

**Runtime**
- `register_source(source, callback)` inserisce una sorgente Calloop sul loop esistente e restituisce `CompositorSourceId`.
- `unregister_source(id)` rimuove la registrazione esatta; ID sconosciuti o già rimossi producono errore.
- `registered_source_count()` espone il numero di sorgenti di dominio ancora registrate.
- `run_until` chiude il registry e rimuove tutte le sorgenti di dominio prima delle sorgenti listener/display Wayland, sia in uscita normale sia in caso di errore di dispatch.
- `Drop` esegue lo stesso ordine di cleanup anche se il servizio viene abbandonato prima di `run_until`.
- Dopo la chiusura non sono ammesse nuove registrazioni.
- Il registry possiede i token Calloop; i domini mantengono ownership e teardown dei propri dispositivi e descriptor. La rimozione di una sorgente non equivale alla chiusura del dispositivo.

**Contratto Calloop 0.14.5**
La API è stata confrontata con la documentazione della versione esatta bloccata dal manifest: `LoopHandle::insert_source` accetta un `EventSource` concreto e una callback, e restituisce un `RegistrationToken` rimuovibile con `remove`. Il valore di ritorno della callback dipende dalla sorgente; `Generic` usa `Result<PostAction, E>` e inoltra l'errore nel risultato del dispatch. Non viene promessa una semantica d'errore universale per ogni `EventSource`.

**Documentazione allineata**
README compositor, `AUREA-COMPOSITOR-MODULE-BOUNDARIES.md`, `AURORA/26-COMPOSITOR-WORKER-MIGRATION-CONTRACT.md` e `AURORA/28-DESKTOP-COMPOSITION-MODULE-BOUNDARIES.md` sono stati aggiornati.

**Commit principali**
- `dda22f342a101828ec854e4dcc591ba267598e1c` — identità sorgente.
- `6c9ead74461a09d6b0bf5bd4f403b9b92e8dc04e` — errori registry.
- `e0a377459c58ec5123f14622f31a32438c568b8d` — manager sorgenti.
- `d05acd09c97fb8a5d4d472829d53a191efbd3ee4` — modulo registry.
- `03692a420fe925f02adee767c3ece26da13f362b` — integrazione runtime e cleanup.
- `f7c59de2cc5dbe20afa2f1b75ab5e469fc39063c` — export API.
- `a17d7967c3146a43c170e0aee0420e3eec9e1d00` — README.
- `76cfb0fdc3e8a6e4f1acda4cdddee0bac7593cde` — confine compositor.
- `e49e3a0fff95a746d36fbcf71b7a19946850692b` — contratto worker.
- `e90330ade776f3db7320cb4f3554da7621b3ef2d` — confini composizione.

**Stato:** codice e documentazione pubblicati su `main`; rilettura statica e confronto con la documentazione Calloop 0.14.5 effettuati. Nessuna build, test, CI, ISO o prova hardware eseguita; la compilazione non è dichiarata.

**Prossimo blocco:** migrare il lifecycle del worker Shell affinché costruisca il runtime concreto sul proprio thread e consenta alla composizione Desktop di eseguire il setup owner-thread prima della readiness, senza ricreare `CompositorCreateInfo` come nuovo mega-bundle e senza spostare Session/Display nel compositor.


### Estensione del controllo sorgenti durante il dispatch — 26 dicembre 2026

La prima forma del registry consentiva la registrazione e la rimozione attraverso metodi mutabili del servizio, ma non offriva a un callback già in esecuzione un modo per rimuovere un'altra sorgente durante il dispatch. Questo sarebbe stato insufficiente per la futura quiescenza Session dei partecipanti.

È stato quindi aggiunto `CompositorSourceControl<State>`, capability clonabile e owner-thread:
- contiene un handle Calloop non trasferibile tra thread e un riferimento condiviso al solo stato del registry;
- non espone il raw `LoopHandle` né i `RegistrationToken`;
- permette a un callback di registrare o rimuovere esplicitamente un'altra sorgente mentre il loop è in dispatch;
- usa borrow controllati e restituisce `BorrowConflict` invece di provocare panic per un accesso reentrante;
- resta chiuso dopo lo shutdown del runtime; le copie trattenute dai callback non possono riaprire il registry.

`CompositorEventLoop::handle` espone internamente il lifetime statico già posseduto dall'EventLoop per permettere alla capability di conservare il riferimento owner-thread. La capability resta !Send/!Sync per le proprietà del LoopHandle e non costituisce un canale cross-thread.

File e commit aggiuntivi:
- `aurea-compositor/src/event_loop.rs` — `86147bff2fbe251ad743cbe1c4e897103b963ac6`.
- `service/source_registry/registry.rs` — `07d3104fc94c667cc732ae05f53b0000a08f6e30`.
- `service/source_registry/error.rs` — `47ce76ce6ee3a774ceb1deaef54d9cf5d41b5e71`.
- `service/source_registry/mod.rs` — `c74e01ec593605b95952456fc573b2493666da1b`.
- `service/runtime.rs` — `b31f7e6a592d950d71caa8344426333637840a4e`.
- `service/mod.rs` — `dd933ca074e9ffd021ad8ce1a755ce0d8b556fb0`.
- `service/source_registry/registry.rs` — rimozione accessor non usato, commit `489eed3e08754dad9890b57c5811d83959ce6efe`.
- README — `2214874d273ebd69e5eae0c5cbdbb2bf0feaa0ab`.
- confine compositor — `58535da0f7e954eacf40bb8368885e0688a7ab7e`.
- contratto worker — `597e358ded1df927640c912a39d83d437b0fa3e8`.
- confini composizione — `54b5b8b9a833b969e3e0803872da30b8f9d4855b`.

Nessuna build o test è stata eseguita. La capability è stata aggiunta per rendere possibile la futura rimozione owner-thread dei partecipanti durante gli eventi Session; il collegamento al coordinatore e la verifica integrata restano nel blocco successivo.


### Refactoring del nucleo lifecycle del worker compositor — 26 dicembre 2026

Il worker Shell è stato separato dal contratto concreto di creazione del compositor. Il thread runner ora riceve un entry point runtime-independent, mentre il codice legacy resta confinato nell'adapter di chiamata finché i 19 campi di `CompositorCreateInfo` non saranno migrati ai rispettivi owner.

**Nuovo contesto di lifecycle**
- `Aurea-Shell/aurea-shell/src/app/worker_context.rs` introduce `CompositorWorkerContext`, che contiene esclusivamente sincronizzazione del lifecycle: readiness, trasferimento one-shot opzionale della connessione privata input-method, start gate e osservazione shutdown.
- Il contesto non contiene controller di dominio, manager o opzioni di costruzione del compositor.
- La capability privata viene trasferita prima della readiness, mantenendo l'ordine del precedente handshake.
- Se il canale trusted o il canale readiness è chiuso, il worker restituisce un errore esplicito.
- Un start gate disconnesso indica cancellazione dello startup e impedisce l'ingresso nel dispatch.

**Worker runner**
- `app/compositor_worker.rs` non dipende più da `CompositorFactory`, `CompositorCreateInfo` o `CompositorService`.
- Accetta un entry closure `FnOnce(CompositorWorkerContext)` trasferibile al thread.
- Il runner costruisce il contesto sul worker thread, racchiude l'intero entry point in `catch_unwind` e pubblica sempre `ShellEvent::ShutdownRequested` dopo ogni ritorno o panic.
- I panic vengono propagati al joiner dopo la pubblicazione dello shutdown, così il chiamante mantiene la responsabilità di join e la conversione in `ShellError`.

**Integrazione attuale**
- `app.rs` adatta ancora il percorso legacy: crea il servizio attraverso il factory esistente, trasferisce la connessione privata, segnala readiness, attende il via di Shell e avvia il servizio.
- Il bundle legacy non è stato rinominato né duplicato. Resta esplicitamente temporaneo fino alla migrazione dei contratti di dominio.
- Non è ancora stato esposto un entry point pubblico Desktop-facing per fornire direttamente il runtime nativo. Non si dichiara completata la migrazione della composizione Desktop.
- Il percorso trusted input-method resta preservato; non è stata rimossa alcuna funzionalità con un placeholder.

**Commit**
- `b64d1866d4d4376198b02cf71fbaeb290e97d57b` — contesto lifecycle.
- `9b53e783e32bf01c70395574cb79744301d4adf1` — runner runtime-independent.
- `a440e08d08a03200ef7fb93ad05550d56ed56fd0` — integrazione adapter in Shell.
- `f35470ed763bbbbe9d415ec155945769f4df8399` — start gate rispetta una richiesta shutdown già arrivata.
- `efa6a68f8ed3ef32d583c6218323c4b39e469d0a` — contratto worker aggiornato.
- `2210f5d9230668da3943218bad090c4aebe13e83` — confini composizione aggiornati.
- `40209b9d059b29da1ceae9e4a43609f78f322060` — checkpoint composizione riallineato.
- `6448cac574f7fe6f2e2ba634fda939728fa9cecc` — formattazione import worker.
- `ecbb4d0403a3a83c266ffdedfa566f75414d99ad` — sorgente lifecycle aggiunta alle evidenze.

**Stato:** codice e documentazione pubblicati su `main`; nessuna build, test, CI, ISO o verifica hardware eseguita. La compilazione non è dichiarata. Il blocco worker lifecycle core è implementato, ma la migrazione complessiva Desktop→worker resta aperta.

**Prossimo passaggio:** definire ed esporre il confine pubblico Shell/Desktop per fornire l'entry closure concreta e migrare il trusted input-method fuori dal vecchio `CompositorService` senza interrompere il suo canale autenticato. Solo dopo si potrà ritirare il factory legacy e collegare il runtime nativo al Desktop.


### Contratto endpoint Wayland privato per input method fidato — 26 dicembre 2026

L'audit del percorso input method ha individuato un blocco concreto alla migrazione Desktop→worker: il client Shell esiste, ma il nuovo server Wayland nativo non implementa ancora i global richiesti dal client.

**Fatti verificati**
- `Aurea-Shell/aurea-shell/src/input_method.rs` crea una connessione Wayland direttamente dalla `UnixStream` ricevuta e non usa `WAYLAND_DISPLAY`.
- Il client cerca un global `wl_seat`, si lega a `zwp_input_method_manager_v2` e crea l'oggetto input method.
- Il client attende il roundtrip iniziale prima di segnalare la propria readiness; gestisce Active, Inactive e Unavailable e chiude/join il proprio worker in Drop.
- `aurea-wayland/src/core.rs` implementa attualmente solo lo scaffold `wl_compositor`, `wl_surface` e `wl_region`. Non esiste un server-side `wl_seat` o `zwp_input_method_manager_v2` nel core attuale.
- `aurea-wayland/Cargo.toml` non dichiara `wayland-protocols-misc`.
- Quindi il vecchio trasferimento UnixStream non può essere semplicemente collegato al nuovo runtime senza prima implementare il lato server e le relative semantiche di focus/attivazione.

**Contratto scritto**
- Nuovo documento `docs/architecture/AUREA-WAYLAND-TRUSTED-INPUT-METHOD-ENDPOINT.md`.
- Definiti ownership separata tra Wayland transport, Input/Seat, Text Input, Shell client e Desktop composition.
- Definiti invarianti di sicurezza: capability one-shot, nessun fallback sul socket pubblico, nessuna autorizzazione basata soltanto sul nome del socket, cleanup su rollback/shutdown e nessun log di testo sensibile.
- Definita la sequenza di lifecycle e i prerequisiti protocollo: `wl_seat`, `zwp_input_method_manager_v2`, `zwp_text_input_manager_v3`, focus generation e attivazione.
- Le decisioni sul socket privato e sulla distribuzione dei proprietari protocollo restano aperte fino all'ispezione dell'XML pinned e delle API server generate. Non è stato creato alcun global fittizio né una connessione vuota.

**Documenti collegati**
- `docs/architecture/AURORA/26-COMPOSITOR-WORKER-MIGRATION-CONTRACT.md` aggiornato con il blocker.
- `docs/architecture/AURORA/28-DESKTOP-COMPOSITION-MODULE-BOUNDARIES.md` aggiornato per impedire che il runtime Desktop-facing venga esposto prima della definizione del capability endpoint.

**Commit**
- `d16428cc34603775c0a0c3df8dd9e3d9838df89e` — contratto endpoint privato.
- `cff13b5c51f18bbb6f5d1470f8bbfa5d9e2ad120` — blocker nel contratto worker.
- `d6571b8bcf18beb388d2915dde648b2aaaacaef4` — checkpoint composizione aggiornato.

**Stato:** documentazione e audit statico pubblicati su `main`. Nessun codice protocollo server è stato aggiunto perché mancano ancora l'ownership approvata di Seat/Text Input e la verifica delle API generate. Nessuna build, test, CI, ISO o verifica hardware eseguita.

**Prossimo passaggio:** esaminare le versioni XML e le API server effettivamente pin-nate nel workspace per `wl_seat`, `zwp_text_input_manager_v3` e `zwp_input_method_manager_v2`; quindi assegnare i proprietari dei protocolli prima di scrivere il server.


### Verifica API Wayland pinned e scelta del canale capability privato — 26 dicembre 2026

La ricerca sulle API effettivamente pin-nate ha ristretto la soluzione del canale input method fidato, evitando un secondo socket Wayland o un secondo event loop.

**API verificate nelle versioni del workspace**
- `wayland-server 0.31.14`: `DisplayHandle::insert_client(UnixStream, Arc<dyn ClientData>)) inserisce un client direttamente nel display esistente e associa dati client tipizzati.
- `wayland-server 0.31.14`: `GlobalDispatch::can_view(Client, global_data)` controlla se un global viene annunciato al client; se restituisce false, il client non può vederlo né bindarlo.
- `Client::get_data::<T>()` permette di verificare il tipo dei dati associati al client; `ClientData` offre callback di lifecycle predefinite.
- `wayland-protocols-misc 0.3.12` contiene le API server per `zwp_input_method_v2` con feature `server`.
- `wayland-protocols 0.32.13` contiene le API server `wp::text_input::zv3` con feature `server` e `unstable`.
- `wl_seat` appartiene al protocollo core fornito da `wayland-server`.

**Direzione preferita**
- Creare `UnixStream::pair()` sul compositor owner thread.
- Inserire l'estremità server nel display Wayland esistente con `DisplayHandle::insert_client` e un marker interno dedicato che implementa `ClientData`.
- Consegnare soltanto l'altra estremità a Shell tramite la capability one-shot.
- Limitare l'annuncio di `zwp_input_method_manager_v2` usando `GlobalDispatch::can_view` e il marker interno.
- I client normali continuano a ricevere i normali dati client e non possono vedere o bindare il global privilegiato.
- Nessun secondo display, socket filesystem o event loop.

Il marker è creato soltanto dal percorso interno di provisioning, mai da dati protocollo del client. Non si usa PID/UID come sostituto della capability. Il global `wl_seat` può restare pubblico; il manager input method è il global privilegiato.

**Nota di completezza:** il manager v2 da solo non completa il flusso di testo. Il server dovrà anche implementare text-input-v3, focus e attivazione coerenti con il Seat e il Windowing. Shell può creare il proprio oggetto input-method in stato inizialmente inattivo; l'attivazione deve avvenire solo per un text input valido e focalizzato.

**Commit**
- `e965f4edaa7ca057446c082b73313cd642959cdb` — design client privato aggiornato con API pinned.
- `10c012593a2d6d16cda32b1ebb5c0550e1a16cdf` — contratto endpoint aggiornato.
- `01e01f9f90f58f9aecd7ce2a3de0bd6187f30740` — contratto worker aggiornato.

Le API sono state consultate nelle documentazioni versionate di `wayland-server 0.31.14`, `wayland-protocols-misc 0.3.12` e `wayland-protocols 0.32.13`. Il codice non è ancora stato implementato né compilato. Nessun test/CI/ISO/hardware test eseguito.

**Prossimo passaggio:** ricontrollare nel repository la ownership attuale di Seat/Input/Windowing e poi implementare il marker client privato, il filtro del global e la registrazione del client sul display esistente in moduli piccoli. Il server input-method e text-input verrà collegato solo quando il proprietario di focus/attivazione sarà esplicito.


### Ownership Seat, Input, Windowing e Wayland — 26 dicembre 2026

L'ispezione dei crate ha chiarito i proprietari già presenti e impedisce di introdurre un secondo Seat manager generico:

- `aurea-input::KeyboardSeatState` aggrega le pressioni dei dispositivi tastiera fisici in uno stato logico unico; non possiede oggetti protocollo Wayland e non è il server `wl_seat`.
- `aurea-input-linux` possiede il contesto libinput, discovery, eventi Linux e accesso ai device mediato da `AureaSession`.
- `aurea-windowing::WindowingService` possiede identità finestre, stacking e focus policy; non dipende dal server Wayland o dal backend Linux Input.
- `aurea-wayland` è il confine corretto per global `wl_seat`, risorse text-input e traduzione eventi protocollo, consumando stato logico Input e decisioni focus Windowing attraverso contratti stretti.

Il documento `AUREA-WAYLAND-TRUSTED-INPUT-METHOD-ENDPOINT.md` è stato aggiornato con questa mappa di ownership. Commit `6fe1a888dd45d6a48d09feff48ef23394f1241ad`.

**Stato:** audit statico dei sorgenti e documentazione su `main`; nessuna API di dominio duplicata e nessun protocollo fittizio introdotto. Nessuna build, test, CI, ISO o verifica hardware.


### Identità esplicita dei client Wayland — 26 dicembre 2026

Primo intervento di codice sul confine server, senza introdurre ancora il canale privilegiato:

- Aggiunto `Aurea-Platform/aurea-wayland/src/client_access.rs` con il tipo `PublicClientData`, che implementa il trait `wayland_server::backend::ClientData` della versione pinned.
- `WaylandServer::accept_pending` assegna ora questo marker tipizzato ai client accettati dal socket pubblico, al posto del precedente `Arc<()> `.
- Registrato il modulo nel crate `aurea-wayland`.
- Aggiornato il contratto tecnico per distinguere il primo slice implementato dai passaggi ancora da realizzare.

Il marker privato e il provisioning `UnixStream::pair()` non sono stati aggiunti: non si espone una capability prima che il server possieda il global input-method e possa rispettarne le regole di visibilità, attivazione e teardown.

**Commit codice**
- `c46b37f2c300dfb49886adee3e33ca66f72d47ac` — marker iniziale client access.
- `13de9bbc80419f0be211f8a30f45eba52bf7f234` — assegnazione marker ai client pubblici.
- `9296b4434b835a6b1a7f412fc6c5a9b7de8e1322` — registrazione modulo.
- `bf7b801e45aeeec93746d9af3870f79782ce19de` — riduzione del modulo alla superficie effettivamente usata.

**Stato:** modifiche sorgente e documentazione pubblicate su `main`. Nessuna build, test, CI, ISO o verifica hardware eseguita.


### Pubblicazione del global wl_seat — 26 dicembre 2026

Aggiunto il primo oggetto Seat del protocollo core nel server Wayland nativo:

- Nuovo modulo `Aurea-Platform/aurea-wayland/src/seat/` per costanti, dati risorsa e stato di pubblicazione.
- `WaylandCoreState` crea il global `wl_seat` una sola volta sul display esistente.
- Nome stabile iniziale: `aurea-seat-0`.
- Versione pubblicata: 5, che comprende il request `release`; non vengono annunciate versioni con estensioni non implementate.
- Il global annuncia intenzionalmente capability vuote. Richieste premature di pointer, keyboard o touch ricevono l'errore protocollo `missing_capability`.

La scelta evita di dichiarare tastiera o puntatore funzionanti prima che esistano i rispettivi percorsi evento, keymap, focus e lifecycle risorse. `KeyboardSeatState` da solo non costituisce ancora un'implementazione server `wl_keyboard`.

**Commit codice**
- `b7275a005954023b8b4b674c695bb93f34da0374` — primo modulo Seat.
- `b37708917ccac6554d3f1ce605be3a18b9df9e36` — stato Seat separato.
- `996ec95827216612c5cd1dc7489f01f6725e6c8c` — prima composizione del global.
- `2b0d36f000208b2f7dd0cc1f2c6d23d299afb021` — modulo esposto nel crate.
- `13b8b8807b5a5dd4c638bd0118443d89b3da8a84` — stato Seat ridotto ai dati effettivamente posseduti.
- `c5f453840df9e7ef805cb6782abb66a084d8f10b` — dispatch del global direttamente sullo stato core del Display.

**Prossimo vincolo tecnico:** completare il contratto semantico tastiera e la traduzione Input → Wayland; solo allora si potranno annunciare capability keyboard e creare risorse `wl_keyboard` con keymap, focus, serial e stato coerenti. La stessa regola vale per pointer e touch.

Nessuna build, test, CI, ISO o verifica hardware eseguita.


### Consolidamento dispatch wl_seat — 26 dicembre 2026

Durante la ripresa del blocco tastiera è stata rilevata una duplicazione introdotta nella composizione precedente: `WaylandCoreState` conteneva due implementazioni concorrenti di `GlobalDispatch<WlSeat, ()>` e due di `Dispatch<WlSeat, SeatObjectData>`. La duplicazione è stata rimossa mantenendo una sola implementazione diretta sullo stato core del display. Il modulo `seat/` resta dedicato ai dati e alle costanti, senza un secondo proprietario del dispatch.

La revisione statica ha inoltre confermato che:
- `KeyboardSeatState` continua ad aggregare codici evdev opachi per dispositivo;
- il contratto condiviso `KeyboardEvent` esiste, ma non è ancora popolato dal normalizzatore Linux;
- il backend XKB espone attualmente un risultato con keysym, testo e modificatori effettivi, non ancora l'intero snapshot semantico richiesto;
- non è presente una tabella verificata evdev → HID Usage nel percorso corrente.

Non si introduce quindi una conversione approssimativa né si abilita la capability keyboard. Il prossimo sotto-blocco deve realizzare la mappatura fisica verificabile e la conversione XKB → contratto semantico, senza reinterpretare il vecchio `InputEvent::KeyboardKey`.

Commit: `0a542a9f4762339403958ab51fde6c982a6d7dba`.

Nessuna build, test o validazione eseguita.


---

## Integrazione dei servizi nativi — 26 dicembre 2026

È stata avviata la ricomposizione dei servizi AureaOS esistenti, con priorità alla conservazione delle implementazioni valide e alla rimozione dei residui contrattuali del vecchio compositor.

- Corretto il confine di visibilità di `SeatProtocolState`: lo stato di pubblicazione del global `wl_seat` resta privato al modulo Seat; `core.rs` usa ora i metodi circoscritti `is_global_created()` e `mark_global_created()`.
- Creato `docs/architecture/AURORA/29-SERVICE-INTEGRATION-MATRIX.md`, con ownership verificata, collegamenti esistenti, gap reali e sequenza d'integrazione per Wayland, Session, Display, Input, Windowing, Media, Clipboard, Notifications, OSD e Capture.
- Confermato tramite ricerca delle sorgenti che non risultano riferimenti residui denominati Smithay/`smithay`. Il lavoro necessario non è reintrodurre un backend legacy: è collegare il runtime Wayland nativo ai servizi AureaOS e ritirare progressivamente i contratti compositore transitori.
- Confermato che `AuroraRuntime` richiede servizi `Send + Sync` con lifecycle sincrono: non deve possedere né trasferire `AureaSession`, che resta vincolata al thread proprietario.
- Confermato che il global `wl_seat` nativo continua intenzionalmente a pubblicare capacità vuote. Nessuna tastiera, mouse, touch o tablet viene dichiarata disponibile prima del collegamento reale dei rispettivi eventi e risorse Wayland.

**Stato:** integrazione complessiva non completata. Nessuna build, test, CI, ISO o prova hardware eseguita. Il prossimo blocco è la composizione owner-thread di Wayland + Aurea Session + Display/Input event sources, senza spostare ownership o creare un bus globale.


### Audit dei collegamenti Session, Input e Display — 26 dicembre 2026

È stato ristretto il prossimo passaggio di composizione owner-thread verificando le implementazioni effettive dei tre domini.

**Input — implementazione già presente, da riutilizzare**
- `LinuxInputBackend` è già un Calloop EventSource e conserva il token della propria registrazione.
- Il suo `shutdown()` rifiuta il teardown finché la sorgente è registrata; dopo l'unregister distrugge il contesto libinput e richiede a `AureaSessionInputAccess` di completare la chiusura dei device.
- `AureaSessionInputAccess` già condivide la singola Session tramite `Rc<RefCell<AureaSession>>`, conserva i token `SessionDevice` distinti dai descrittori duplicati di libinput e gestisce le chiusure differite senza riutilizzare chiavi raw-FD potenzialmente riciclate.
- Non va creato un secondo adapter Session/Input.

**Display/KMS — ownership già presente**
- `DisplayDeviceRuntime` possiede identità, generazioni KMS, output, transizioni e guard framebuffer.
- Il suo `begin_close()` impedisce la chiusura se rimangono output, flip pendenti, transizioni, retirement o framebuffer guard.
- `aurea-kms::create_event_source` crea una sorgente Calloop da un duplicato del descrittore DRM; la lettura avviene solo dopo readiness, mentre l'evento decodificato viene consegnato a `DisplayDeviceRuntime::dispatch_kms_event`.
- Il duplicato per readiness non sostituisce la registrazione originale di Aurea Session.

**Sequenza di composizione precisata**
1. Creare una sola AureaSession sul thread proprietario del loop Wayland/Calloop.
2. Registrare la sorgente libseat sullo stesso loop e dispatchare Session senza mantenere il borrow mutabile durante i callback dei partecipanti.
3. Costruire Input e Display contro la stessa autorità Session e registrare le loro EventSource attraverso il SourceControl già esistente.
4. Su Disable, fermare l'ammissione, rimuovere le sorgenti Input/DRM, completare il teardown libinput e il retirement Display/KMS, chiudere i duplicati e poi le registrazioni originali Session.
5. Chiamare `acknowledge_disable()` solo dopo esiti espliciti di quiescenza per tutti i partecipanti obbligatori.
6. Su Enable ricreare descriptor, sorgenti e generazioni: nessun riuso di risorse della sessione precedente.

**Bloccanti rimasti prima di scrivere il coordinator**
- Il manifest Desktop non dipende ancora da `aurea-session` e `aurea-display` e non costruisce la composizione nativa.
- Va ancora tracciato il percorso reale con cui l'adapter DRM/Linux riceve e incapsula il descrittore SessionDevice; non va inventato un wrapper.
- Il tipo concreto del coordinator e il contratto dei risultati devono derivare dalle procedure reali di teardown; nessun trait generico o timeout numerico prematuro.
- Registrare libinput non basta per abilitare capability Wayland: normalizzazione e routing Input→Seat restano un passaggio separato.

Documento aggiornato: `docs/architecture/AURORA/29-SERVICE-INTEGRATION-MATRIX.md`.
Commit matrice: `23a7d9f6533dae4d7e00eaecc0d7d777bce4627a`.

**Stato:** audit statico e documentazione pubblicati. Nessun codice di dominio modificato; nessuna build, test, CI, ISO o prova hardware eseguita.


### Ponte concreto SessionDevice → DRM/KMS — 26 dicembre 2026

È stato implementato il collegamento di tipo necessario per usare il descrittore acquisito da Aurea Session con i servizi DRM/KMS già esistenti, senza introdurre un nuovo opener o un adapter parallelo.

**Modifiche pubblicate**
- aurea-session::SessionDevice implementa std::os::fd::AsFd. L'implementazione espone soltanto un borrow; non trasferisce il token né duplica il descrittore.
- Il token può essere passato direttamente a aurea-kms::LinuxDrmDevice<SessionDevice>. Il wrapper DRM conserva il token per tutta la generazione del device e into_descriptor() restituisce lo stesso token per la chiusura finale con AureaSession::close_device().
- aurea-drm::DrmDeviceIdentity::from_fd ricava il device number dai metadati del descrittore già aperto, usando un duplicato temporaneo. La verifica non si affida soltanto al percorso /dev/dri scoperto in precedenza.
- GbmDeviceManager::register accetta ora un riferimento generico AsFd, mantenendo la propria duplicazione e ownership GBM. Non apre nodi DRM.
- La sorgente readiness KMS già accetta AsFd: può quindi essere creata dal wrapper DRM session-backed senza conversioni aggiuntive.

**Sequenza prevista nel composition root**
1. Risolvere il nodo DRM dall'inventario.
2. Aprirlo esclusivamente attraverso la singola AureaSession.
3. Ricavare l'identità dal descrittore aperto e confrontarla con quella scoperta.
4. Incapsulare il token originale in LinuxDrmDevice<SessionDevice> e attivare Display solo dopo la corrispondenza.
5. Creare GBM e KMS readiness da viste borrowed del device.
6. In teardown rimuovere prima la sorgente KMS, poi rilasciare GBM/framebuffer/rendering; recuperare infine il token originale e chiuderlo tramite AureaSession.

**Commit codice**
- 999a90b50e0fe3b8ac0d9ff72de12afe1e524af7 — prima aggiunta AsFd (intermedia, corretta nel commit successivo).
- 2168b8eb464bb29dc8480d1c8d10961f649967eb — implementazione AsFd posizionata correttamente fuori dall'impl inerente.
- 9ea64e2cca519aaee1bc038977ffd7a4f2d7f67a — GBM accetta descrittori borrowed AsFd.
- a868708d1cf09711427de3edfbf7d526fab792fe — identità DRM ricavabile dal descrittore aperto.

Documento architetturale aggiornato: docs/architecture/AURORA/29-SERVICE-INTEGRATION-MATRIX.md.
Commit documento: c90c7f2923852ba05f7d56ecc4af2dff542b79cc.

**Stato:** ponte di ownership e identità implementato a livello API. Il composition root Desktop, la registrazione KMS sul loop, il coordinatore Disable e la quiescenza dei partecipanti restano da realizzare. Nessuna build, test, CI, ISO o prova hardware eseguita.

### Ricognizione Terminale, Clipboard, OSD e notifiche — 26 dicembre 2026

È stata eseguita una ricognizione dei sorgenti reali su main, distinguendo le implementazioni già presenti dai collegamenti mancanti nel runtime Wayland nativo.

**Terminale**
- Confermata la separazione fra core PTY, VT, screen/scrollback, runtime, application controller e host Wayland.
- L'host Terminale usa aurea-wayland-clipboard, adapter client condiviso, senza creare un provider o una cronologia propri.
- Restano da integrare menu Shell, provider di aspetto/notifiche nativi e verifica in una sessione AureaOS reale.

**Clipboard**
- Shell crea un solo ClipboardService per sessione, collega la cronologia e avvia ClipboardIpcSession con resolver autenticato e permission-consent adapter.
- CompositorCreateInfo trasporta ancora il provider fidato come campo transitorio; non è stata trovata una lettura di quel provider nel nuovo compositor nativo.
- aurea-wayland-clipboard implementa il lato client standard; Terminale è il primo host integrato.
- WaylandCoreState non implementa ancora wl_data_device_manager, wl_data_device, wl_data_source, wl_data_offer o la selezione. Il percorso standard di copia/incolla del Terminale necessita quindi del server nativo completo.
- Gli hook di cattura cronologia esistono nel provider, ma non è stato trovato un callback Wayland nativo che chiami record_native_text.

**OSD e notifiche**
- Shell crea NotificationManager, endpoint D-Bus, ToastSink, centro notifiche, impostazioni, Quick Settings e servizi per tasti hardware/slider.
- Il canale interazioni espone i controller OSD e toast.
- aurea-panel-raster contiene i builder di disegno.
- Il runtime Wayland nativo attuale non consuma ancora questi snapshot e non presenta le relative superfici. La grafica è quindi supportata da controller e raster, ma non è ancora integrata end-to-end nel compositor nativo.
- Il Terminale usa attualmente un provider freedesktop per le notifiche; il provider host collegato ad AureaOS resta un punto aperto.

**Prossimo confine**
Completato il blocco Session/Display/Input, il percorso successivo sarà implementare il server data-device nativo e collegarlo al provider Clipboard esistente, senza modificare il percorso standard client né creare una seconda autorità. In seguito si collegheranno OSD, toast e centro notifiche a superfici Shell native usando i controller e i raster builder esistenti.

Documento aggiornato: docs/architecture/AURORA/29-SERVICE-INTEGRATION-MATRIX.md.
### Correzione della documentazione Clipboard e notifiche — 26 dicembre 2026

Riallineati i documenti ai sorgenti correnti, eliminando affermazioni rimaste dal precedente backend compositor:
- La guida Clipboard non dichiara più attivo un SelectionHandler legacy: il server data-device non è ancora presente nel nuovo runtime Wayland.
- La guida Clipboard distingue il listener IPC, effettivamente avviato dalla Shell tramite ClipboardIpcSession, dal percorso di selezione Wayland nativo ancora da implementare.
- Le guide notifiche in italiano e inglese distinguono il servizio e i controller Shell già collegati dalla presentazione su superfici Wayland native ancora mancante.
- La matrice AURORA 29 ora registra separatamente Clipboard IPC, adapter client, server data-device, NotificationManager, OSD e rendering delle superfici.

Commit documentazione:
- 75f916886fb3bb0eca0f78d233a493475e718a06 — matrice di integrazione.
- 35e20bdd40ebadb246067617eca7504b2b94c8e6 — diario ricognizione.
- dfadcbb3de92c8c38588aea267f6dce2a8cf7e7f — correzione architettura Clipboard.
- f109d74c415ff0becfb55e1180f3d65458e4ac09 — rimozione del paragrafo Clipboard obsoleto.
- 6d461c45a2be66e9692a043b3402af8d5a6afa61 — stato notifiche inglese.
- af87d8a78d31778f3fefc2c5166a79f109d2bf29 — stato notifiche italiano.

Nessun codice Rust modificato e nessuna build, test, CI, ISO o verifica hardware eseguita.

### Chiusura del rischio API SessionDevice — 26 dicembre 2026

Rimosso `SessionDevice::into_fd()`: consumava il token restituendo solo `OwnedFd` e rendeva impossibile al chiamante restituire la registrazione a `AureaSession::close_device()`. Non esistevano call site nel repository.

Restano i percorsi espliciti:
- `AsFd`/`as_fd()` per accesso borrowed;
- `try_clone_fd()` per un duplicato posseduto senza consumare il token;
- `LinuxDrmDevice::into_descriptor()` per recuperare il token originale durante il teardown coordinato.

Aggiornati i contratti Session in italiano e inglese. Nessuna nuova astrazione o wrapper introdotto.

Commit:
- `a276d5cb046ee5f6f5c11f15533655c7b12c119b` — rimozione API pericolosa.
- `3aaab578c9a03264bd6ac7af4c14c51c47d11ae8` — contratto italiano.
- `cd8ec9b2c8f517e80980f7858f84f93ae4d00e7e` — contratto inglese.

**Stato:** rischio di perdita del token eliminato dall'API pubblica. Il composition root Session/Display/Input resta il lavoro successivo. Nessuna build, test, CI, ISO o prova hardware eseguita.
