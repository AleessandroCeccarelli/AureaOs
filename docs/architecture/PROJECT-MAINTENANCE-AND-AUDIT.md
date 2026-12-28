<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# AureaOS — Libro di manutenzione, inventario e revisione tecnica

**Edizione:** 0.1 — snapshot storico della prima ricognizione strutturale  
**Data:** 25 novembre 2026  
**Ramo esaminato nello snapshot:** `main`  
**Commit esaminato:** `238db4d9b14b9b55e48219c6a44b896543d3f9c9`  
**Scopo:** documento operativo per riprendere il progetto in sessioni future senza perdere decisioni, dipendenze, stato reale, problemi e procedure di verifica.

> Questo documento è un riferimento operativo, non un diario cronologico. Distingue fatti verificati, deduzioni da confermare e attività non ancora eseguite. Le sezioni marcate **DA COMPLETARE** non devono essere considerate certificate.

---

## 1. Regole operative non negoziabili

1. **Fedora Linux 45 amd64 è la base del prodotto e la piattaforma di destinazione.** Fedora è anche l'ambiente di sviluppo e build di riferimento.
2. **Wayland nativo, legacy compositor backend GLES2/EGL, GBM e DRM/KMS.** È l'unico percorso grafico e di presentazione previsto per Roma 1.0. Nessun fallback Pixman/software, Vulkan, X11 o XWayland.
3. Non introdurre dipendenze senza controllare disponibilità, versione, licenza, ABI, pacchetti Fedora Linux 45 e comportamento in runtime.
4. Un modulo presente non equivale a una funzione completa. Tracciare sempre il percorso: configurazione → avvio → API → servizio → evento → UI → persistenza → test.
5. **Modularità:** un file deve avere una responsabilità chiara. Evitare file monolitici; obiettivo ordinario sotto 400 righe. I file più grandi richiedono motivazione e piano di suddivisione.
6. Non eseguire build locali, `cargo fmt` o test sul Fedora dell'utente a ogni modifica. Accumulare modifiche e fare una verifica raggruppata quando l'utente torna al computer. CI GitHub può essere usata per verifiche mirate.
7. La build ISO è ora la priorità di consegna concordata. Non dichiarare una ISO valida senza completare build KIWI, validazione strutturale e boot reale sul Lenovo.
8. Non dichiarare verificato hardware, DRM/KMS fisico, sessione grafica completa o boot solo perché una build CI è verde.
9. Non copiare codice MAME. Il codice AureaOS deve rimanere originale e rispettare GPL-3.0-or-later e le licenze delle dipendenze.
10. **`main` è l'unico ramo di lavoro del progetto.** Non creare, usare o mantenere branch feature, temporanei, di sviluppo, release o hotfix. Tutte le modifiche al codice, alla documentazione e alla configurazione si eseguono direttamente su `main`.
11. **Prima di iniziare qualsiasi modifica, verificare il ramo corrente.** Se non è `main`, interrompere il lavoro e segnalare la condizione; non cambiare ramo, non fare merge e non usare cherry-pick come scorciatoia.
12. Mantenere i commit piccoli, coerenti e riferiti a un blocco funzionale riconoscibile. Prima di ogni build o validazione, identificare il commit esatto di `main` da cui si parte.

## Procedura operativa su main

1. Verificare che il ramo corrente sia esattamente `main`.
2. Ispezionare lo stato Git e identificare eventuali modifiche preesistenti; non sovrascrivere o scartare lavoro non correlato.
3. Implementare direttamente su `main`, mantenendo moduli e responsabilità separati.
4. Aggiornare insieme al codice i riferimenti e la documentazione interessati.
5. Creare commit focalizzati e descrittivi, senza creare rami intermedi.
6. Eseguire build, test e validazioni soltanto nella fase concordata e registrare il commit sorgente esatto.

Non trasferire lavoro tra branch: il progetto ha una sola linea di sviluppo, `main`.
## Stato corrente del blocco rendering — 4 dicembre 2026

Il dispatcher attivo usa `legacy compositor backendDrmOutput` e il renderer GLES2/EGL per-device; il presenter legacy compositor backend possiede swapchain e submission KMS. Il completamento del frame è associato al VBlank del CRTC corretto. La scena GLES comprende wallpaper decodificato, superfici Wayland e puntatore nativo; la decodifica CPU di wallpaper e Xcursor è fuori dal render thread, mentre l'import delle texture legacy compositor backend avviene sul thread renderer.

La connessione sorgente non equivale a verifica operativa. La CI sorgente del commit desktop `a5c54d68c0e82b8638fbceae7dadb4297a9f6742` è verde (run `47314904682`, quattro job). Non è ancora registrato un build KIWI corrente accettato, un boot QEMU o un avvio fisico riuscito sul Lenovo. Il blocco si chiude solo dopo l'avvio della ISO effettiva sul Lenovo e la conferma visiva di wallpaper, puntatore e interazioni di base. Nessuna certificazione hardware è attualmente dichiarata.

> **Nota sulla validità delle sezioni:** il riepilogo di stato aggiornato al 4 dicembre è la fotografia corrente. Le sezioni di inventario, audit e log successive che riportano date/commit del 25 novembre o precedenti sono registrazioni storiche di quel momento; non descrivono automaticamente il codice attuale. Per lo stato operativo usare `ROADMAP.md`, `docs/development/ISO-FACTORY.md` e `docs/architecture/DESKTOP-RENDERING-AND-MEDIA-PIPELINE.md`.

## 2. Visione e decisioni di prodotto consolidate

AureaOS Roma 1.0 è una distribuzione Fedora con un livello desktop progettato e mantenuto dal progetto. La direzione è una GUI coerente, familiare a chi proviene da Windows/macOS, con strumenti grafici per le attività ordinarie.

### 2.1 Piattaforma e sistema
- Fedora Linux 45, amd64.
- Btrfs come filesystem predefinito scelto per l'installazione; Btrfs snapshot non è il flusso di backup previsto.
- Aurea Time dovrà gestire backup e ripristino.
- UEFI come direzione della prima release; Secure Boot escluso dalla prima release.
- La documentazione corrente indica GRUB2/dracut initramfs come scelta architetturale più recente. Non confonderla con le precedenti discussioni su GRUB2: verificare e mantenere una sola decisione coerente nei documenti, script e manifest.
- GPL-3.0-or-later per il lavoro originale AureaOS; branding e proprietà del prodotto non significano software closed-source.

### 2.2 Stack desktop
- Rust, legacy compositor backend, Wayland, Calloop, libseat, DRM/KMS, Udev, GBM, GLES2/EGL come unico renderer e percorso di presentazione; nessun fallback software pianificato.
- PipeWire per multimedia, NetworkManager per rete, systemd per servizi.
- Flatpak è incluso come infrastruttura Fedora; nessun remote Flathub o altro catalogo di terze parti è configurato nell'immagine Live corrente. Un'integrazione futura di Aurea Store resta roadmap.
- La compatibilità con applicazioni X11/OpenGL non è garantita dal solo supporto Flatpak: valutazione applicazione per applicazione.

### 2.3 Esperienza desktop richiesta
- Desktop nativo con finestre, focus, gestione finestre e puntatore.
- Dock flottante in basso; pulsante Aurea “A” e Super aprono lo stesso Launcher.
- Launcher sempre sopra le finestre, ricerca pronta, Super/Esc per chiudere.
- Dock con app fissate, app in esecuzione e indicatori; modalità visibile e auto-hide.
- Alt+Tab per passare tra finestre; quattro workspace.
- Quick Settings e notifiche; impostazioni coerenti e un'unica fonte di verità.
- Tema chiaro/scuro, Night Light, gestione display e profili colore.
- Desktop con Cestino predefinito, icone e file/cartelle posizionabili.
- Supporto a più monitor (obiettivo 3–4) con disposizione, risoluzione e frequenza.
- Gestione input: mouse, touchpad, touchscreen, tavoletta grafica e gesti.
- Screenshot e registrazione schermo sono obiettivi di prodotto, non vanno dichiarati implementati senza verifica.

### 2.4 Wallpaper
- Solo immagini statiche per il perimetro attuale. **Nessun wallpaper video**.
- Formati previsti: JPEG, PNG, BMP, TIFF, WebP, HEIF/HEIC e AVIF.
- Modalità: Fill, Fit, Stretch, Center.
- Sfondi animati in stile macOS restano fuori dallo scope attuale: non implementare GIF/video senza nuova decisione esplicita.
- Immagine di riferimento: `aureaos-blue-flow.jpg`, 3840×2160, 16:9.

## 3. Cronologia tecnica sintetica e passaggio di fase

Questa sintesi non sostituisce lo stato effettivo del codice: verificare sempre i componenti e i documenti architetturali correnti prima di intervenire.

1. **Fondazioni e identità:** scelta Fedora come base, nome AureaOS, licenza GPL-3.0-or-later, architettura modulare e identità visiva.
2. **Bootstrap e packaging:** script Fedora, manifest dei pacchetti, locale inglese e tastiera italiana. La presenza dei manifest non equivale a rootfs validato o sistema installabile.
3. **Compositor nativo:** legacy compositor backend/Wayland, socket Wayland, seat, superfici SHM, keyboard/pointer, DRM device discovery e primi percorsi OpenGL ES.
4. **GPU e output:** inventario GPU, gestione DRM, registrazione/rimozione output, pubblicazione Wayland, geometria multi-output e scanout. La validazione fisica resta distinta dalla CI.
5. **Desktop e input:** finestre/workspace, selezione desktop, mouse, touchpad, touchscreen, tablet tool e gesti. Il supporto varia per famiglia di eventi e hardware.
6. **Shell e servizi:** modelli Dock/Launcher/pannelli, Night Light, tema, Cestino, gestione colore e API condivise. Gran parte della UI grafica finale e dell'integrazione end-to-end resta da completare.
7. **Wallpaper e media:** pipeline di caricamento/decodifica asincrona e rendering OpenGL ES; aggiunta del rilevamento HEIC/AVIF e integrazione opzionale libheif.
8. **Audit corrente:** fermare l'aggiunta casuale di feature, tracciare ogni collegamento e preparare verifiche riproducibili prima di riprendere lo sviluppo.

## 4. Inventario dei crate Rust

Il workspace `Cargo.toml` contiene sette crate. Il README che parla di cinque crate è obsoleto e deve essere aggiornato.

| Crate | Responsabilità osservata | Stato iniziale dell'audit |
|---|---|---|
| `aurea-desktop-api` | Contratti condivisi, interazioni, input, display, tastiera, desktop | Implementato come API; audit di stabilità e completezza contratti da completare |
| `aurea-shell` | Ciclo di vita sessione, runtime, eventi e stato desktop | Parzialmente integrato; modelli presenti, UI finale non dimostrata |
| `aurea-compositor` | Server Wayland, input, finestre, output, DRM e rendering OpenGL ES | Ampio prototipo implementato; hardware/integrazione end-to-end non verificati |
| `aurea-desktop` | Composition root, avvio sessione e factory del compositor nativo | Entry point operativo in CI; non è ancora il desktop completo |
| `aurea-media` | Rilevamento e decodifica immagini/media | Decodifica immagini con HEIF opzionale; fixture reali e hardening da completare |
| `aurea-color` | Parsing/identità ICC, storage profili e trasformazioni colore | Moduli implementati; integrazione end-to-end display/UI da verificare |
| `aurea-capture` | Richieste, frame, coda e coordinamento cattura | Core presente; adapter compositor/media e workflow utente non implementati |

**Regola di manutenzione:** mantenere questo inventario aggiornato quando cambiano i membri del workspace o la responsabilità di un crate.

## 5. Avvio e collegamenti principali osservati

### 5.1 Avvio della sessione
Percorso osservato:
1. `components/aurea-desktop/src/main.rs` inizializza diagnostica, carica la preferenza layout tastiera e costruisce `DesktopCompositorFactory`.
2. `Aurea-Shell/aurea-shell/src/app.rs` crea `DisplayColorController`, il canale touchpad, `ShellRuntime`, event bus e canale interazioni.
3. Il thread compositor invoca `CompositorFactory::create` passando display policy, interazioni e ricevitore touchpad.
4. `components/aurea-desktop/src/compositor_factory.rs` crea e restituisce direttamente il servizio del compositor nativo.
5. `Aurea-Platform/aurea-compositor/src/service.rs` costruisce il server Wayland e applica le preferenze iniziali supportate.
6. Il runtime shell riceve eventi e interazioni compositor.

**Limite storico (superato):** la factory avviava un client dimostrativo Welcome. Quel client artificiale è stato eliminato; la factory ora avvia esclusivamente il compositor nativo. Questo non dimostra ancora che Dock, Launcher, Settings o tutte le superfici del desktop siano completati.

### 5.2 Tastiera e shortcut
- `Aurea-Platform/aurea-compositor/src/compositor/keyboard.rs` inizializza XKB, inoltra gli eventi e filtra shortcut globali.
- `Aurea-Platform/aurea-compositor/src/input/shortcuts/` risolve gli shortcut registrati.
- Il registry globale risolve `Super + Ctrl + Left/Right` per i workspace, `Super + Ctrl + Up` per Overview e `Super + Ctrl + Down` per App Exposé.
- Le quattro combinazioni sono filtrate dal compositor prima dell'inoltro al client Wayland; press, repeat e release della combinazione riconosciuta vengono consumati dal filtro tastiera.
- I cambi workspace usano l'operazione compositor che aggiorna anche il focus; Overview e App Exposé passano dal canale semantico compositor-shell e attivano i rispettivi stati pannello.
- Le gesture restano eventi touchpad: su un sistema senza touchpad non vengono generate. Le scorciatoie sono l'alternativa indipendente per mouse e tastiera.
- Super per Launcher e Alt+Tab non risultano ancora implementati in questo registry.
- I client Wayland focalizzati ricevono gli eventi non intercettati.

### 5.3 Touchpad
- Il percorso di produzione in `aurea-shell/src/app.rs` crea controller e receiver e passa il receiver alla factory del compositor.
- Il compositor applica i profili tramite libinput e `input/pointing/touchpad_settings.rs`.
- Le impostazioni vengono applicate per dispositivo e il codice distingue Unsupported da Failed.
- `ShellRuntime::with_display_color()` crea un receiver locale che viene scartato: non usarlo per un percorso che si aspetta l'applicazione dei comandi touchpad. È un costruttore secondario da rendere impossibile da usare in modo ambiguo o da documentare/limitare.
- Persistenza delle preferenze touchpad e UI Settings: da verificare.

### 5.4 Interazioni desktop e Shell
- `aurea-shell/src/desktop/` contiene modelli Dock, Launcher, Night Light, pannelli, workspace e stato Cestino.
- `aurea-shell/src/runtime.rs` applica cambi workspace, overview, context menu e selezione.
- L'attivazione di un elemento desktop viene conservata per un consumer successivo; il runtime commenta esplicitamente che non avvia applicazioni.
- I modelli non sono una UI: manca ancora il percorso completo eventi → superfici grafiche → azioni utente.

### 5.5 Wallpaper
- `aurea-compositor/src/desktop/wallpaper/` contiene asset, decodifica asincrona, layout, geometria, pixel e manager.
- `aurea-desktop/src/wallpaper_preferences_store.rs` salva path e modalità di scala.
- `aurea-desktop/src/main.rs` e `compositor_factory.rs` non caricano né passano attualmente lo store delle preferenze wallpaper.
- L'esistenza del decoder e del renderer non dimostra che la selezione dell'utente sia persistita e applicata a ogni output.
- Il parser del path presenta un problema di escaping: la sostituzione sequenziale di `\\n` e `\\\\` non è un decoder inverso corretto per tutti i path. Un path contenente letteralmente backslash seguito da `n` può essere alterato. Sostituire con escaping a scansione carattere per carattere o un formato robusto e aggiungere round-trip test.
- Il file temporaneo usa il PID e `create_new`; un file residuo dopo crash può impedire i salvataggi successivi. Definire pulizia/nomi temporanei collision-safe e testare gli errori.
- I test attuali del parser non coprono un vero round-trip del salvataggio su filesystem.

## 6. Stato CI verificato al 25 novembre 2026

