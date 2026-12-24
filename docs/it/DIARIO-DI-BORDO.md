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