Workflow più recente esaminato: [Rust CI #1782](https://github.com/AleessandroCeccarelli/AureaOs/actions/runs/45556415685), commit `238db4d9b14b9b55e48219c6a44b896543d3f9c9`.

| Job | Esito | Significato |
|---|---|---|
| Fedora Linux 45 media dependency compatibility | PASS | libheif 45, decoder HEIF attivo, desktop feature HEIF compilata |
| Rust dependency security audit | PASS | `cargo audit` sul lockfile usato dal job |
| Build and test workspace | PASS | script controllati, workspace check/test, compositor DRM/OpenGL ES, shader, smoke test lavapipe |
| Rust formatting | FAIL | `cargo fmt --all -- --check` segnala formattazione da sistemare |

Il workflow complessivo risulta **failure** perché il job di formattazione è fallito. Non descriverlo come CI completamente verde.

La CI non verifica:
- DRM/KMS su GPU fisiche;
- login/sessione su hardware reale;
- monitor hotplug e layout su più GPU/monitor;
- input su ogni dispositivo;
- qualità e sicurezza di decoder con fixture reali ostili;
- desktop grafico completo;
- installazione e boot di una ISO completa.

**Procedura concordata:** non correggere adesso il formatting. Accumulare le modifiche e affrontare `cargo fmt`, check e test in un unico passaggio su Fedora quando concordato.

## 7. Problemi e rischi già individuati

| ID | Priorità | Problema | Evidenza / area | Azione |
|---|---|---|---|---|
| AUD-001 | Alta | README dichiara cinque crate mentre il workspace ne ha sette | `README.md`, `Cargo.toml` | Aggiornare inventario e stato |
| AUD-002 | Alta | README riporta una CI verde del 18 novembre come ultima, ma esistono run successivi | `README.md`, GitHub Actions | Aggiornare status con run 1782 e limiti |
| AUD-003 | Alta | Preferenze wallpaper non collegate all'avvio/compositor factory | `main.rs`, `compositor_factory.rs`, store | Collegare caricamento, validazione, applicazione e salvataggio |
| AUD-004 | Alta | Decoder del path wallpaper non round-trip safe | `wallpaper_preferences_store.rs` | Escaping robusto e test round-trip |
| AUD-005 | Media | File temporaneo wallpaper può restare bloccato dopo crash | `wallpaper_preferences_store.rs` | Strategia temp collision-safe e recovery |
| AUD-006 | Media | Costruttore `ShellRuntime::with_display_color` scarta receiver touchpad | `runtime.rs` | Rimuovere/limitare API ambigua; test esplicito |
| AUD-007 | Alta | Shortcut Super→Launcher e Alt+Tab assenti dal registry esaminato | `input/shortcuts`, `keyboard_shortcuts.rs` | Implementare solo dopo disegno eventi/UI |
| AUD-008 | Alta | Dock/Launcher esistono come modelli, non come UI integrata dimostrata | `aurea-shell/src/desktop`, runtime | Completare consumer grafico e lifecycle |
| AUD-009 | Alta | README e documenti di stato rischiano di sovrastimare il prodotto | README, roadmap, design docs | Audit incrociato delle dichiarazioni |
| AUD-010 | Media | Due PR Dependabot aperte: ctrlc 3.5.3 e sha2 0.11.1 | PR #22 e #23 | Verificare API, MSRV, compatibilità, CI; non merge automatico |
| AUD-012 | Media | File Rust di dimensione rilevante richiedono verifica righe/responsabilità | `OpenGL ES/surface_compositor.rs`, `compositor.rs`, `server/input/dispatch.rs`, test output | Contare righe, verificare responsabilità e pianificare split |
| AUD-013 | Alta | Lockfile e risoluzione dipendenze devono essere trattati come artefatti riproducibili | `Cargo.lock`, CI artifacts | Confermare lockfile versionato e allineamento dei job |
| AUD-014 | Alta | Wallpaper HEIF/AVIF necessita fixture reali, limiti e audit sicurezza | `aurea-media`, libheif, packaging | Testare HEIC/AVIF validi, corrotti, grandi, multi-image e plugin assenti |

Questa lista è una prima raccolta, non un elenco esaustivo. Le priorità potranno cambiare con l'audit dei singoli sottosistemi.

## 8. Vincoli e lacune da completare nell'audit

### 8.1 Compositor, DRM e OpenGL ES — DA COMPLETARE
- Tracciare creazione device → renderer → swapchain/framebuffer → compositing → present → recovery.
- Verificare ownership e cleanup in hotplug, disconnect, suspend/resume e crash.
- Verificare formati DRM/GBM, modifier, buffer import, fence/synchronization, stride, pitch e pixel format.
- Separare i test offscreen lavapipe dalla validazione GPU fisica.
- Verificare se il backend CPU è fallback intenzionale e quando può essere selezionato.
- Esaminare i file più grandi e i confini tra renderer, scene, readback e scanout.

### 8.2 Output e multi-monitor — DA COMPLETARE
- Enumerazione, identificazione stabile, EDID, connessione/disconnessione.
- Layout logico, coordinate negative, gap, scale, fractional scale, rotazione.
- Modalità risoluzione/refresh, clone/extend, primary output.
- Hotplug e ripristino dopo errori modeset.
- Mapping touchscreen/tablet/absolute pointer e comportamento quando sparisce un monitor.
- Test reali su 1, 2 e più monitor.

### 8.3 Input — DA COMPLETARE
- Mouse: movimento, click, doppio click, drag, scroll, focus e confini output.
- Touchpad: tap, drag, gesture, natural scroll, DWT, persistenza e hotplug.
- Touchscreen: slot, multi-touch, trasformazioni e calibrazione.
- Pen tablet: proximity, tip, button, pressure/tilt, mapping e calibrazione.
- Tablet pad: inventario sì; legacy compositor backend non espone il relativo evento nell'InputEvent documentato.
- Switch/lid/tablet mode: solo diagnostica, policy energia/sessione da progettare.
- Accessibilità: tasti permanenti, tasti lenti, pointer keys, riduzione movimento e target grandi.

### 8.4 Shell e UX — DA COMPLETARE
- Dock grafico, Launcher, ricerca, app registry e lancio processi.
- Focus, stacking, Alt+Tab, minimizzazione, massimizzazione, resize, move, tiling se previsto.
- Quick Settings, notifiche, menu contestuali, drag/drop e clipboard.
- Tema e preferenze persistenti, Night Light scheduler, profili colore.
- Monitor Settings e UI di input.
- Desktop file/folder, icone, selezione, posizionamento persistente e Trash monitorata.
- Session lock/logout/shutdown e gestione crash app/compositor.

### 8.5 Media, capture e colore — DA COMPLETARE
- HEIF/AVIF: fixture reali, multi-image/sequence, metadata, HDR, memory limits, malformed input, decoder process isolation.
- JPEG/PNG/BMP/TIFF/WebP: supporto dichiarato e test per ciascun formato.
- Capture: collegare request/session/frame queue al compositor e alle destinazioni file/clipboard.
- ICC: parsing robusto, storage, profili display e pipeline effettiva; evitare che l'esistenza di API venga scambiata per color management completo.
- PipeWire audio/video: integrazione, permessi e portale.

### 8.6 Fedora, boot e installazione — DA COMPLETARE
- Pacchetti 45, versioni minime, feature flags e dipendenze native.
- Bootstrap su rootfs pulito e verifica risoluzione pacchetti.
- Utente, gruppi, polkit, libseat, udev rules, servizi, rete, firewall e firmware.
- Btrfs partitioning/subvolumes/mount/initramfs.
- Coerenza tra scelta GRUB2/dracut initramfs e manifest/script.
- Installer, recovery, update e rollback.
- ISO esclusa dall'attività corrente; nessuna nuova build ISO senza autorizzazione.

### 8.7 Sicurezza, licenze e supply chain — DA COMPLETARE
- Threat model compositor, parser media, IPC, filesystem, process launch e Flatpak.
- Permessi rootfs, symlink, file modes e confini utente/root.
- Licenze e provenienza di codice, font, icone, cursori, suoni e wallpaper.
- Dipendenze Rust e native Fedora, advisory, MSRV, ABI e aggiornamenti.
- Verifica PR Dependabot senza assumere che un bump semver sia compatibile.

## 9. Manutenzione dei documenti

- Questo file: inventario operativo, collegamenti, stato e rischi.
- `ROADMAP.md`: priorità di prodotto e stato macro, senza dettagli duplicati.
- `docs/architecture/*.md`: contratti e decisioni tecniche di sottosistema.
- `docs/it/`: documentazione italiana per utenti e visitatori.
- README: panoramica breve e stato corrente, non cronologia completa.

Quando un audit trova un problema:
1. Registrare il sintomo e il percorso esatto.
2. Riprodurre o dimostrare staticamente il problema.
3. Classificare gravità e impatto.
4. Individuare il proprietario del componente.
5. Proporre una correzione minima e test che falliscano prima e passino dopo.
6. Aggiornare il documento e il diario.
7. Non dichiarare risolto finché la correzione è verificata nel livello appropriato.

## 10. Procedura di verifica raggruppata su Fedora

Da eseguire solo quando l'utente è al computer e autorizza la sessione di verifica:

```bash
git status --short
git switch main
git pull --ff-only origin main

cargo fmt --all -- --check
cargo check --workspace
cargo check -p aurea-compositor --features drm
```

I test hardware e OpenGL ES fisici sono separati e richiedono la macchina e i dispositivi appropriati. Non interpretare un errore di rustfmt come errore di compilazione; registrare separatamente ogni job.

## 11. Prossima sequenza dell'audit

1. Completare mappa repository, crate, moduli, dipendenze e file fuori standard.
2. Audit compositor/OpenGL ES/DRM e lifecycle.
3. Audit output e multi-monitor.
4. Audit input e shortcut, inclusi percorsi touchpad/touchscreen/tablet.
5. Audit shell, Dock, Launcher, desktop e servizi.
6. Audit wallpaper/media/capture/colore.
7. Audit Fedora, packaging, boot, security e CI.
8. Correggere le incongruenze documentali e pubblicare inventario italiano/inglese.
9. Solo dopo l'audit, ordinare le correzioni per rischio e dipendenze e riprendere lo sviluppo.

---

**Nota di affidabilità:** questo documento registra una prima ricognizione del ramo `main` al commit indicato. Le conclusioni su funzioni non testate sono marcate come statiche o non verificate. Non costituisce una certificazione di release né una dichiarazione che AureaOS sia pronta per l'uso quotidiano.


## 12. Audit storico — renderer OpenGL ES precedente (25 novembre 2026)

### 12.1 Percorso storico, non più rappresentativo del runtime attuale

Percorso staticamente ricostruito:
1. `server/OpenGL ES_lifecycle.rs::initialize_OpenGL ES_backends` enumera ogni DRM node aperto.
2. Per ogni node prova `OpenGL ESBackend::new_for_drm_node`, che crea un `OpenGL ESContext`, cerca una GPU OpenGL ES associata al DRM node e crea il logical device.
3. Se la GPU abbinata non è utilizzabile, prova `OpenGL ESBackend::new_software_fallback`, che seleziona un dispositivo OpenGL ES CPU (es. lavapipe).
4. Se anche il fallback CPU non è disponibile, il backend non viene registrato per quel node.
5. Il renderer aggiorna il metadata hardware/software della GPU e inserisce il backend nella mappa keyed by DRM node.
6. `server/rendering.rs` sceglie per ogni output una GPU di rendering inizializzata e una GPU di presentazione. Se coincidono e tutte le capability sono presenti, sceglie direct OpenGL ES; altrimenti tenta la composizione OpenGL ES + readback CPU + upload GBM/KMS.
7. Direct OpenGL ES può essere disabilitato per output dopo un errore pre-presentazione; se il frame è già pending o il device è lost, non viene tentato un retry potenzialmente insicuro.

Nel contesto storico, questo percorso era più maturo di un semplice renderer offscreen: il codice ha un dispatch per output e una via CPU-readback. Rimane tuttavia una verifica statica; l'effettiva affidabilità di ogni combinazione GPU/driver/connector richiede hardware reale.

### 12.2 Requisito OpenGL ES 1.3: scelta esplicita, impatto rilevante

I seguenti punti rendono il requisito OpenGL ES 1.3 un vincolo reale, non solo una preferenza:
- `OpenGL ES/context.rs` crea l'istanza con `Version::VERSION_1_3`.
- `OpenGL ES/rendering_features.rs` rifiuta GPU sotto OpenGL ES 1.3 e richiede `dynamicRendering` e `synchronization2`.
- `OpenGL ES/logical_device_factory.rs` abilita queste feature nel logical device.
- Shader e pass principali sono compilati/documentati per OpenGL ES 1.3.
- `HARDWARE-REQUIREMENTS.md` esclude esplicitamente GPU senza OpenGL ES 1.3 e tali feature.

**Decisione superata:** questa sezione descriveva una precedente architettura OpenGL ES. La decisione attuale di AureaOS è GLES2/EGL tramite legacy compositor backend; nessun requisito OpenGL ES 1.3 deve essere applicato al prodotto attuale. Il desiderio espresso in una fase precedente di coprire OpenGL ES 1.0–1.4 non è compatibile con questa decisione attuale. Non abbassare il requisito senza un progetto di backend alternativo: servirebbero feature negotiation, fallback render pass tradizionale o altro backend, shader target differenziati e una matrice hardware/driver dedicata. Il requisito 1.3 riduce il parco macchine supportato ma semplifica il renderer iniziale.

**Rischio di prodotto:** il portatile Fedora AMD A9/Stoney menzionato nei log precedenti deve essere trattato come hardware da verificare, non come prova di supporto. L'utente ha già osservato OpenGL ES loader 1.4, ma ciò non dimostra che la GPU esponga OpenGL ES 1.3 o le due feature richieste. La CI lavapipe verde non sostituisce la prova su quella GPU.

### 12.3 Direct scanout e fallback

- Il percorso direct richiede atomic KMS, GPU di rendering uguale alla GPU di presentazione, estensioni DMA-BUF, formato/modifier compatibile e `GLES_EXT_queue_family_foreign`.
- `GLES_EXT_image_drm_format_modifier` è opzionale nel piano estensioni; il codice di `OpenGL ESFormatCapabilities::query` però restituisce una lista vuota se l'estensione non è esposta. Non sintetizza il modifier LINEAR dai flag generici di tiling, scelta prudente per non scambiare linear image support per DMA-BUF esportabile.
- Il percorso CPU compatibility usa rendering OpenGL ES, readback in memoria host e upload su GBM/KMS. Non equivale a rendering CPU puro: il fallback software richiede un dispositivo OpenGL ES CPU compatibile con il requisito 1.3.
- Il codice non tenta fallback dopo `GLES_ERROR_DEVICE_LOST`, né dopo una submission/presentazione di stato incerto. Questa è una scelta di sicurezza della ownership, non un difetto da rimuovere con un retry generico.
- Se una GPU non ha un renderer hardware compatibile ma non esiste un device OpenGL ES CPU 1.3 funzionante, il backend per quel DRM node non viene creato e il rendering per quell'output non è disponibile.

### 12.4 Incongruenza documentale da risolvere

`GRAPHICS-DEVICE-FOUNDATION.md` afferma che, quando `GLES_EXT_image_drm_format_modifier` manca, l'implementazione può interrogare il percorso core linear-tiling. Il codice attuale in `render/format_capabilities.rs` interroga i modifier solo quando l'estensione è presente e restituisce altrimenti una lista vuota; inoltre commenta espressamente che non deve inventare `DRM_FORMAT_MOD_LINEAR`. Aggiornare la documentazione per distinguere:
- query OpenGL ES core per immagini lineari locali;
- export DMA-BUF con modifier e layout verificati;
- effettiva importabilità GBM/KMS.

Non si deve modificare il codice per “far combaciare” la documentazione senza prima provare la semantica corretta delle API e del driver.

### 12.5 Lifecycle, sincronizzazione e recovery

Il codice separa correttamente, almeno a livello di modello:
- completamento del lavoro GPU;
- proprietà temporanea dell'immagine da parte della foreign queue/KMS;
- page-flip completion;
- reacquire OpenGL ES;
- retirement della risorsa.

`DrmOutputFrameCoordinator` e `DrmPresentationLifecycle` tracciano questi passaggi. La distruzione di `OpenGL ESLogicalDevice` attende `device_wait_idle`; se l'attesa fallisce, il codice conserva intenzionalmente viva l'istanza invece di distruggere risorse potenzialmente ancora usate.

**Limite deliberato:** il device-loss è fail-stop. Non esiste ancora ricreazione completa di OpenGL ES device, cache texture, pool frame, binding output e pipeline. La sessione può terminare in caso di device loss. Non aggiungere un retry locale: occorre un lifecycle di ricostruzione transazionale.

### 12.6 Test e limiti

- Sono presenti test unitari per selezione GPU, output, format/modifier, frame pool, frame coordinator, readback e rendering offscreen.
- CI esegue check/test workspace, feature DRM/OpenGL ES, shader compilation e smoke test lavapipe.
- Non risulta un test end-to-end che crei una finestra Wayland client reale, la componga e la presenti su display fisico.
- Nessun test CI può certificare hot-unplug, suspend/resume, multi-GPU ibrida, driver NVIDIA, scanout atomic reale o recupero da device-loss.

### 12.7 Nuovi elementi del registro audit

| ID | Priorità | Elemento | Classificazione | Azione |
|---|---|---|---|---|
| AUD-015 | Alta | Requisito OpenGL ES 1.3 non allineato al precedente obiettivo 1.0–1.4 | Decisione di prodotto da confermare; il repository attuale è esplicito | Mantenere il requisito 1.3 per Roma 1.0 salvo decisione nuova e progetto tecnico |
| AUD-016 | Media | Descrizione del fallback linear-tiling in `GRAPHICS-DEVICE-FOUNDATION.md` non corrisponde al codice attuale | Documentazione incoerente | Correggere la distinzione core linear vs DMA-BUF modifier |
| AUD-017 | Alta | Il fallback software richiede comunque OpenGL ES CPU 1.3 | Limite di compatibilità | Documentare come requisito; verificare lavapipe 45 e CPU reali |
| AUD-018 | Alta | Nessuna ricreazione del renderer dopo `GLES_ERROR_DEVICE_LOST` | Mancanza deliberata di recovery | Progettare in futuro un lifecycle globale; non tentare retry parziali |
| AUD-019 | Alta | Mancano prove di scanout su GPU/driver fisici rappresentativi | Non verificato | Piano hardware AMD/Intel/NVIDIA, laptop ibridi e multi-monitor |
| AUD-020 | Media | Il percorso direct è disabilitato per output dopo un errore recuperabile | Fallback per-output presente | Verificare che la disabilitazione venga resettata solo quando il modo/device cambia e non perda opportunità di riattivazione |

### 12.8 File di riferimento del sottosistema

- `components/aurea-compositor/src/server/OpenGL ES_lifecycle.rs`
- `components/aurea-compositor/src/server/rendering.rs`
- `components/aurea-compositor/src/OpenGL ES/context.rs`
- `components/aurea-compositor/src/OpenGL ES/physical_device.rs`
- `components/aurea-compositor/src/OpenGL ES/rendering_features.rs`
- `components/aurea-compositor/src/OpenGL ES/logical_device_factory.rs`
- `components/aurea-compositor/src/OpenGL ES/logical_device.rs`
- `components/aurea-compositor/src/render/format_capabilities.rs`
- `components/aurea-compositor/src/OpenGL ES/drm_compatibility.rs`
- `components/aurea-compositor/src/drm/scanout_renderer.rs`
- `components/aurea-compositor/src/drm/cpu_presentation_backend.rs`
- `components/aurea-compositor/src/drm/frame_coordinator.rs`
- `docs/architecture/GRAPHICS-DEVICE-FOUNDATION.md`
- `docs/architecture/HARDWARE-REQUIREMENTS.md`

**Esito fase GPU/OpenGL ES:** architettura e percorsi principali ricostruiti staticamente; nessuna modifica al codice e nessuna build locale eseguita. Audit di ogni resource pool e prova fisica ancora da completare.



> Nota di stato (30 novembre 2026): la sezione seguente è conservata come traccia storica. Non descrive l'architettura attuale, che usa legacy compositor backend GLES2/EGL per il rendering e il percorso DRM/KMS attivo. I residui OpenGL ES nel codice sono debito di migrazione da rimuovere, non un backend supportato.

## 13. Audit approfondito — output, monitor e geometrie multi-display (25 novembre 2026)

### 13.1 Identificazione e discovery
- `drm/discovery.rs` enumera connector DRM connessi e ignora connector disconnessi o senza mode.
- `OutputId` è un identificatore runtime composto da DRM device ID e connector ID. È stabile rispetto all'ordine di enumerazione, ma non è un'identità persistente del monitor.
- La scelta della modalità iniziale usa il flag DRM PREFERRED, altrimenti la prima modalità esposta dal connector.
- EDID mancante o non valido non blocca l'output: in quel caso non si crea automaticamente identità fisica persistente.
- L'identità fisica combina EDID validato e percorso sysfs canonicalizzato GPU/connector; senza seriale unitario il dato rimane da sottoporre a revisione manuale.
- `DrmDisplayIdentityRegistry` mantiene evidenza associata agli OutputId correnti e sostituisce gli elementi per device durante reconciliation.

### 13.2 Modello e geometria
- `OutputManager` mantiene registry e layout logico.
- Registrazione batch e configurazione sono transazionali: validano duplicati, numero massimo di output, scala, mode e overflow prima di committare.
- `OutputManager::reconcile_outputs` preserva posizione, scala, trasformazione, stato enabled e mode ancora supportato per gli output mantenuti.
- Nuovi output vengono posizionati a destra dell'output più a destra; non viene applicata automaticamente una disposizione verticale o una topologia preferita.
- I bounds usano coordinate globali logiche, rettangoli half-open, scale intere/frazionarie e dimensioni scambiate per rotazioni di 90/270 gradi.
- `SurfaceOutputTracker` calcola enter/leave delle superfici rispetto agli output e pubblica la scala frazionaria preferita; se una superficie interseca più output sceglie la scala massima tra quelli intersecati.
- La pubblicazione Wayland usa `wl_output` e il protocollo fractional-scale; il manager pubblica mode, transform, scale e posizione.
- Il limite massimo di output attivi è preso dal contratto API condiviso, non duplicato localmente.

### 13.3 Stato aggiornato: configurazione logica e modeset KMS
La precedente valutazione che descriveva l'assenza di un percorso di modeset runtime è superata dall'implementazione attuale. Le richieste passano da `DisplayConfigurationHandle` a `stage_output_configurations`: viene preparato un candidato logico, verificato rispetto all'inventario, controllato lo stato enabled e risolta la modalità nativa corrispondente per ogni output modificato.

`legacy compositor backendOutputRegistry::stage_modes` valida l'intero gruppo prima di applicare i cambiamenti, conserva i target di rollback e attende il primo frame presentato da ciascun CRTC. La pubblicazione della configurazione logica/Wayland avviene solo dopo il completamento dei VBlank di tutti i partecipanti; il batch KMS viene finalizzato dopo la pubblicazione. Gli errori di rendering, timeout, hot-unplug e fallimento della pubblicazione attivano il percorso di rollback e recupero differito quando un frame è ancora in uso.

I cambiamenti dello stato enabled (attivazione/disattivazione del CRTC) restano esplicitamente non supportati dalla transazione di configurazione: vengono rifiutati, anziché pubblicati senza una corrispondente operazione KMS. Il mapping logico→timing nativo rifiuta inoltre modalità assenti o ambigue. Non si deve documentare questo percorso come dotato di una fase `TEST_ONLY` dedicata finché non sarà verificata nell'implementazione legacy compositor backend effettivamente usata.

**Classificazione aggiornata:** il cambio runtime di modalità per output già attivi è implementato con staging, conferma tramite VBlank e rollback; enable/disable runtime e validazione atomica TEST_ONLY restano limiti dichiarati. Rimangono necessarie prove hardware multi-monitor e hotplug, da eseguire nella fase di test.

### 13.4 Altri limiti da verificare
- Il posizionamento automatico dei nuovi output è solo orizzontale; il layout desiderato dall'utente e la persistenza non sono ancora dimostrati.
- `OutputId` non deve essere usato come chiave di persistenza. Le preferenze per monitor devono usare l'identità fisica con gestione dei casi EDID duplicato/assente, MST, dock e cambio GPU.
- La discovery converte `vrefresh()` in millihertz moltiplicando per 1000: la frequenza può essere arrotondata rispetto al pixel clock/htotal/vtotal reali. Verificare se il valore serve solo per UI o se deve distinguere modalità ad alta precisione (es. 59.94 Hz).
- La riconciliazione dei global Wayland è transazionale sul modello, ma va testato il comportamento reale dei client quando un output viene sostituito e il global precedente rimosso.
- I controlli di overflow e le geometrie negative sono coperti da test unitari; mancano prove multi-monitor fisiche e con hotplug ripetuto.

### 13.5 Registro audit — monitor/output

| ID | Priorità | Elemento | Classificazione | Azione |
|---|---|---|---|---|
| AUD-021 | Alta | Cambio mode/enable/transform aggiorna modello e Wayland ma non è dimostrato un modeset DRM/KMS runtime | Integrazione mancante | Progettare DisplayConfiguration transaction → DRM TEST_ONLY → commit → rollback → publish |
| AUD-022 | Media | I nuovi monitor vengono collocati sempre a destra | Limite UX | Implementare editor disposizione e persistenza layout, mantenendo coordinate globali |
| AUD-023 | Alta | Identità monitor dipende da EDID e sysfs validi; seriale può mancare o duplicarsi | Limite identità | Resolver con revisione manuale, duplicate detection e fallback non ambiguo |
| AUD-024 | Media | Frequenza mode ricavata da `vrefresh()` può perdere precisione | Precisione dati | Valutare refresh millihertz derivato dal timing DRM completo |
| AUD-025 | Alta | Nessun test fisico di hotplug, modeset, rotazione e fractional scale multi-monitor | Non verificato | Matrice 1–4 monitor, connector, dock/MST, risoluzioni e scale |

### 13.6 File di riferimento
- `components/aurea-compositor/src/drm/discovery.rs`
- `components/aurea-compositor/src/drm/outputs.rs`
- `components/aurea-compositor/src/drm/identity.rs`
- `components/aurea-compositor/src/drm/identity_registry.rs`
- `components/aurea-compositor/src/drm/connector_identity.rs`
- `components/aurea-compositor/src/output.rs`
- `components/aurea-compositor/src/output/manager.rs`
- `components/aurea-compositor/src/output/manager/configuration.rs`
- `components/aurea-compositor/src/output/manager/reconciliation.rs`
- `components/aurea-compositor/src/output/manager/geometry.rs`
- `components/aurea-compositor/src/output/coordinates.rs`
- `components/aurea-compositor/src/output/scale.rs`
- `components/aurea-compositor/src/output/wayland.rs`
- `components/aurea-compositor/src/compositor/output_configuration.rs`
- `components/aurea-compositor/src/compositor/output_reconciliation.rs`
- `components/aurea-compositor/src/compositor/surface_output_reconciliation.rs`

**Esito fase output:** discovery, identità transitoria/fisica, registry, geometria, fractional scale e pubblicazione Wayland sono presenti con test unitari. La configurazione grafica non è ancora collegata a un modeset DRM/KMS runtime verificato; layout persistente e prove fisiche multi-monitor restano aperti. Nessuna modifica al codice e nessuna build locale eseguita.

## 13. Audit display: modalità, frequenze e orientamento (25 novembre 2026)

### Requisito prodotto confermato
AureaOS non deve codificare risoluzioni, rapporti d'aspetto o frequenze predefiniti. Deve enumerare le modalità realmente esposte da ogni output DRM/KMS e consentire configurazioni indipendenti per ciascun monitor. Sono inclusi monitor standard, ultrawide, ad alta frequenza e monitor ruotati in verticale (90°/270°), oltre a configurazioni miste.

### Codice già presente e verificato
- `drm/discovery.rs`: enumera i connector DRM connessi, legge le modalità restituite dal kernel, sceglie la modalità marcata PREFERRED come modalità iniziale (fallback: prima modalità disponibile) e prova a leggere EDID. EDID assente o non valido non blocca la scoperta.
- `drm/output.rs`: mantiene separati descrittore logico e handle DRM nativi; converte le modalità nel modello del compositor.
- `output.rs`: conserva l'elenco delle modalità, la modalità corrente, scaling intero/frazionario e trasformazione per singolo output.
- `output/scale.rs`: usa fattori razionali basati su 120, evitando drift floating point nelle conversioni.
- `output/manager/geometry.rs`: scambia larghezza/altezza per trasformazioni a 90°/270° e calcola i limiti logici per output.
- `compositor/output_configuration.rs`: applica modifiche al modello e ripubblica lo stato Wayland, con rollback del modello se fallisce la pubblicazione.

### Lacuna critica confermata: configurazione fisica
`compositor/output_configuration.rs::configure_output` dichiara esplicitamente che aggiorna stato compositor/protocollo ma **non esegue il modeset DRM/KMS**. Quindi oggi una richiesta di cambio risoluzione/frequenza può aggiornare il modello e ciò che viene annunciato ai client senza dimostrare che il monitor sia stato realmente riconfigurato. Non presentare questa API come cambio fisico del display.

### Precisione delle frequenze: stato corretto dopo verifica sorgente

La versione attuale di `Aurea-Platform/aurea-kms/src/resources/discovery.rs`
non usa `mode.vrefresh()`: calcola i millihertz dai parametri DRM
`clock`, `hsync` e `vsync`, applicando i fattori per INTERLACE,
DBLSCAN e VSCAN, quindi arrotonda al millihertz più vicino. La precedente
descrizione basata su `vrefresh()` era obsoleta e viene ritirata.

Il calcolo attuale conserva la distinzione pratica tra 59,94 Hz e 60,00 Hz
quando i timing DRM sottostanti li distinguono, ma il valore pubblicato è
comunque un intero in millihertz: non conserva la frequenza razionale esatta.
La formula e i casi limite devono essere verificati contro l'API DRM
effettivamente bloccata nel workspace e coperti da test dedicati prima di
dichiarare fedeltà completa per tutti i timing. Evitare correzioni basate su
formule semplificate.

### Identità e conservazione dei timing DRM

`DrmDisplayMode` conserva larghezza, altezza, refresh arrotondato in
millihertz, pixel clock, totali orizzontale/verticale e flags. Non conserva
l'intera struttura del timing DRM: in particolare non mantiene tutti i campi
di sincronizzazione e il valore VSCAN originale come campi distinti.

L'API `aurea-desktop-api::display::DisplayMode` identifica invece il modo
logico soltanto con larghezza, altezza e refresh in millihertz. La politica
`select_display_mode` esiste già ed è hardware-independent, ma lavora su
questa rappresentazione logica; non costituisce da sola il collegamento
sicuro tra la scelta dell'utente e il timing nativo da sottoporre a KMS.

Prima di collegare la selezione al modeset, introdurre un'identità/handle di
modalità che mantenga il riferimento al timing DRM osservato e impedisca che
due timing nativi distinti collassino nella stessa scelta logica. La selezione
deve restituire la modalità logica insieme al riferimento nativo verificato;
il proprietario KMS deve validare che quel riferimento appartenga ancora allo
snapshot e alla generazione del dispositivo attivi.

### Orientamento verticale
Il modello supporta `Transform` e la geometria logica considera le trasformazioni che scambiano gli assi. Resta da verificare end-to-end che la trasformazione venga applicata anche al KMS plane/CRTC e al rendering, non soltanto pubblicata in Wayland o riflessa nei limiti logici. I test devono coprire rotazioni 90°/270°, mirror, input/puntatore e layout multi-monitor.

### Piano di correzione (ordine obbligatorio)
1. Separare chiaramente **modalità rilevate**, **configurazione desiderata** e **configurazione effettivamente applicata**.
2. Introdurre un contratto backend DRM/KMS per testare atomicamente mode + connector/CRTC + plane + transform, con test di validazione/test-only quando supportati.
3. Applicare la configurazione fisica prima di pubblicare il nuovo stato ai client; in caso di errore mantenere/ripristinare la configurazione precedente e non mentire ai client.
4. Conservare timing DRM nativo e frequenza precisa, evitando identificazioni basate solo su width/height/refresh arrotondato.
5. Aggiungere test per risoluzioni non standard, ultrawide, 59,94/60 Hz, frequenze elevate, portrait, mixed-DPI, hotplug e rollback.
6. Solo dopo stabilizzare il backend, esporre le scelte nella UI Impostazioni > Schermi.

**Stato:** audit del modello e della scoperta completato a livello sorgente; applicazione KMS reale, precisione completa dei timing e trasformazione fisica end-to-end ancora da implementare/verificare. Nessuna build locale eseguita.


## 14. Audit approfondito — cancellazione touchscreen (25 novembre 2026)

### Problema corretto
Il precedente `handle_touch_cancel` rimuoveva gli slot del dispositivo e inviava un `TouchHandle::up` per ogni contatto. Un rilascio ordinario non equivale a `wl_touch.cancel`: i client potevano interpretare una cancellazione hardware come se l'utente avesse sollevato normalmente ogni dito.

### Vincolo legacy compositor backend
L'API pubblica `TouchHandle::cancel` cancella la sessione touch aggregata del seat e non accetta un filtro per dispositivo o slot. Non è quindi corretto chiamarla per un dispositivo e lasciare attivi nel registro gli slot degli altri touchscreen.

### Politica implementata
- Se il dispositivo che segnala `TouchCancel` non possiede contatti attivi, l'evento viene ignorato: un cancel tardivo non deve interrompere un altro touchscreen.
- Se possiede almeno un contatto attivo, AureaOS cancella la sessione touch dell'intero seat con `TouchHandle::cancel`.
- Contestualmente vengono azzerate tutte le associazioni fisiche → slot Wayland, comprese quelle degli altri dispositivi.
- I successivi eventi motion/up relativi ai vecchi contatti non trovano più uno slot e vengono ignorati. Un nuovo contatto deve iniziare con un nuovo down.
- La rimozione fisica di un dispositivo riutilizza lo stesso percorso, evitando slot orfani.

Questa scelta interrompe intenzionalmente anche i contatti simultanei degli altri touchscreen. È il compromesso coerente con l'API legacy compositor backend e con il singolo seat Wayland condiviso; non fingiamo di offrire una cancellazione isolata che l'API non consente.

### File e modifiche
- `components/aurea-compositor/src/compositor/touchscreen.rs`: invia il vero evento di cancellazione legacy compositor backend.
- `components/aurea-compositor/src/input/pointing/touchscreen_slots.rs`: aggiunge `clear_all` e il test di reset globale.
- `docs/architecture/INPUT-EVENT-COVERAGE.md`: aggiorna semantica e stato della copertura input.

### Stato di verifica
**Modifica sorgente e documentazione registrate su main; non ancora validate in compilazione o su hardware.** Non sono stati eseguiti build, Cargo check, rustfmt o test locali. Restano obbligatori nella prossima sessione di verifica raggruppata:
1. test del registro slot, inclusi due dispositivi con lo stesso slot fisico;
2. TouchCancel su un device con contatti simultanei su due touchscreen;
3. cancel tardivo da un device senza slot attivi;
4. rimozione dispositivo durante un contatto;
5. riconnessione e nuovo down dopo la cancellazione;
6. verifica del comportamento dei client Wayland che ricevono `wl_touch.cancel`.


## 15. Navigazione desktop da tastiera — 25 novembre 2026

**Scorciatoie predefinite registrate su `main`:**

| Combinazione | Azione | Percorso |
|---|---|---|
| `Super + Ctrl + Left` | Workspace precedente | Compositor `switch_workspace` |
| `Super + Ctrl + Right` | Workspace successivo | Compositor `switch_workspace` |
| `Super + Ctrl + Up` | Overview / Panorama | DesktopInteraction → Shell panel state |
| `Super + Ctrl + Down` | App Exposé | DesktopInteraction → Shell panel state |

La risoluzione richiede esattamente Super e Ctrl; Alt o Shift aggiuntivi fanno rifiutare la combinazione. Le sequenze riconosciute vengono consumate dal filtro tastiera, incluse ripetizioni e rilascio del tasto già intercettato. Le gesture del touchpad restano separate e vengono generate solo dai dispositivi che le supportano.

**Stato reale:** il resolver e il dispatch delle quattro scorciatoie sono implementati; il runtime shell riceve Overview e App Exposé e aggiorna `DesktopPanelState`. I test sorgente coprono la risoluzione delle quattro frecce e l'attivazione del pannello App Exposé. Non esiste ancora una UI grafica finale per Overview/App Exposé: il modello di stato non equivale a una superficie visibile.

**Verifica:** modifiche registrate su `main`; nessuna build, Cargo check, rustfmt o esecuzione test effettuata, in accordo con la verifica raggruppata. La CI e la verifica su hardware restano da eseguire.


## 16. Pointing-device lifecycle bookkeeping — 25 November 2026

- `PointerManager` owns the per-device pressed-button sets and pointer/touchpad preference overrides. The disconnect path first synthesizes releases for any still-pressed buttons, then removes the device's settings and remaining state.
- Outstanding button codes are now sorted before synthetic release delivery, making disconnect behavior deterministic when multiple buttons were held.
- These are source-level tests only. They have not yet been compiled or executed; grouped validation and physical-device testing remain pending.


## 17. Device hot-unplug ordering and identity — 25 November 2026

- `DeviceRemoved` now clears gesture ownership and all compositor-owned state (touch cancellation, held pointer-button releases, interaction engine state, output routing, calibration, slots and per-device preferences) before deleting the device from the pointing-device inventory.
- The backend then removes the applied-touchpad-settings cache and retained libinput handle, followed by touchscreen-capability reconciliation.
- `InputDeviceId` is a deterministic hash of the current kernel input sysname. It is valid as a runtime/session key only; `/dev/input/eventN` numbering is not a persistent hardware identity and must not key durable user profiles.
- Source tests cover ID determinism for equal sysnames and separation for the selected test sysnames. PointerManager tests cover held-button and preference isolation/cleanup. The 64-bit hash is not collision-proof.
- No build, Cargo check, rustfmt, test execution or physical hot-unplug/reconnect test has been run.


## 18. PointerManager lifecycle boundary and reclassification — 25 November 2026

- Device discovery now enters through `Compositor::register_pointing_device`; disconnect enters through `Compositor::disconnect_pointing_device`. Registry mutation methods are crate-private, preventing server dispatch from bypassing manager policy.
- `PointerManager::connect` reconciles stored overrides whenever a device descriptor is refreshed. Touchpad-only settings are removed when a device is no longer a touchpad; pointer overrides are retained only for mouse/touchpad classes. A stale touchpad apply report is also removed on registry reclassification.
- `disconnect_pointing_device` clears active compositor/protocol state before `PointerManager::disconnect` removes per-device preferences, pressed-button bookkeeping and the inventory record. Server-side libinput handles and applied-setting cache are then removed, followed by touchscreen capability reconciliation.
- Added source-level tests for reclassification and disconnect cleanup. No build, Cargo check, rustfmt, test execution or hardware validation has been performed.

## 19. Unsupported pointing-device re-announcement

The `DeviceAdded` path now handles a descriptor transition from a supported pointing kind to an unsupported kind. If the sysname-derived ID is already registered, the compositor performs the same ordered disconnect used by `DeviceRemoved`, clears cached touchpad handles and applied settings, and recalculates touchscreen seat capability. This prevents stale inventory and runtime state when a device is re-announced with changed capabilities. A same-ID disconnect/reconnect regression test verifies that runtime buttons and preferences start clean. Validation remains pending; no build, test execution, or rustfmt was run.

## 20. Reject stale pointing events after hot-unplug

The libinput dispatch path now checks the pointing-device inventory before forwarding pointer motion, pointer buttons, pointer axes, touchpad gestures, and touchscreen contact events. Events delivered after the corresponding device has been removed are ignored, so stale queue entries cannot recreate per-device state or emit protocol input from a disconnected device. Keyboard and tablet-tool paths are intentionally unaffected because they use separate lifecycle paths. No build, tests, or rustfmt were run.

## 21. Audit approfondito — input, dispositivi e scorciatoie (25 novembre 2026)

### 21.1 Quadro generale

L'input non è più soltanto un puntatore dimostrativo: nel compositor esistono dispatch libinput, inventario dei dispositivi, stato per-device, gestione dei pulsanti, touch slot, gesti, routing touchscreen/tablet e filtro delle scorciatoie. La copertura è però disomogenea e non equivale ancora a un'esperienza desktop completa né a una validazione hardware.

### 21.2 Mouse e pointing-device lifecycle

- `server/input/dispatch.rs` inoltra movimento relativo/assoluto, pulsanti e assi verticali/orizzontali solo se il dispositivo è registrato.
- Il percorso relativo applica le preferenze di accelerazione; il percorso pulsanti conserva lo stato per dispositivo e il disconnect sintetizza i rilasci ancora pendenti in ordine deterministico.
- `PointerManager` centralizza inventario, preferenze, stato dei pulsanti e cleanup. La riconciliazione di un dispositivo che cambia classificazione elimina le preferenze non più valide.
- Gli eventi pointing/gesture/touch tardivi dopo la rimozione vengono filtrati tramite inventario.
- I Device ID derivano dall'attuale sysname kernel: sono chiavi runtime, non identità hardware persistenti. Non usarli per profili durevoli.
- DPI vendor-specifici, macro e controlli gaming non sono esposti in modo universale da libinput e non vanno simulati.

### 21.3 Touchpad e gesti

- Le preferenze libinput applicate quando supportate sono tap-to-click, tap-and-drag, scroll a due dita, natural scrolling e disable-while-typing. Ogni opzione restituisce uno stato Applied/Unsupported/Failed.
- I controlli sono capability-aware; un mouse generico o una tavoletta non deve ricevere impostazioni touchpad.
- Le gesture pinch/swipe continuano a essere inoltrate ai client tramite il protocollo Wayland pointer-gestures; alcune gesture sono inoltre interpretate come azioni desktop.
- Profilo predefinito osservato: swipe a tre dita sinistra/destra per workspace, swipe in alto per Overview, swipe in basso per App Exposé, pinch a quattro dita per Overview e hold a un dito per richiesta menu contestuale.
- Le preferenze per-device attuali sono stato runtime. La persistenza durevole legata a un'identità fisica stabile e una UI completa per sensibilità/gesture non sono dimostrate.
- Overview e App Exposé aggiornano lo stato del pannello nella Shell, ma la superficie grafica finale non è ancora dimostrata.

### 21.4 Touchscreen

- Gli slot fisici libinput vengono tradotti in slot univoci per il seat Wayland, evitando collisioni quando due touchscreen usano lo stesso numero di slot.
- Mapping automatico limitato a un solo output; su più monitor è necessaria un'assegnazione esplicita del dispositivo.
- Sono presenti trasformazione per rotazione output, calibrazione, down/motion/up e gestione di TouchCancel.
- legacy compositor backend espone cancellazione touch a livello di seat, non per dispositivo. Se il dispositivo che cancella possiede contatti attivi, AureaOS cancella l'intero seat e azzera tutte le mappature; è una scelta esplicita, non una cancellazione isolata.
- I test sorgente coprono allocazione slot, collisioni tra dispositivi, rilascio e reset globale; non sono ancora stati eseguiti.

### 21.5 Pen tablet e tablet pad

- Il percorso tablet-tool gestisce proximity in/out, movimento, tip down/up, pulsanti, pressione, distanza, inclinazione, rotazione, slider e wheel quando gli eventi libinput li espongono.
- Mapping a output, calibrazione e contenimento della penna nei rettangoli reali degli output sono presenti a livello sorgente.
- I dispositivi tablet-pad sono rilevati nell'inventario, ma legacy compositor backend non espone nel percorso InputEvent esaminato gli eventi dei pad. La presenza del dispositivo non equivale al supporto di ring, strip o tasti pad.
- **Lifecycle TabletTool corretto nel dispatch:** Proximity, Axis, Tip e Button verificano ora la presenza del dispositivo nell'inventario prima di raggiungere il compositor. Gli eventi rimasti in coda dopo `DeviceRemoved` vengono ignorati, evitando la ricreazione di stato tablet/tool per un dispositivo scollegato. La rimozione usa il descriptor registrato in `PointingDeviceService`, non le capability potenzialmente già ritirate dal metadata libinput dell'evento di rimozione. Resta da verificare su hardware il comportamento dei diversi driver durante hot-unplug.
- La rimozione tablet attualmente è avviata in base alle capability ancora visibili su DeviceRemoved; verificare il comportamento quando libinput ha già ritirato metadata e il descriptor tablet non è più ricostruibile.

### 21.6 Tastiera e scorciatoie

- La tastiera Wayland viene inizializzata con XKB; il layout software validato può essere applicato al seat.
- Il filtro intercetta solo le combinazioni globali riconosciute; gli altri tasti sono inoltrati al client con focus. Press, repeat e release di una scorciatoia consumata sono gestiti per non esporre eventi parziali alle applicazioni.
- Attualmente il resolver implementa Super+Ctrl+Left/Right per workspace e Super+Ctrl+Up/Down per Overview/App Exposé.
- Super da solo per Launcher, Alt+Tab, Alt+F4, Super+E/I/S e le altre combinazioni della policy Windows restano pianificate e non devono essere dichiarate operative.
- Le azioni Overview/App Exposé raggiungono il modello Shell, ma la UI visibile è ancora da completare.
- Non esiste ancora una UI utente per personalizzare le scorciatoie.

### 21.7 Punti da verificare prima di dichiarare input completo

1. La semantica di `TouchHandle::motion` è stata verificata sulla documentazione legacy compositor backend: il focus viene impostato soltanto da `down`; il focus passato a `motion` non cambia il destinatario del contatto e può essere usato per il drag-and-drop. Il calcolo `touchscreen_focus(location)` durante motion è quindi intenzionale e non richiede una correzione per preservare il focus.
2. Il dispatch corrente filtra Proximity, Axis, Tip e Button degli eventi TabletTool tramite l'inventario live prima di invocarne gli handler. Rimane da verificare su hardware la sequenza di rimozione con tip/barrel button/proximity attivi.
3. La rimozione tablet usa la classificazione del descriptor registrato prima di consultare le capability ritirate dal payload DeviceRemoved; resta da verificare la sequenza reale di hot-unplug.
4. Verificare il routing absolute-pointer su singolo output e l'assegnazione esplicita multi-output; oggi non va assunto che una tavoletta/touchscreen si mappi automaticamente a più monitor.
5. Verificare persistenza e riapplicazione delle preferenze dopo riavvio, distinguendo i default globali dai profili per dispositivo e senza usare sysname/eventN come identità permanente.
6. Testare press/release, repeat, focus e cambio layout con più tastiere collegate; verificare che la rimozione di una tastiera non lasci tasti/modificatori logicamente premuti.
7. Eseguire test hardware su mouse, touchpad, touchscreen e tablet; i test unitari non dimostrano comportamento reale del firmware/libinput.

### 21.8 Registro audit — input

| ID | Priorità | Elemento | Classificazione | Azione |
|---|---|---|---|---|
| AUD-026 | Alta | Eventi TabletTool tardivi dopo DeviceRemoved | Filtro sorgente presente; test hardware pendente | Verificare unplug durante proximity/tip/barrel press e assenza di stato residuo |
| AUD-027 | Media | Focus touchscreen durante motion | Risolto a livello API: legacy compositor backend fissa il focus al down | Nessuna modifica richiesta; conservare il focus iniziale e usare il focus motion solo per DnD |
| AUD-028 | Media | Preferenze per-device e gesture non hanno ancora persistenza hardware durevole dimostrata | Integrazione mancante | Definire identità persistente, storage e riapplicazione senza sysname |
| AUD-029 | Alta | Tablet-pad inventariato ma senza eventi pad nel percorso legacy compositor backend esaminato | Limite API | Non dichiarare ring/strip/pad buttons; valutare API futura o adapter separato |
| AUD-030 | Alta | Touchscreen/absolute pointer su multi-monitor richiede assegnazione esplicita | Funzionalità parziale | Contratto UI/API di assegnazione per-device e test 1–4 output |
| AUD-031 | Alta | Super/Launcher, Alt+Tab e scorciatoie desktop comuni sono ancora pianificate | Funzionalità mancante | Implementare quando Shell/window activation consumer sono pronti |
| AUD-032 | Alta | Overview/App Exposé aggiornano stato Shell ma non hanno superfici grafiche finali dimostrate | Integrazione UI mancante | Collegare stato pannello a superfici e test end-to-end |
| AUD-033 | Media | Multi-keyboard, key state dopo hot-unplug e focus non verificati su hardware | Non verificato | Test con due tastiere, press/release e rimozione durante tasto premuto |

### 21.9 File esaminati

- `components/aurea-compositor/src/server/input/dispatch.rs`
- `components/aurea-compositor/src/compositor/keyboard.rs`
- `components/aurea-compositor/src/compositor/keyboard_shortcuts.rs`
- `components/aurea-compositor/src/compositor/tablet.rs`
- `components/aurea-compositor/src/compositor/touchscreen.rs`
- `components/aurea-compositor/src/input/pointing/manager.rs`
- `components/aurea-compositor/src/input/pointing/touchpad_settings.rs`
- `components/aurea-compositor/src/input/pointing/touchscreen_slots.rs`
- `components/aurea-compositor/src/input/shortcuts/mod.rs`
- `components/aurea-compositor/src/input/shortcuts/action.rs`
- `components/aurea-compositor/src/input/shortcuts/workspace.rs`
- `components/aurea-compositor/src/input/interaction/profile.rs`
- `docs/architecture/INPUT-EVENT-COVERAGE.md`
- `docs/product/KEYBOARD-SHORTCUT-POLICY.md`

**Esito fase input (checkpoint storico, non stato corrente):** mouse, touchpad, gesture, touchscreen e pen-tablet hanno percorsi sorgente reali. Le lacune hot-unplug tablet-tool e focus touchscreen durante motion riportate qui sono state riesaminate il 19 dicembre 2026: il dispatch corrente filtra Proximity, Axis, Tip e Button verificando l'inventario live prima di chiamare legacy compositor backend; la questione TouchHandle.motion resta da verificare sulla semantica esatta di legacy compositor backend prima di qualsiasi modifica. Tablet-pad, persistenza durevole dei profili per-device, assegnazione absolute multi-output, shortcut desktop principali e superfici Overview/App Exposé restano incompleti. Non sono stati eseguiti build o test.

## 22. Audit approfondito — Shell, finestre e desktop nativo (25 novembre 2026)

### 22.1 Avvio effettivo della sessione

- `aurea-desktop/src/main.rs` avvia la composition root, inizializza diagnostica e carica il layout tastiera.
- `aurea-shell/src/app.rs` crea ShellRuntime, canali display/input/interazioni e il thread proprietario del compositor.
- `aurea-desktop/src/compositor_factory.rs` crea il server Wayland e restituisce il servizio compositor senza avviare client dimostrativi.
- Non viene avviato alcun client grafico dimostrativo: il desktop deve essere disegnato dal compositor nativo.
- Non è stata trovata nella factory una composizione/registrazione di Dock, Launcher, pannelli, Quick Settings o notification center come superfici native. Il fatto che esistano i modelli di stato Shell non prova che esista la relativa UI.

### 22.2 Shell: stato e canali

- `DesktopState` contiene DockState, LauncherState, WorkspaceManager, DesktopPanelState, tema, Night Light, stato Cestino e selezione desktop.
- `ShellRuntime` riceve le interazioni semantiche del compositor e aggiorna il modello per workspace, Overview, App Exposé, Context Menu e selezione.
- Gli eventi DesktopItemActivated vengono conservati nella coda semantica ma non avviano file o applicazioni: il consumer Files/Shell non è collegato.
- Il canale touchpad e il controller display sono collegati alla runtime production path. Il costruttore secondario `with_display_color` continua a creare e scartare il receiver touchpad; evitare di usarlo quando si richiede controllo touchpad.
- `run_event_loop` senza receiver esplicito crea un canale interazioni e scarta il sender: è un percorso di test/uso limitato. Il percorso di produzione usa `run_event_loop_with_interactions`; non sostituirlo accidentalmente.
- Il runtime conserva fino a 32 interazioni pendenti, eliminando la più vecchia quando la coda è piena. Il consumer di presentazione deve svuotare la coda e non trattarla come event log durevole.

### 22.3 Dock, Launcher e pannelli

- DockState implementa le policy Intelligent, AlwaysVisible e AutoHide; il comportamento AutoHide considera bordo, puntatore sopra il Dock e reveal da tastiera.
- Al momento `Intelligent` e `AlwaysVisible` restituiscono entrambi sempre visibile: non esiste ancora una policy intelligente basata su finestre/occlusione. Non presentare Intelligent come comportamento distinto finché non viene implementato.
- LauncherState conserva apertura e query; chiusura azzera la query. Il modello non costituisce una superficie, un catalogo applicazioni o un motore di ricerca.
- DesktopPanelState memorizza una sola richiesta attiva tra Overview, AppExpose e ContextMenu. Le superfici visuali non sono ancora collegate.
- Super da solo per aprire Launcher non è implementato nel resolver globale; il pulsante A del Dock non è dimostrato da una UI attiva.

### 22.4 Finestre Wayland e interazione

- WindowManager conserva toplevel XDG, stato mapped, posizione logica, workspace e stacking order.
- Sono presenti registrazione, mapping, cambio workspace, spostamento tra workspace, raise, posizione e richiesta resize con handshake XDG configure.
- Il click primario su un toplevel lo porta in cima e gli assegna keyboard focus; il click sul desktop vuoto passa al sistema di selezione desktop.
- La scena renderizza le superfici toplevel mappate e il puntatore; il renderer Wayland non equivale ancora a un window manager desktop completo.
- `XdgShellHandler::new_popup` ora conserva il `PositionerState`, calcola la geometria iniziale con `PositionerState::get_geometry()` e invia il primo configure; `reposition_request` aggiorna lo stato e risponde con `send_repositioned(token)`. È il minimo lifecycle protocol-level per permettere ai client di completare configure/commit, non ancora un popup manager completo.
- Il posizionamento corrente non applica ancora `constraint_adjustment` rispetto all'area utile dell'output: popup vicino ai bordi può uscire dallo schermo. `grab` resta intenzionalmente non implementato finché non viene introdotto un `PopupManager` per seat con pointer/keyboard grab coerenti. I popup inoltre non sono ancora raccolti nella scena OpenGL ES né inclusi nell'hit testing.
- Non sono dimostrati controlli grafici di move/resize, maximize, minimize, close, tiling, decorazioni e Alt+Tab. Le API isolate di resize o workspace non provano l'intero flusso interattivo.
- Non è dimostrata una policy completa di activation token/focus-stealing per nuove finestre; il codice evita che il semplice mapping rubi focus a un client già attivo.

### 22.5 Desktop items, Cestino e applicazioni

- Il compositor riceve uno snapshot semantico dei desktop item e può hit-testare File, Folder, Application e Trash.
- La selezione è propagata al modello Shell; il doppio clic genera un intento di attivazione.
- Il percorso OpenGL ES non disegna ancora le icone native desktop e non consuma il flag visuale di selezione: niente icone visibili o highlight può essere dichiarato completato.
- Il servizio Cestino legge lo stato iniziale e lo passa al compositor; watcher, aggiornamenti live, conferme e UI non sono collegati alla composition root.
- Non esistono ancora crate/applicazioni indipendenti Fides o Quaero nel workspace; sono funzionalità pianificate e intenzionalmente differite. Il Launcher mostra ora una superficie di ricerca statica, ma non accetta input e non produce risultati; l'avvio file/applicazioni dal desktop resta mancante.

### 22.6 Registro audit — Shell e desktop

| ID | Priorità | Elemento | Classificazione | Azione |
|---|---|---|---|---|
| AUD-034 | Critica | Factory avviava compositor e Welcome dimostrativo, senza Dock/Launcher/Settings/Quick Settings/Notifications nativi | Storico: Welcome eliminato; superfici shell ancora da integrare | Integrare le superfici native direttamente nella scena AureaOS, senza client desktop fittizi |
| AUD-035 | Alta | XDG popup: configure/reposition iniziali ora gestiti; output constraints, PopupManager/grab, dismiss e rendering/hit-test restano mancanti | Protocollo e presentazione parziali | Integrare PopupManager per seat, constrain su output, scene/render/hit-test e dismiss annidato |
| AUD-036 | Alta | DesktopItemActivated viene accodato ma non consumato; nessun launch service Fides/app | Integrazione servizio mancante | Collegare intent a un servizio applicazioni/file con policy e feedback |
| AUD-037 | Alta | Icone desktop e selezione non sono disegnate nel frame OpenGL ES | Rendering mancante | Collegare raster assets/cache/geometry al frame pass e test visuale |
| AUD-038 | Media | DockMode::Intelligent equivale attualmente ad AlwaysVisible | Policy incompleta | Definire comportamento intelligente o rinominare/limitare l'opzione |
| AUD-039 | Alta | WindowManager non dimostra move/resize interattivo, maximize/minimize/close e Alt+Tab end-to-end | Gestione finestre parziale | Definire request, hit regions, focus, stacking e azioni testabili |
| AUD-040 | Alta | Cestino ha solo stato iniziale; watcher e aggiornamenti live non sono collegati | Integrazione mancante | Collegare servizio notifiche filesystem → API semantica → Shell/compositor |
| AUD-041 | Media | `ShellRuntime::run_event_loop` crea un receiver interazioni con sender scartato | API d'uso ambiguo | Documentare come test-only o rimuovere/limitare il percorso alternativo |
| AUD-042 | Media | Nessun catalogo applicazioni/ricerca Launcher dimostrato | Servizio mancante | Definire registry desktop entry, ricerca e lancio processi |

### 22.7 File esaminati

- `components/aurea-desktop/src/main.rs`
- `components/aurea-desktop/src/compositor_factory.rs`
- `Aurea-Shell/aurea-shell/src/app.rs`
- `Aurea-Shell/aurea-shell/src/runtime.rs`
- `Aurea-Shell/aurea-shell/src/desktop/mod.rs`
- `Aurea-Shell/aurea-shell/src/desktop/dock/mod.rs`
- `Aurea-Shell/aurea-shell/src/desktop/launcher/mod.rs`
- `Aurea-Shell/aurea-shell/src/desktop/panels.rs`
- `components/aurea-compositor/src/window_manager.rs`
- `components/aurea-compositor/src/compositor/pointer_button.rs`
- `components/aurea-compositor/src/xdg_shell.rs`
- `components/aurea-compositor/src/render.rs`
- `docs/architecture/DESKTOP-RENDERING-AND-MEDIA-PIPELINE.md`

**Esito fase Shell/desktop:** i modelli Shell, il lifecycle del compositor, il rendering delle superfici Wayland, il focus/raise al click e una parte della gestione workspace sono presenti. Il prodotto desktop visibile resta però incompleto: la factory ora avvia soltanto il compositor nativo; Welcome è stato eliminato e non va reintrodotto. La shell nativa completa è ancora in costruzione; popup XDG sono ignorati; icone e attivazione desktop non arrivano a un servizio applicazioni; le principali operazioni di window management e le superfici Dock/Launcher/pannelli devono ancora essere integrate. Nessuna modifica al codice, build, rustfmt o test eseguiti in questa fase.

| AUD-043 | Alta | Popup XDG tracciati ma non ancora renderizzati/interattivi | Integrazione parziale | Aggiungere placement vincolato all'output, grab coordinati, scena e hit testing |

## 23. Avanzamento — primo lifecycle XDG popup (25 novembre 2026)

### 23.1 Modifica applicata

- `components/aurea-compositor/src/xdg_shell.rs` ora implementa il configure iniziale di un popup: conserva il `PositionerState`, calcola la geometria protocol-level con `get_geometry()` e invia `send_configure()`.
- Le richieste di reposition aggiornano sia `positioner` sia `geometry` nello stato pending e rispondono con `send_repositioned(token)`.
- Entrambi i percorsi richiedono un nuovo frame per gli output.
- Se l'invio del configure iniziale fallisce, viene registrato un warning e il callback termina senza fingere che il popup sia stato configurato.

### 23.2 Limiti mantenuti espliciti

- `PositionerState::get_geometry()` non applica il constraint adjustment. Serve ancora calcolare il target rectangle relativo al parent e usare `get_unconstrained_geometry()` con l'area utile dell'output.
- `grab` resta intenzionalmente non implementato: non va simulato con un pointer grab isolato. Occorre integrare `legacy compositor backend::desktop::PopupManager`, la gestione dei grab annidati e il ripristino del focus di tastiera/puntatore.
- La scena `RenderScene`, il rendering SHM/OpenGL ES e l'hit testing continuano a includere soltanto i toplevel; i popup non sono ancora visibili né interattivi nel frame.
- Nessuna build, `cargo check`, rustfmt, test o prova hardware è stata eseguita, in accordo con la regola di accumulare le modifiche prima della verifica su Fedora.

### 23.3 Prossima sequenza tecnica

1. Aggiungere un piccolo modulo popup owner nel compositor che usa `PopupManager` di legacy compositor backend per registrazione, relazioni parent/child e grab.
2. Calcolare il rettangolo di constraint nel sistema di coordinate del parent a partire dall'output che contiene il parent; gestire output mancanti senza inventare bounds.
3. Includere popup e relativi surface tree nella scena, nell'ordine corretto sopra il parent, con coordinate globali logiche.
4. Includere popup nell'hit testing e nel focus pointer, rispettando i grab e la chiusura protocol-level.
5. Solo dopo questi passaggi dichiarare completo il supporto popup XDG.

## 24. Avanzamento — registry dei popup XDG (25 novembre 2026)

- Aggiunto `legacy compositor backend::desktop::PopupManager` allo stato del compositor.
- `new_popup` registra il popup come `PopupKind::Xdg`; il commit delle superfici aggiorna il tree parent/child e ripulisce le risorse non più vive.
- La gestione usa l'API di legacy compositor backend e non introduce dipendenze aggiuntive.
- Questo passaggio non abilita ancora grab, rendering, hit testing o constraint rispetto all'output. La registrazione del tree è prerequisito, non completamento del menu.
- Nessuna build, rustfmt, cargo check o test eseguiti.


## 25. Avanzamento — popup XDG nella scena OpenGL ES e nell'hit testing (25 novembre 2026)

- `RenderScene` ora interroga `PopupManager::popups_for_surface` per ogni toplevel e raccoglie anche i surface tree dei popup.
- I popup sono convertiti in coordinate globali logiche usando l'offset restituito da legacy compositor backend e la geometria del popup; il percorso di snapshot SHM li consegna quindi al compositore OpenGL ES, che li ritaglia per ciascun output come le altre superfici.
- Gli snapshot sono ordinati parent prima dei popup: il renderer OpenGL ES disegna in sequenza e il popup deve quindi rimanere sopra la finestra proprietaria. Anche la lista degli identificativi attivi include i popup, così la cache texture non li considera risorse estranee.
- `surface_under` verifica prima i popup (dal più alto/deepest al più basso) e poi il toplevel. I percorsi pointer che usano `RenderScene` ereditano così il nuovo hit testing.
- Restano da implementare e verificare i constraint rispetto all'area utile dell'output, i grab coordinati pointer/keyboard, il dismiss e i test visivi multi-monitor. Non si dichiara ancora completato il menu contestuale.
- Nessuna build, cargo check, rustfmt o test eseguiti.

### XDG popup grabs — 25 novembre 2026

- Il compositor risolve il `WlSeat` ricevuto dal protocollo con `Seat::from_resource`: il grab non viene applicato implicitamente al seat sbagliato.
- Prima di accettare la richiesta verifica che il seat disponga sia di puntatore sia di tastiera; quindi risolve la superficie toplevel radice con `find_popup_root_surface` e delega la validazione del serial e della gerarchia a `PopupManager::grab_popup`.
- Applica `PopupPointerGrab` e `PopupKeyboardGrab` allo stesso serial. I gestori legacy compositor backend mantengono l'interazione nel popup tree, chiudono i popup quando il puntatore esce dal grab e ripristinano il focus radice.
- I popup annidati restano soggetti alla validazione della gerarchia e al serial precedente gestiti da legacy compositor backend.
- Questo è collegamento sorgente verificato rispetto alle API legacy compositor backend. Non è ancora una validazione compilata o runtime. Restano da completare il posizionamento vincolato all'output, la verifica del focus iniziale, i casi di dismiss da tastiera e i test su più monitor.
- Nessuna build, `cargo fmt`, check o test è stata eseguita: le verifiche restano raggruppate su Fedora.

### Output-aware XDG popup placement — 25 novembre 2026

- Aggiunto un modulo dedicato `compositor/popup_placement.rs` per non concentrare la logica geometrica nel gestore di protocollo.
- Il compositor risolve il toplevel radice del popup e la sua posizione globale, quindi identifica il parent effettivo: finestra radice oppure popup genitore. Per i popup annidati usa gli offset della gerarchia mantenuta da legacy compositor backend.
- Il punto di ancoraggio XDG viene convertito in coordinate logiche globali. Il vincolo viene applicato all'output attivo che contiene l'ancoraggio; se l'ancoraggio cade in un gap tra monitor, viene usato l'output che contiene il centro della finestra genitrice. Non viene scelto arbitrariamente il primo monitor.
- I bounds globali dell'output vengono convertiti nello spazio locale della window geometry del parent, come richiesto da `PositionerState::get_unconstrained_geometry`. legacy compositor backend applica quindi gli aggiustamenti XDG flip, slide e resize abilitati dal client.
- La stessa pipeline è usata per il configure iniziale e per `xdg_popup.reposition`; il token di reposition viene confermato dopo aver aggiornato la geometria pendente.
- Se il parent non è più mappato, la gerarchia non è risolvibile, nessun output attivo contiene né l'ancoraggio né il centro del parent, oppure una conversione supera i limiti rappresentabili, si conserva la geometria XDG non vincolata: nessun overflow o monitor inventato.
- Aggiunti test sorgente per conversione global-to-parent e rifiuto dell'overflow. Non eseguiti.
- Nessuna build, `cargo fmt`, check o test è stata eseguita. La verifica resta raggruppata su Fedora.

### Reactive popup reconstraining — 25 novembre 2026

- Aggiunto `PopupPlacementRegistry` per conservare, per ogni popup XDG vivo, l'ultimo `PositionerState` del client. La registry viene aggiornata anche nelle richieste `reposition` e pulita alla distruzione del popup o quando la risorsa non è più viva.
- Il punto usato per scegliere il monitor ora deriva da `PositionerState::get_anchor_point()`, quindi rispetta gli anchor edges effettivi del protocollo invece di approssimare sempre il centro dell'anchor rectangle.
- `reconstrain_reactive_popups` ricalcola i popup per cui il client ha impostato `reactive`. Aggiorna la geometria pendente e usa `send_pending_configure`: legacy compositor backend invia un nuovo configure solo se lo stato è cambiato e applica i vincoli di versione/reactivity del protocollo.
- La riconfigurazione è collegata a: commit di superfici (copre cambi di geometria del parent e dei popup genitori), riconciliazione/riconfigurazione degli output e al nuovo entry point `AureaCompositor::set_toplevel_location` per spostamenti di finestre. Quest'ultimo aggiorna anche membership output e focus del puntatore.
- I popup non reattivi non vengono riconfigurati arbitrariamente: si rispetta il contratto XDG. I popup annidati sono mantenuti in ordine di registrazione, parent prima dei figli; dopo l'ACK/commit del parent la successiva riconciliazione ricalcola anche i figli con la nuova geometria.
- L'API di movimento del compositor è ora il percorso richiesto per futuri move/drag; non esiste ancora un gestore interattivo completo di trascinamento finestre, quindi non va dichiarato completato.
- Nessuna build, `cargo fmt`, check o test eseguiti. Le verifiche rimangono raggruppate su Fedora.
 
### Desktop context-menu dismissal input — 25 novembre 2026

- Esteso il contratto compositor/Shell con `DismissContextMenu`; il canale mantiene anche un flag atomico condiviso per sapere se il menu desktop è richiesto, senza introdurre dipendenze dal modello Shell nel compositor.
- `Esc` viene intercettato solo quando il menu contestuale desktop è aperto. Press, repeat e release seguono il filtro esistente: il tasto viene consumato e non raggiunge l'applicazione. Se il menu non è aperto, Esc continua al client Wayland.
- Un click sinistro sul desktop, un altro pulsante sul canvas, oppure un click sopra una superficie applicativa chiude il menu. Un nuovo click destro sul desktop aggiorna la posizione e mantiene il menu richiesto. I menu contestuali delle applicazioni restano di proprietà dei client.
- La Shell chiude esclusivamente `ContextMenu`; la richiesta di chiusura non elimina Overview o App Exposé.
- Aggiunti test sorgente per stato condiviso, chiusura selettiva e propagazione Shell. Non eseguiti.
- Limite ancora presente: non esiste una superficie grafica del menu né hit-testing delle sue voci; finché non esiste il renderer nativo dei pannelli, il menu è solo stato semantico. Nessuna build, fmt, check o test eseguiti.

### Desktop context-menu geometry contract — 25 novembre 2026

- Aggiunto in `aurea-desktop-api` il modello immutabile `DesktopContextMenuLayout`, con quattro comandi semantici iniziali: crea cartella, usa come sfondo, impostazioni schermo e personalizzazione.
- La geometria è espressa in coordinate logiche, dimensionata a 248 × 160 unità, con righe da 36 e padding verticale da 8. Il posizionamento riusa `DesktopPanelPlacement` per vincolare il menu all'output che contiene il puntatore.
- `command_at` distingue le righe attive dal padding; `contains` identifica l'intero pannello. Aggiunti test sorgente per ordine comandi, bordi output, padding e output troppo piccoli.
- Il contratto è preparatorio: non è ancora collegato allo stato condiviso del compositor, al renderer OpenGL ES o all'esecuzione dei comandi. Nessuna build, fmt, check o test eseguiti.

### Desktop context-menu command handoff — 25 novembre 2026

- I comandi del menu ora espongono etichette italiane canoniche tramite `DesktopContextMenuCommand::label()`, inclusa la dicitura corretta `Usa come sfondo`.
- Esteso il contratto compositor/Shell con `ContextMenuCommandSelected { command }`. Il sender aggiorna lo stato condiviso del menu a chiuso quando il comando viene selezionato.
- ShellRuntime chiude il pannello e conserva l'interazione nella coda semantica per il servizio proprietario dell'azione. Non esegue direttamente operazioni filesystem o impostazioni: il dispatcher dei servizi resta da collegare.
- Aggiunto test sorgente sul passaggio del comando e sulla chiusura del menu. Nessuna build, fmt, check o test eseguiti.


### Context-menu pointer routing and Noto Sans artwork — 25 novembre 2026

- Il sender condiviso conserva ora anche l'ancora logica del menu, non soltanto il flag aperto/chiuso. L'ancora viene azzerata sia alla chiusura sia alla selezione di un comando.
- Il compositor ricostruisce il layout vincolato al monitor che contiene l'ancora. Il click sinistro su una riga invia il comando tipizzato; il padding chiude il menu senza attivare azioni; un click esterno chiude il menu e prosegue nel normale routing desktop/Wayland.
- Press e release del pulsante usato sul pannello vengono consumati dal compositor, evitando che il click raggiunga una finestra sottostante. La selezione del comando chiude il pannello Shell.
- Aggiunte le SVG Light/Dark del menu e lo script host tools/assets/render-context-menu.sh. Scelta tipografica: Noto Sans di Google Fonts, OFL 1.1; font richiesto solo sull'host durante la rasterizzazione, nessuna dipendenza runtime.
- Limite: gli asset RGBA non sono ancora stati generati/ispezionati; RenderScene e OpenGL ES non disegnano ancora il pannello. Il menu è ora predisposto per l'hit-test semantico, ma non è ancora visibile. Nessuna build, fmt, check o test eseguiti.

### Render-scene handoff for the desktop context menu — 25 November 2026

- `RenderScene` now carries an optional immutable `DesktopContextMenuLayout` alongside the desktop and desktop-item snapshots.
- `AureaCompositor::render_scene` reads the shared menu anchor, resolves it against the enabled output layout, and attaches the constrained geometry to each frame scene. Pointer hit testing and visual placement therefore consume the same geometry contract.
- The resolver is shared within the compositor rather than duplicated in the renderer.
- This is scene preparation only: no RGBA asset is loaded into the scene, no texture is bound, and no OpenGL ES overlay draw has been issued. The menu remains invisible until the asset lifecycle and draw pass are connected.
- Noto Sans is loaded from the existing Human Interfaces repository font source by the export script; no separate host font package is required.
- No build, rustfmt, check or tests were run.

### OpenGL ES context-menu overlay — 25 novembre 2026

- La `RenderScene` trasporta layout e tema del menu contestuale; il posizionamento deriva dallo stesso contratto geometrico usato dall'hit-testing.
- `OpenGL ESSurfacePipelineCache` risolve l'asset selezionato tramite `AUREA_HUMAN_INTERFACES_ROOT` (default installato `/usr/share/aureaos/human-interfaces`), lo carica una volta con il loader validante e conserva lo snapshot per il riuso. Le texture vengono caricate nella cache artwork OpenGL ES; nessun accesso al filesystem avviene nel normale draw per frame.
- `surface_compositor` usa la pipeline alpha-blended già esistente per disegnare il pannello dopo le superfici applicative e prima delle superfici cursore e del cursore nativo. Viewport e scissor sono calcolati per output, con origine logica, scala effettiva e clipping multi-monitor.
- Le superfici cursore client sono marcate nei relativi snapshot per non essere coperte dal menu.
- I test sorgente aggiunti coprono scala 1x/2x e monitor non interessati. Non sono stati eseguiti build, rustfmt, check o test; gli RGBA devono ancora essere generati e verificati visivamente su Fedora.


### Aurea Adaptive Graphics runtime selection — 27 November 2026

- AureaAdaptiveGraphics is now connected to the live OpenGL ESContext physical-device inventory. Candidate capabilities come from legacy compositor backend/Ash device enumeration, graphics-queue inspection, OpenGL ES API/feature probing and the device type reported by OpenGL ES.
- Both generic GPU selection and DRM-node-matched selection pass through the same AAG policy. The existing power-saving/performance preference is retained as an ordering hint; software OpenGL ES is ranked after hardware.
- Lavapipe/CPU fallback now uses the AAG policy as well. The selected plan carries the physical-device inventory index so backend initialization can open the exact device chosen by policy.

- The initialized OpenGL ESBackend now retains the exact AAG plan alongside the selected physical-device index and exposes it through selected_graphics_plan(). This makes the active rendering path inspectable by diagnostics and startup reporting rather than inferred from GPU naming or device type.
- OpenGL ES backend initialization now emits one structured startup log with the selected GPU name, reported OpenGL ES API version and AAG path. This is diagnostic output only and does not alter selection.
- The OpenGL ES instance request was lowered from 1.3 to 1.1. OpenGL ES 1.1 provides the core features2 query entry points used for physical-device feature inspection; a OpenGL ES 1.0 physical device can still be enumerated by a 1.1-capable loader. This allows older OpenGL ES implementations to be enumerated and diagnosed; it does not make the current renderer compatible with them.
- Important capability boundary: the current renderer still requires OpenGL ES 1.3 core dynamicRendering and synchronization2, and shader assets are still compiled for OpenGL ES 1.3. No OpenGL ES 1.0–1.2 render-pass backend has been implemented. AAG therefore does not select CompatibilityOpenGL ES in runtime selection. Older GPUs are detected but remain unsupported by the current renderer; Lavapipe is a fallback only when it satisfies the same modern renderer requirements.
- The existing CPU-upload/GBM presentation path is a presentation fallback, not a legacy OpenGL ES rendering backend. These concepts must not be conflated.
- No build, rustfmt, check or tests were run, per the agreed schedule. The source changes require compilation and runtime validation on Fedora before they can be called verified.


### Legacy synchronization groundwork for OpenGL ES compatibility — 27 November 2026

- The shared image-transition helper now records image barriers with the OpenGL ES 1.0 `vkCmdPipelineBarrier` API and legacy stage/access masks. This removes its dependency on Synchronization2, including foreign queue-family release/acquire transitions.
- Batched texture upload, single texture upload and readback staging barriers now use the same legacy command. These resource-transfer operations are shared by both renderer paths and no longer require Synchronization2.
- This is compatibility groundwork, not a completed legacy renderer. Logical-device creation still requires OpenGL ES 1.3 features; graphics pipelines still use `VkPipelineRenderingCreateInfo`, and render scopes still call dynamic-rendering commands. A traditional render-pass/framebuffer pipeline and its shader target are still required before AAG may advertise or select CompatibilityOpenGL ES.
- No build, rustfmt, check or tests were run. The changes are source-level only and must be compiled and exercised on Fedora before being considered verified.


### OpenGL ES async submission e teardown DRM/KMS — 27 novembre 2026

- Il coordinatore DRM espone ora una transizione esplicita di output disabilitato. Può rilasciare il framebuffer corrente soltanto dopo il successo di `DrmSurface::clear()`; se esiste una transazione TEST/READY/PENDING non risolta, la transizione viene rifiutata e l'output resta trattenuto.
- Dopo la conferma del disable, il frame precedentemente corrente viene marcato come rilasciato da KMS e il pool esegue l'acquire OpenGL ES dalla foreign queue con submit e attesa sincrona. Solo dopo il completamento dell'acquire `retire_all()` può unregisterare e distruggere tutte le coppie framebuffer/immagine.
- Restano intenzionalmente in quarantena le risorse per cui il clear KMS fallisce, una transazione atomica è ancora irrisolta, oppure l'acquire OpenGL ES non termina con certezza. Non vengono indeboliti i controlli di disponibilità del registry.
- Aggiunti test del lifecycle puro per disable confermato, transazione irrisolta e disable senza framebuffer corrente. Questi test sono stati aggiunti al repository ma non ancora eseguiti.
- Stato verifica: nessuna build, rustfmt, cargo check o suite test eseguiti in questa sessione; non è disponibile una run CI associata ai commit verificati finora. Il percorso async e quello di teardown restano sotto audit, non dichiarati conclusi.


### OpenGL ES/DRM teardown e submission audit — integrazione 27 novembre 2026

- Il teardown dell'output ora tratta separatamente il pool GBM CPU e il pool OpenGL ES DMA-BUF. Il pool CPU rifiuta la pulizia se il proprio lifecycle KMS conserva un flip/transazione; il suo Drop mette in quarantena le allocazioni ancora correnti o pendenti.
- Il pool OpenGL ES espone l'idoneità all'acquire foreign solo quando la presentazione è risolta, KMS non possiede più l'immagine e non esiste un acquire già pendente. Durante lo shutdown vengono reacquisite tutte le immagini rilasciate da KMS, non soltanto l'ultima immagine corrente, prima di `retire_all()`.
- L'export del sync-file FD dopo una submission asincrona accettata conserva fence e risorse nel frame slot in caso di errore; `ERROR_DEVICE_LOST` attiva il fail-stop e mette in quarantena lo slot.
- I percorsi di allocazione, begin/end/reset dei command buffer propagano `ERROR_DEVICE_LOST` al flag fail-stop. I Drop del command buffer e dello scheduler attivano il fail-stop su qualunque errore di `device_wait_idle`, poiché la completion rimane incerta anche quando l'errore non è device-lost.
- Aggiunto un test per l'idoneità all'acquire foreign nei diversi stati del lifecycle.



### Pending upload OpenGL ES: propagazione device-lost — 27 novembre 2026

- Il lifecycle di `OpenGL ESPendingUpload` ora propaga `ERROR_DEVICE_LOST` da creazione command pool, end-command-buffer, creazione fence e attesa fence al fail-stop condiviso del logical device.
- Un errore di attesa non viene interpretato come completamento: se anche il fallback `device_wait_idle` fallisce, staging, risorse associate, fence/pool e contesto del device restano intenzionalmente in quarantena.
- L'audit ha individuato che il percorso di rimozione fisica del DRM device resta distinto dallo shutdown ordinario: `release_after_device_removal()` rimuove il manager, mentre i pool adottano ancora una strategia conservativa di retention. Non viene introdotto un rilascio forzato finché non è dimostrato l'ordine sicuro tra KMS rimosso, eventuale lavoro GPU ancora in volo e proprietari GBM/OpenGL ES.
- Verifica ancora pendente: nessun build, rustfmt, check o test eseguito; il commit richiede validazione CI/Fedora. L'audit diretto di tutte le distruzioni OpenGL ES e dei rollback parziali continua.


### Quarantena delle letture asincrone e upload — 27 novembre 2026

- Il costruttore di `OpenGL ESPendingUpload` ora mette in quarantena anche staging e risorse trasferite al costruttore quando il device è già in fail-stop o si perde durante creazione del command pool, allocazione o begin del command buffer. In precedenza il solo mantenimento del contesto device non impediva ai parametri posseduti di eseguire i propri Drop.
- `OpenGL ESReadbackSubmission::submit_inner` applica la stessa regola in caso di device-lost durante begin/end del command buffer, reset dopo errore di registrazione o creazione della fence. View sorgente, lease readback, eventuale capture-target e proprietario del device vengono trattenuti; non si restituisce un buffer a un pool quando la sicurezza del device è incerta.
- Il reset del command buffer dopo errore di registrazione non ignora più `ERROR_DEVICE_LOST`.
- Queste correzioni sono state applicate tramite aggiornamenti sorgente su `main`; non sono state compilate né testate localmente. Nessuna run CI è stata osservata per il commit documentale.
- Restano da esaminare i percorsi di rollback delle allocazioni OpenGL ES non asincrone e gli errori di fence status/readback poll, oltre alla conferma dell'ordine di distruzione dei proprietari DRM/GBM dopo hot-unplug.


### Allocazioni OpenGL ES: fail-stop anche nei rollback — 27 novembre 2026

- Le allocazioni di immagini native, immagini condivise e buffer readback propagano ora `ERROR_DEVICE_LOST` al flag fail-stop del logical device.
- I rollback di image/memory e buffer/memory non invocano più `destroy_*` o `free_memory` dopo un errore terminale di device loss: gli handle restano intenzionalmente non rilasciati insieme al device, invece di effettuare chiamate OpenGL ES su un device perso.
- Per errori ordinari diversi da device loss, il rollback continua a liberare le risorse parziali create prima dell'errore.
- Verifica: modifiche sorgente su `main`; nessuna compilazione, formattazione o suite test eseguita. Rimangono da verificare gli altri allocator/rollback e i percorsi di polling delle submission.


### Readback polling e mapping: device loss terminale — 27 novembre 2026

- `OpenGL ESReadbackSubmission::poll` marca ora il logical device come inutilizzabile quando `get_fence_status` restituisce `ERROR_DEVICE_LOST`; il successivo Drop entra quindi nel percorso di quarantena invece di trattare il device come ancora operativo.
- `OpenGL ESReadbackBuffer::read_rgba8` propaga il device-lost sia dal mapping sia dall'invalidazione della memoria. In caso di device loss durante invalidazione non tenta un ulteriore `unmap_memory` sul device perso.
- Questi interventi completano un altro gruppo di errori espliciti nella lettura asincrona, ma non chiudono ancora l'audit generale.

 
### Fedora-first desktop boundary and GLES migration — 29 November 2026

The approved product boundary is recorded in [AureaOS Desktop Platform Architecture](AUREAOS-DESKTOP-PLATFORM-ARCHITECTURE.md). Fedora/Linux owns kernel drivers, firmware, hardware discovery, Mesa/EGL/GLES, input/session infrastructure and system services. legacy compositor backend is the Wayland/Linux compositor integration layer. AureaOS owns the Rust desktop, shell, controls, user-facing functions, window/input policy and scene composition.

Le note sulle vecchie implementazioni di rendering in questo audit sono storiche. Il renderer attivo e approvato è legacy compositor backend GLES2 tramite EGL con presentazione GBM/DRM/KMS. Non è previsto un fallback Pixman o software. È stato rimosso il vecchio percorso renderer personalizzato non registrato; questo non significa che GLES2/EGL sia stato ritirato: legacy compositor backend GLES2/EGL è il percorso grafico attivo.

#### GLES migration source work committed to main

- Added legacy compositor backend `backend_egl` and `renderer_gl` Cargo features to the compositor's native DRM feature set.
- Added `components/aurea-compositor/src/gles.rs`, a small ownership boundary for GBM-backed legacy compositor backend `EGLDisplay`, `EGLContext` and `GlesRenderer`.
- Added `server/gles_lifecycle.rs` and wired per-DRM-device initialization, hotplug, rollback and removal.
- Added the renderer map to `WaylandState`.

#### Important incomplete work

The active frame dispatcher now renders pending outputs through `legacy compositor backendDrmOutput` and the per-device legacy compositor backend GLES/EGL renderer; legacy compositor backend's `DrmCompositor` owns the output swapchain and KMS submission. The old `OpenGL ESOutputScanoutBackend` and `OpenGL ESCpuOutputBackend` source files were unreachable (not registered by `drm.rs`) and have been removed. The migration is still incomplete: `ManagedDrmSurface` and its manager retain legacy presentation/frame-pool bookkeeping for surfaces before handoff, rollback and teardown, and the old OpenGL ES namespace/import/synchronization modules and Cargo dependencies remain. Do not treat those retained legacy resources as an active renderer or as the approved CPU fallback.

#### Historical migration proposal — superseded by the active legacy compositor backend GLES2/EGL path

The following numbered items record the proposal as written during the 29 November migration investigation. They are not current instructions to remove GLES2/EGL. The active renderer is legacy compositor backend GLES2/EGL with GBM/DRM/KMS; retain it and consult the architecture documents for current work.

1. Replace per-output legacy OpenGL ES and CPU-upload pools with legacy compositor backend GBM buffered-surface/swapchain ownership and a single KMS page-flip lifecycle.
2. Render the ordered AureaOS scene through legacy compositor backend `GlesRenderer` into the GBM DMA-BUF target and present it through legacy compositor backend DRM abstractions.
3. Replace the OpenGL ES-specific dispatcher and DMA-BUF feedback lifecycle with renderer-neutral legacy compositor backend GLES capability and feedback handling.
4. Keep unsupported devices on an explicit error path; do not introduce a second renderer without a new product decision.
5. Remove OpenGL ES code, dependencies, shaders, build features, GPU selection logic, diagnostics, tests and stale docs only after all runtime paths have migrated.
6. Align installer preflight and Fedora packages with EGL/GLES capabilities rather than OpenGL ES requirements.

No build, cargo check, rustfmt, tests, ISO generation or physical hardware validation was run for the GLES source changes. CI and visible desktop presentation remain unverified.


## Correzione architetturale grafica — 30 novembre 2026

Questa sezione corregge le descrizioni storiche non più valide. La fonte autorevole è `docs/architecture/AUREAOS-DESKTOP-PLATFORM-ARCHITECTURE.md`: legacy compositor backend GLES2 tramite EGL, GBM e DRM/KMS è il percorso grafico attivo e unico. Non è previsto un fallback software Pixman. È stato rimosso soltanto il vecchio backend renderer personalizzato non registrato, non il percorso legacy compositor backend GLES2/EGL.

Stato effettivo del codice su `main`: il dispatcher attivo invia le scene a `legacy compositor backendDrmOutput`; il presenter legacy compositor backend possiede `DrmCompositor`, allocator GBM ed esportatore framebuffer, con completamento del frame associato al VBlank del CRTC corrispondente. La scena GLES include superfici Wayland, wallpaper, puntatore nativo, menu contestuale, selezione desktop e artwork del Dock/Launcher. La CI Fedora 45 e DRM/GLES è verde sul commit desktop indicato, ma la presentazione fisica e il boot ISO restano da verificare.

Le sezioni precedenti che descrivono OpenGL ES, CPU readback o direct scanout vanno lette come inventario storico del codice esistente, non come decisioni di architettura approvate. Non cancellare dettagli d'inventario finché il percorso sostitutivo non è stato integrato e verificato.



## Rimozione del lifecycle KMS custom non raggiungibile — 30 novembre 2026

Dopo il trasferimento della proprietà KMS a `legacy compositor backendDrmOutput`, è stato completato un secondo audit dei riferimenti:

- Rimossi da `drm.rs` i moduli `presentation`, `presentation_backend`, `frame_coordinator`, `gpu_frame_resource` e `gpu_frame_resource_registry`.
- Eliminati i relativi file sorgente e i test che esercitavano il vecchio modello custom TEST_ONLY/commit/page-flip e la sua proprietà esterna delle immagini.
- Rimosso il modulo di test legacy dalla suite unitaria e cancellati anche i test del frame coordinator non più registrati.
- Il percorso di presentazione runtime rimane `legacy compositor backendDrmOutput` / `legacy compositor backendOutputRegistry`; i moduli rimossi non avevano più call site nel percorso runtime attivo. I loro ultimi riferimenti erano il vecchio adapter, i test dedicati e il vecchio albero OpenGL ES non registrato.

Non sono stati rimossi i componenti ancora necessari: `DrmSurfaceManager` conserva discovery, CRTC allocation prima del handoff, trasferimento della superficie, recovery in caso di costruttore legacy compositor backend fallito, cleanup KMS controllato e release dopo rimozione fisica confermata.

**Limiti:** questa eliminazione non certifica ancora la rimozione dell'intero albero `src/OpenGL ES/`, né la chiusura della transazione logica/fisica dei cambi modalità. La CI va osservata sui commit di questa pulizia; nessuna validazione su monitor fisico o ISO è implicata.



## Stato autorevole dopo rimozione OpenGL ES — 30 novembre 2026

La precedente sezione di migrazione che descriveva l'adattatore GLES come non attivo e il manager DRM come proprietario di pool/presentazione è superata. La verifica del sorgente corrente su `main` conferma:

- `server/rendering.rs` usa il dispatcher legacy compositor backend GLES e `legacy compositor backendDrmOutput` per gli output registrati.
- legacy compositor backend `DrmCompositor` possiede swapchain GBM, export framebuffer, composizione e submission KMS; `legacy compositor backendOutputRegistry` instrada il VBlank al presenter che possiede il CRTC.
- `DrmSurfaceManager` conserva soltanto superfici native prima del handoff, allocazione CRTC, metadati di recovery, ricreazione dopo fallimento del costruttore legacy compositor backend, cleanup KMS controllato e release dopo rimozione fisica confermata.
- Sono stati eliminati i moduli custom KMS non raggiungibili e l'intero albero `components/aurea-compositor/src/OpenGL ES/`, insieme ai test OpenGL ES non registrati e agli shader GLSL OpenGL ES. Il tree Git corrente non contiene più tali percorsi.
- Il workflow `Rust CI` ha già corretto la prima formattazione fallita; la run associata al commit `00c787e` deve completare build/test, audit dipendenze e compatibilità media prima di dichiarare verde l'intero blocco.

Restano aperti: transazione atomica tra candidato logico OutputManager e modeset fisico confermato a VBlank; test/hardware per DRM/KMS, hotplug e VT pause/resume; integrazione del passaggio colore Night Light in GLES. Non è previsto un percorso Pixman. La CI non dimostra presentazione visibile su hardware.



## CI green after GLES-only source cleanup — 30 novembre 2026

La run `46511207941` sul commit `50347be9f6d452618f57a3f168a2068f954407fd` è conclusa con successo per tutti i job. Sono passati formattazione, audit sicurezza dipendenze, build/test workspace Fedora 45 con feature DRM/GLES e compatibilità media/desktop nativa Fedora 45.

Il tree sorgente del compositor non contiene più `src/OpenGL ES/`, gli shader OpenGL ES, il selettore di presentazione OpenGL ES, il lifecycle KMS custom o gli helper CPU-upload GBM ritirati. La presentazione attiva è di proprietà legacy compositor backend GLES2/EGL.

La CI verde non certifica un'immagine ISO avviabile né la presentazione visibile su monitor fisico. Rimangono da completare il confine transazionale tra configurazione logica degli output e conferma del modeset fisico a VBlank, oltre alla validazione hardware di hotplug, VT pause/resume e scanout.


### 30 novembre 2026 — KMS cleanup ownership

The pre-handoff `DrmSurfaceManager` no longer performs KMS disable operations and has no KMS-effecting destructor. It stores native surface ownership, CRTC reservations and the recovery metadata needed to reconstruct a surface if legacy compositor backend consumes it and its presenter constructor fails. Explicit cleanup now lives in the server lifecycle module `drm_surface_lifecycle.rs`, which retains entries whose KMS disable fails. Once a surface is handed to legacy compositor backend, only `legacy compositor backendOutputRegistry` and the legacy compositor backend GLES `DrmCompositor` own its presentation teardown. This removes competing KMS lifecycle behavior without losing the constructor-failure recovery path.


**CI verification (2026-11-30):** workflow `46513898787` on commit `9c8f93659d1efffe6ee678190873be4e73f111ae` passed all four jobs, including formatting, Fedora 45 workspace checks/tests, compositor DRM+GLES checks/tests, native media/desktop compatibility and the dependency security audit. Hardware scanout and ISO boot remain outside this CI result.


## Stato operativo aggiornato — 3 dicembre 2026 — Dock e Launcher

### Codice presente su main

- `Aurea-Shell/aurea-shell/src/desktop/dock/`: modello Dock suddiviso in moduli per aspetto, movimento, layout, gestione, sezioni, quick launch, running apps, stato sistema, Quick Settings e anteprime. Il modello non equivale a una UI completa.
- `Aurea-APIs/aurea-desktop-api/src/desktop/dock/mod.rs`: contratto di presentazione Dock e controller condiviso Shell/compositor.
- `Aurea-Shell/aurea-shell/src/desktop/launcher/mod.rs` e `runtime.rs`: stato open/close e aggiornamento del flag condiviso dopo le interazioni.
- `components/aurea-compositor/src/render.rs`: snapshot scena con stato Launcher.
- `components/aurea-compositor/src/drm/legacy compositor backend_output/artwork.rs` e `legacy compositor backend_output.rs`: artwork GLES per Dock, mark Aurea e pannello Launcher; il pannello è ancorato al mark e si estende verso destra.

### Specifica visiva attuale

- Dock a larghezza output, flottante, con mark Aurea sovradimensionato.
- Launcher ampio, ancorato alla A e sovrapposto alla Dock; la A deve restare in primo piano.
- Materiale condiviso: superfici neutre Light `#F3F3F3` e Dark `#202020`, opacità base 78%, bordo tenue adattato al tema.
- Raggio angoli 12 logical px, uguale per Dock e Launcher. Ombra Launcher soltanto traslata, senza espandere il raggio.
- Motion desiderata: breve, sobria, ispirata a macOS, emergenza dalla A con dissolvenza e minimo scale/translation; inversione senza salto, nessun bounce. È una decisione di design, non codice runtime completato.

### Lacune e verifica

Launcher: è presente una superficie grafica statica per la ricerca e le intestazioni delle sezioni, ma non sono presenti input, risultati, griglia applicazioni, Quaero, focus/keyboard navigation, focus restoration o hit testing completo per i contenuti. Quaero e Fides restano applicazioni pianificate, non sviluppate. Dock: mancano la UI completa delle tre zone, icone/azioni, app in esecuzione, preview, stato servizi e Quick Settings reali. Visibilità Intelligent/Auto-hide deve essere verificata end-to-end.

Commit artwork di riferimento: `01a2388`, `bcdc24c`, `14a8cb9`, `f1f1cef`, `48380fa`, `3c6c65f`, `442f419`. Per questo blocco non risultano eseguiti rustfmt, Cargo build/test, nuova CI, build ISO o prova su monitor fisico. Prima di dichiarare completato il blocco occorre una verifica raggruppata e poi una prova reale sulla macchina target.


## Stato operativo aggiornato — 7 dicembre 2026 — Tiling, trascinamento e anteprima GLES

### Codice presente su main

- `components/aurea-compositor/src/compositor/window_move_grab.rs`: grab dedicato per Alt + clic sinistro su una finestra gestita, con soglia di attivazione, conservazione dell'offset del puntatore e gestione del rilascio.
- `components/aurea-compositor/src/compositor/pointer_button.rs`: installazione del grab soltanto quando il puntatore non è già occupato; popup, resize e drag-and-drop delle applicazioni non vengono sostituiti.
- `components/aurea-compositor/src/window_manager.rs`: stato floating per singola finestra. Una finestra staccata dal tiling resta esclusa dal successivo layout automatico; un drop di divisione la riaggancia al tiling.
- `components/aurea-compositor/src/input/shortcuts/` e `compositor/keyboard_shortcuts.rs`: `Super+Ctrl+Shift+Freccia sinistra/destra` sposta la finestra attiva al workspace precedente/successivo, senza cambiare il workspace visualizzato.
- `components/aurea-compositor/src/tiling/drag.rs`: snapshot immutabile della geometria di anteprima e transizione di opacità d'ingresso.
- `components/aurea-compositor/src/gles/drag_preview.rs`: texture GLES riutilizzabile per riempimento traslucido blu Fluent e bordo delle zone di aggancio.
- `components/aurea-compositor/src/render.rs`, `compositor/rendering.rs` e `server/event_loop.rs`: trasporto del preview nello snapshot di scena e richiesta di frame per la breve animazione d'ingresso.
- `components/aurea-compositor/src/drm/legacy compositor backend_output.rs`: composizione dell'overlay sopra le superfici e sotto il cursore nativo.

### Comportamento implementato nel sorgente

- Alt + trascinamento stacca la finestra dal layout automatico.
- Il rilascio vicino ai bordi propone una zona di snap.
- Il rilascio sopra un'altra finestra propone una divisione in due aree.
- L'anteprima è resa con materiale blu traslucido, contorno e dissolvenza d'ingresso.
- Il rendering usa la scala e l'origine logica del singolo output; la texture è mantenuta nel cache locale del renderer.

### Stato di verifica

Le modifiche sono state pubblicate su `main`. Per esplicita indicazione operativa non sono stati eseguiti rustfmt, Cargo check/build/test, CI, build ISO o prove hardware. Il comportamento descritto è quindi implementato nel sorgente ma non ancora verificato a runtime. Il trasferimento esplicito della finestra attiva tra i quattro workspace è ora associato alle scorciatoie `Super+Ctrl+Shift+Freccia sinistra/destra`. Resta da completare e rifinire l'interazione completa tra layout manuali, floating e riaggancio automatico.

## Stato operativo aggiornato — 7 dicembre 2026 — Controlli rapidi del tiling

### Codice presente su main

- `components/aurea-compositor/src/input/shortcuts/action.rs`: azioni semantiche separate per aumento/diminuzione proporzione master, cambio orientamento e ripristino del rapporto bilanciato.
- `components/aurea-compositor/src/input/shortcuts/workspace.rs`: associazioni dedicate `Super+Ctrl+Alt+Freccia`, senza sovrapporsi alla navigazione workspace `Super+Ctrl+Freccia` o al trasferimento finestre `Super+Ctrl+Shift+Freccia`.
- `components/aurea-compositor/src/compositor/keyboard_shortcuts.rs`: applicazione delle preferenze al workspace attivo attraverso le API di tiling già esistenti; ogni modifica aggiorna il layout e mantiene separati i quattro workspace.

### Comandi disponibili

- `Super+Ctrl+Alt+Freccia destra`: aumenta la proporzione dell'area master di 5 punti percentuali, fino a 90%.
- `Super+Ctrl+Alt+Freccia sinistra`: riduce la proporzione di 5 punti percentuali, fino a 10%.
- `Super+Ctrl+Alt+Freccia su`: inverte l'orientamento dello split manuale.
- `Super+Ctrl+Alt+Freccia giù`: ripristina il rapporto master 50/50.
- Le preferenze sono applicate al workspace attivo e conservate indipendentemente negli altri workspace. Il motore automatico continua a scegliere il proprio rapporto in base alla geometria del monitor; il rapporto manuale è quello modificato da queste scorciatoie.

### Stato di verifica

Le modifiche sono state pubblicate su `main`. Per la regola operativa concordata non sono stati eseguiti rustfmt, Cargo check/build/test, CI, build ISO o prove hardware. I comandi sono quindi presenti nel sorgente ma non ancora verificati a runtime. Il ridimensionamento diretto trascinando il divisore tra finestre resta un blocco distinto da implementare.

## Decisione di prodotto — Overview COSMIC-inspired e gruppi tabbed nel tiling — 7 dicembre 2026

### Esperienza approvata

- **Desktop Overview (`Super+Tab`)**: panoramica simultanea dei quattro workspace, rappresentati come schede/colonne con anteprime delle finestre e struttura dei tile visibile. Selezionare un workspace lo attiva; selezionare una finestra apre il workspace corretto e le assegna il focus.
- **App Exposé (`Super+Ctrl+Down`)**: schede di tutte le finestre mappate nel workspace attivo, incluse le finestre inattive che fanno parte di gruppi tabbed.
- **Gruppi tabbed**: un singolo tile può contenere più finestre. Una sola scheda è attiva e visibile; le altre mantengono lo stato. La barra schede mostra icona applicazione e titolo finestra. È possibile cambiare scheda da tastiera o puntatore, aggiungere una finestra trascinandola sul gruppo e staccarla trascinando la scheda fuori.
- **Coerenza**: Alt+Tab resta il cambio rapido tradizionale; Launcher, Overview e App Exposé hanno responsabilità distinte. Gruppi e layout appartengono al compositor e sono isolati per workspace; Shell presenta anteprime e controlli senza duplicare la geometria.

### Stato del codice

- Le azioni semantiche `ShowOverview` e `ShowAppExpose` e lo stato dei pannelli Shell sono già presenti.
- La presenza dello stato pannello non equivale a una Overview/App Exposé graficamente completa: anteprime, schede interattive, selezione, focus restoration e drag tra workspace devono ancora essere implementati.
- Il tiling attuale dispone di modalità e ordine delle finestre, ma non di un nodo di gruppo tabbed con membership, active member, tab bar e operazioni di attach/detach complete.
- La specifica di prodotto e la roadmap sono state aggiornate per fissare il comportamento prima di introdurre i modelli runtime.

### Sequenza di implementazione

1. Modello compositor di tile/group con identificatori stabili, membership, active tab e workspace ownership.
2. API Shell/compositor per creare gruppo, aggiungere/staccare finestre e attivare un membro.
3. Rendering GLES della tab bar e hit testing coerente con il focus.
4. Overview dei quattro workspace con anteprime e drop target.
5. App Exposé con cards, selezione tastiera/puntatore e ripristino del focus.
6. Integrazione drag-and-drop tra gruppi e workspace, rispettando XDG configure e finestre transitorie.

Non è stata eseguita validazione automatica o runtime per questa decisione documentale.

## Implementazione — modello compositor dei gruppi tabbed — 7 dicembre 2026

### Codice aggiunto

- `WindowManager` ora possiede una raccolta di `TilingTabGroup` con ID monotono, workspace proprietario, membri ordinati e membro attivo.
- La creazione richiede due finestre distinte, mappate, non flottanti e appartenenti al workspace attivo. Una finestra non può appartenere a due gruppi.
- Sono disponibili operazioni separate per aggiungere una finestra non raggruppata, attivare un membro e staccare un membro. Un gruppo con meno di due membri viene dissolto.
- La rimozione delle finestre non più vive o mappate ripulisce i riferimenti e sceglie un nuovo membro attivo quando necessario.
- Lo spostamento di una finestra verso un altro workspace la rimuove dal gruppo precedente.
- `AureaCompositor` espone API per creare gruppi, aggiungere finestre, attivare una scheda con trasferimento del focus, staccare finestre e ottenere snapshot dei gruppi del workspace attivo.

### Limiti espliciti del blocco

Questo è il modello dati e il primo contratto compositor, non ancora l'esperienza completa. Le finestre del gruppo non sono ancora composte in un singolo tile visivo; la tab bar, le miniature, l'hit testing delle schede, l'attivazione da Overview/App Exposé e il drag-and-drop verso i gruppi restano da collegare. Non dichiarare i gruppi tabbed pronti all'uso finché queste parti non sono implementate.

Nessun test, build, cargo check, CI o sessione grafica è stato eseguito.


## Implementazione — gruppi tabbed integrati nel tiling e nella scena — 7 dicembre 2026

Il secondo blocco collega il modello dei gruppi al layout e alla composizione Wayland:

- Il calcolo del tiling riceve un solo membro per gruppo: quello attivo. Un gruppo occupa quindi una singola tessera logica.
- Quando il compositor applica la geometria alla tessera, invia la stessa posizione e dimensione XDG a tutti i membri del gruppo. Il cambio di scheda non provoca salti geometrici tra finestre.
- La scena di rendering usa un iteratore dedicato che include soltanto il membro attivo di ogni gruppo. L'iteratore completo delle finestre mappate resta disponibile per focus, gestione e future viste Overview/App Exposé.
- Creazione e aggiunta di membri richiedono ora il ricalcolo del tiling e l'aggiornamento dei frame; l'attivazione di una scheda cambia il membro visibile e trasferisce il focus tramite l'API compositor già introdotta.

Questo blocco realizza la semantica fondamentale di una tessera tabbed, ma non ancora la barra delle schede: disegno GLES della tab strip, icone/titoli, hit testing e input del puntatore restano da implementare. Anche Overview e App Exposé complete restano attività successive.

Non sono stati eseguiti test, formattazione, build, cargo check, CI o build ISO, in linea con la richiesta di proseguire aggiungendo codice senza test intermedi.


## Implementazione — prima presentazione GLES e selezione delle schede — 7 dicembre 2026

Il blocco aggiunge il primo livello visivo e interattivo dei gruppi tabbed:

- WindowManager espone geometria del gruppo, numero membri e indice della scheda attiva come snapshot immutabile.
- RenderScene cattura questi dati per il frame corrente, senza trasferire responsabilità di layout al renderer.
- Un modulo autonomo gles/tab_strip.rs prepara materiali GLES2 locali al renderer e compone una barra compatta con indicatore della scheda attiva.
- legacy compositor backend_output.rs inserisce le barre sopra le superfici applicative e le anteprime di trascinamento, mantenendo il cursore nativo al livello superiore.
- Il hit testing del puntatore divide la barra in segmenti uguali e individua la scheda corrispondente; il click primario attiva il membro e trasferisce il focus tramite l'API compositor.

Limiti rimasti: la barra attuale visualizza fondo e indicatore, ma non ancora titolo e icona; il drag per staccare o riordinare le schede, le animazioni, la gestione di titoli lunghi e l'accessibilità da tastiera devono ancora essere aggiunti. L'area della barra è sovrapposta alla parte superiore della finestra: una successiva rifinitura dovrà riservare spazio al contenuto invece di coprirlo.

Nessun test, rustfmt, build, cargo check, CI o build ISO è stato eseguito.


## Window chrome — Fluent caption controls — 7 December 2026

The shared window chrome follows familiar Windows caption conventions: Minimize, Maximize/Restore, Close, aligned at the top-right. Human Interfaces now maps `window-minimize` to Fluent Subtract, `window-maximize` to Fluent Maximize, `window-restore` to Fluent Window and `window-close` to Fluent Dismiss; the missing Subtract SVG variants were added with Microsoft provenance retained.

The compositor now has per-window minimized state, saved pre-maximize geometry, minimize/restore/maximize/restore/close APIs, output-work-area maximize sizing, and XDG handlers for client maximize, unmaximize and minimize requests. Minimized windows are excluded from the visible scene and normal tiling; maximized windows are excluded from normal tiling until restored. Close uses the standard XDG close event.

The actual caption bar rendering, clickable button hit regions, hover/pressed feedback, title/icon presentation, Dock running-app restore entry and end-to-end user interaction are still pending. This is a functional state/API foundation, not a finished visible window frame. No tests, build, cargo check, CI or ISO build were run.


## Window chrome follow-up — Dock restore bridge — 7 December 2026

The compositor now exposes minimized-window snapshots with their workspace identities. The Dock-facing restore operation can locate a minimized surface, switch to its owning workspace, restore it, raise it, refocus it and request a new frame. Minimized surfaces remain alive and are omitted from normal scene composition and tiling. The minimize action remains compositor-owned (it is not an XDG toplevel request); client-requested maximize/unmaximize continue through XDG shell handling.

The visible shared caption bar and its pointer hit map are still not complete. Fluent symbols are registered semantically, but the GLES title-bar asset loader and rendered controls must be implemented before the buttons appear on screen. No tests, build, cargo check, CI or ISO build were run.


## Implementazione — prima barra interattiva delle finestre — 7 dicembre 2026

Il compositor acquisisce ora la geometria della caption nella scena immutabile e usa il modulo autonomo `gles/window_chrome.rs` per comporre una barra superiore di 36 pixel logici e le tre aree di controllo in alto a destra. Il hit testing individua la finestra gestita più alta sotto il puntatore e instrada Minimize, Maximize/Restore e Close tramite l'evento XDG standard. Lo stato minimizzato resta associato al workspace e il bridge compositor per il ripristino dal Dock è già disponibile.

I glifi raster correnti sono segnaposto geometrici e **non sono ancora i file Fluent ufficiali**. Il catalogo semantico e gli SVG upstream sono presenti, ma l'esportatore SVG→RGBA e gli asset runtime devono ancora essere collegati. Restano da aggiungere titolo testuale, stati hover/pressed/focus e un contratto di decorazione/inset che riservi correttamente l'area della caption rispetto al contenuto client. Nessun test, rustfmt, build, cargo check, CI, ISO o verifica runtime è stato eseguito.


## Finestra — titolo XDG e sorgenti Fluent — 7 dicembre 2026

La scena di rendering acquisisce ora il titolo XDG dalla struttura dati pubblica di legacy compositor backend `XdgToplevelSurfaceData`. Il modulo GLES rasterizza il titolo tramite l'helper tipografico Noto Sans già presente e conserva le texture per renderer. È stato aggiunto lo script host Fedora `tools/assets/render-window-chrome-symbols.sh`, che esporta i quattro simboli Fluent ufficiali Subtract, Maximize, Window (ripristino) e Dismiss in RGBA8 premoltiplicato per temi chiaro e scuro.

Lo script e la documentazione sono su GitHub; gli asset RGBA non sono ancora stati generati né collegati alla cache runtime. I glifi mostrati restano quindi provvisori. Restano da completare limite rigido della cache dei titoli, stati hover/pressed, trascinamento dalla barra e negoziazione/inset delle decorazioni. Nessun test, rustfmt, build, cargo check, CI, ISO o verifica runtime è stato eseguito.


## Aggiornamento di manutenzione — 10 dicembre 2026

Questo libro è stato baselined il 25 novembre 2026 e contiene checkpoint operativi datati che non devono essere interpretati automaticamente come stato corrente. Le istruzioni sui branch temporanei e l'eccezione Aurea Terminal su `feature/aurea-terminal-development` riportate nei checkpoint del 10 dicembre sono state superate l'11 dicembre: `main` è l'unico ramo di lavoro e tutte le modifiche correnti vengono effettuate direttamente lì.

Il desktop AureaOS è stato osservato in esecuzione su Lenovo nella sessione del 7–8 dicembre. Restano aperti i problemi di interazione del menu contestuale, tap singolo touchpad, Launcher, Dock e verifica tiling. Aurea Terminal ha completato più blocchi backend (sessioni, schede, preferenze, Clipboard condivisa, comandi e scorciatoie); l'interfaccia nativa e il dispatch UI non vanno considerati completati. La verifica integrata del blocco Terminal è stata rinviata a dopo il completamento dell'implementazione, secondo la decisione operativa corrente.

Prima di usare una sezione storica per prendere decisioni, verificare data, branch e commit a cui si riferisce. Non sovrascrivere i fatti storici: aggiungere una nota datata e aggiornare la specifica autorevole quando una decisione o lo stato corrente cambiano.
