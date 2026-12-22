# Architettura Aurea Input

**Decisione architetturale — 21 dicembre 2026**  
**Stato:** approvata; migrazione progressiva in corso. `MouseManager`, `MouseButtonManager`, `MouseScrollManager`, `MouseAccelerationManager` e `MouseShakeManager` sono già estratti nel crate `aurea-input`; inventario e adapter compositor restano in migrazione.  
**Ambito:** mouse, touchpad, touchscreen, penne e Tablet Pad (Wacom e dispositivi compatibili).

## Obiettivo

Aurea Input è il sottosistema proprietario di AureaOS per scoperta, identità, capacità, eventi, configurazione, profili e lifecycle di tutte le periferiche di puntamento e interazione.

Il core e il backend Linux di Aurea Input non dipendono da Smithay, dai suoi tipi o dal suo event loop. L'obiettivo finale è eliminare Smithay completamente. Durante la migrazione, il compositor può mantenere un ponte temporaneo verso il seat e i gestori Wayland esistenti; tale ponte resta confinato al compositor, non entra nel servizio Input e viene eliminato quando il compositor nativo AureaOS sarà pronto.

Non si riscrivono i driver Linux e non si duplicano i protocolli hardware già gestiti dal kernel o da libinput. Il backend Linux iniziale usa kernel input/evdev, udev e libinput; il contratto interno di Aurea Input resta indipendente da questi dettagli.

## Regole non negoziabili

1. Un solo proprietario delle politiche input: Aurea Input.
2. Un manager coordinatore, con manager specializzati per famiglia e servizi piccoli con una responsabilità ciascuno.
3. Il core e le API pubbliche non importano tipi Smithay, libinput, udev o Wayland.
4. Mouse, touchpad, touchscreen, penna e Pad hanno modelli evento distinti. Non appiattire pressioni fisiche, tasti, cambi di modalità, ring, strip, contatti touch e gesture in un evento generico.
5. Le capacità osservate dal dispositivo e dal backend attivo sono l'autorità runtime. I database di modello arricchiscono i metadati, ma non possono inventare capacità o eventi.
6. Preferire dati e protocolli ufficiali del produttore quando esistono, sono identificabili per modello e hanno uno schema/documentazione verificabili. Conservare file originali, provenienza, versione, licenza e hash; non riscriverli o normalizzarli distruttivamente.
7. Non esiste un formato XML universale per le periferiche. Un XML è importabile solo tramite un adapter specifico del produttore/prodotto e una versione di schema riconosciuta. Non chiamare “ufficiale” un file community o applicativo.
8. Se il produttore non pubblica un file utilizzabile, usare gli standard Linux/HID e i database upstream appropriati; non fabbricare un XML che sembri provenire dal produttore.
9. Le impostazioni utente AureaOS restano separate dai dati hardware del produttore. Le calibrazioni e le preferenze non sovrascrivono il descriptor o le capacità fisiche.
10. Tutte le operazioni devono gestire hotplug, disconnessione, riattivazione della sessione, identità stabile e cleanup senza eventi residui.

## Posizione nel sistema

Per il backend Linux iniziale:

```text
Hardware
  -> kernel drivers / HID / evdev
  -> udev discovery + libinput backend
  -> Aurea Input Core
       -> Device Manager
       -> Mouse Manager
       -> Touchpad Manager
       -> Touchscreen Manager
       -> Tablet Manager (Pen + Pad)
       -> Gesture / Mapping / Calibration / Profile services
  -> Aurea Input API
  -> AureaOS Input Event API
  -> AureaOS Compositor Input Router
  -> AureaOS Wayland seat + protocols
  -> client applications

Durante la transizione, il compositor attuale può usare un adapter temporaneo per consegnare gli eventi al seat Smithay. Questo percorso è esclusivamente transitorio e non fa parte dell'architettura finale.
```

Aurea Input viene inizializzato dal bootstrap della piattaforma e posseduto dal servizio AureaOS, non distribuito in campi e funzioni del compositor. Il backend Linux traduce gli eventi libinput e le notifiche udev in eventi tipizzati AureaOS. Il compositor nativo consuma tali eventi e li instrada al proprio seat e ai protocolli Wayland. Il bridge Smithay esistente è temporaneo e non deve diventare una dipendenza del servizio.

Le applicazioni usano le API pubbliche appropriate; non aprono direttamente i device node e non parlano con libinput.

## Struttura del crate

Il crate di destinazione è `Aurea-Platform/aurea-input`. La struttura è intenzionalmente suddivisa in file piccoli:

```text
aurea-input/
  Cargo.toml
  src/
    lib.rs
    mouse.rs
    mouse_acceleration.rs
    mouse_buttons.rs
    mouse_scroll.rs
    mouse_shake.rs
    manager.rs
    error.rs
    core/
      mod.rs
      runtime.rs
      lifecycle.rs
      capabilities.rs
      identity.rs
      timestamps.rs
    api/
      mod.rs
      device.rs
      events.rs
      settings.rs
      subscriptions.rs
    events/
      mod.rs
      common.rs
      mouse.rs
      touchpad.rs
      touchscreen.rs
      tablet_tool.rs
      tablet_pad.rs
      tablet_ring.rs
      tablet_strip.rs
      keyboard.rs
    devices/
      mod.rs
      descriptor.rs
      registry.rs
      discovery.rs
      hotplug.rs
    backend/
      mod.rs
      linux/
        mod.rs
        udev.rs
        evdev.rs
        libinput.rs
        hidraw.rs
        capabilities.rs
    mouse/
      mod.rs
      manager.rs
      buttons.rs
      scroll.rs
      acceleration.rs
      profiles.rs
      settings.rs
    touchpad/
      mod.rs
      manager.rs
      taps.rs
      clicks.rs
      scrolling.rs
      gestures.rs
      palm_rejection.rs
      settings.rs
      profiles.rs
    touchscreen/
      mod.rs
      manager.rs
      contacts.rs
      slots.rs
      calibration.rs
      transforms.rs
      monitor_mapping.rs
      profiles.rs
    tablet/
      mod.rs
      manager.rs
      pen/
        mod.rs
        tools.rs
        axes.rs
        pressure.rs
        tilt.rs
        rotation.rs
        eraser.rs
        buttons.rs
        calibration.rs
      pad/
        mod.rs
        buttons.rs
        mode_groups.rs
        modes.rs
        lifecycle.rs
      ring.rs
      strip.rs
      mapping.rs
      profiles.rs
      metadata.rs
    gestures/
      mod.rs
      recognizers.rs
      routing.rs
      actions.rs
    calibration/
      mod.rs
      affine.rs
      validation.rs
    mapping/
      mod.rs
      outputs.rs
      coordinates.rs
    profiles/
      mod.rs
      store.rs
      provenance.rs
      import.rs
      export.rs
      validation.rs
      formats/
        mod.rs
        wacom_xml.rs
        vendor_mouse.rs
        libwacom.rs
        libratbag.rs
        libinput_quirks.rs
        hid_descriptor.rs
    policy/
      mod.rs
      capabilities.rs
      defaults.rs
      conflicts.rs
    persistence/
      mod.rs
      paths.rs
      atomic_store.rs
    adapters/
      mod.rs
      compositor/
        mod.rs
        event_delivery.rs

Il package backend Linux gestisce direttamente libinput/udev e produce eventi AureaOS. Gli eventuali adattatori temporanei specifici di Smithay risiedono nel crate compositor, fuori da `aurea-input`, e vengono rimossi con la migrazione del seat.
```

I moduli saranno aggiunti in modo incrementale durante la migrazione; non creare file vuoti solo per riempire l'albero. Ogni file deve avere una responsabilità effettiva. I manager di famiglia possiedono il proprio stato; `AureaInputManager` coordina registrazione, lifecycle, policy e accesso ai servizi, senza diventare un file monolitico.

## Confine API e manager

- `AureaInputManager`: ingresso unico per bootstrap, hotplug, dispatch, shutdown e accesso ai manager specializzati.
- `DeviceManager`: identità, inventario, capacità osservate, connessione/disconnessione.
- `MouseManager`: profili e preferenze runtime del mouse;
- `MouseButtonManager`: pulsanti fisici, mapping e aggregazione seat;
- `MouseScrollManager`: trasformazione hardware-neutral degli assi, velocità, high-resolution v120 e direzione naturale. L'adapter converte soltanto i tipi direzionali Smithay;
- `MouseAccelerationManager`: pianifica le modifiche a profilo adaptive/flat e velocità in base alle capacità e allo stato riportati dal backend; l'adapter libinput applica solo le modifiche necessarie;
- `MouseShakeManager`: riconosce il gesto intenzionale shake-to-locate su delta fisici non accelerati, con cronologia isolata per dispositivo; l'animazione del cursore resta responsabilità del compositor;
- azioni avanzate restano da migrare.
- `TouchpadManager`: tap, click method, scroll, gesture, DWT e opzioni realmente supportate.
- `TouchscreenManager`: contatti multi-touch, slot, calibrazione e associazione monitor.
- `TabletManager`: penna, eraser, pulsanti e Tablet Pad; Pad button, mode group, mode, ring e strip restano distinti.
- `ProfileManager`: importazione, validazione, provenienza, persistenza e rollback.
- `CompositorInputBridge`: confine di consegna verso il compositor. Nella transizione può contenere un adapter Smithay temporaneo; il servizio Input non conosce Smithay e il bridge viene sostituito dal router del compositor AureaOS.

Le API usano tipi AureaOS neutrali, identificativi fisici stabili e capacità esplicite. Gli ID runtime non vengono persistiti.

## Dati originali del produttore e XML

### Regola generale

La richiesta di usare i dati originali del produttore viene accolta, ma non va confusa con l'idea che ogni periferica abbia un XML ufficiale. I dispositivi HID pubblicano normalmente un **HID report descriptor binario**; il kernel interpreta i report e li espone tramite input subsystem. Questo descriptor, quando presente, è la fonte hardware primaria per usages, report e campi. Non è un XML.

Il catalogo AureaOS deve supportare più formati con adapter dedicati, conservando l'originale e indicando sempre la provenienza.

### Wacom e tavolette

- Wacom documenta XML “Expert Settings” per importare assegnazioni di controlli nel proprio software. Questi file possono contenere configurazioni per applicazione; il formato documentato non equivale a un profilo Linux/Wayland portabile.
- Il progetto Linux `libwacom` usa file modello `.tablet` in formato INI e layout SVG, non XML. Sono metadati descrittivi del modello, non driver e non profili Wacom Center.
- L'eventuale XML Wacom viene importato solo se il file proviene da una fonte Wacom verificabile, il modello e la versione sono riconosciuti e le proprietà sono traducibili senza inventare controlli non esposti dal device.
- La presenza di pulsanti, ring o strip nel file modello non prova che il percorso eventi corrente li consegni. La capacità live e il percorso hardware restano obbligatori.

### Mouse

- I mouse HID standard si basano sul report descriptor HID e sui report del dispositivo; non esiste un XML universale del produttore.
- Per mouse gaming, `libratbag` usa un database `.device` in formato INI e backend specifici per protocolli vendor (ad esempio Logitech HID++). È un database/progetto Linux, non un XML ufficiale del produttore.
- Un XML o backup prodotto dal software ufficiale Logitech, Razer, SteelSeries, Corsair o altro vendor sarà accettato soltanto quando il produttore ne documenta formato e compatibilità. Altrimenti si usa il protocollo vendor verificato o il supporto HID standard; non si promette configurazione di DPI, RGB, macro o memoria onboard senza un percorso supportato.
- Le impostazioni comuni (velocità, accelerazione, pulsanti standard e scroll) restano configurabili attraverso API Linux quando supportate.

### Touchpad

- Non è emerso un formato XML universale o un catalogo XML ufficiale condiviso dai produttori.
- La descrizione hardware deriva da kernel driver, HID/I2C/PS2 e capability esposte da libinput.
- libinput usa file `.quirks` in formato INI per eccezioni hardware. Sono un'interfaccia interna instabile, non una API di configurazione AureaOS; le preferenze runtime vanno applicate tramite API libinput.
- AureaOS mantiene i propri profili utente separati. Le eccezioni hardware upstream vanno preferibilmente corrette a monte o isolate in adapter/versioni compatibili, mai trattate come profili utente.

### Monitor touchscreen

- Non esiste un XML universale del produttore per il mapping touchscreen-monitor.
- Il touchscreen espone contatti e coordinate tramite driver kernel/HID multitouch/evdev; il monitor espone identità e caratteristiche tramite EDID/DRM.
- AureaOS conserva calibrazione e associazione touchscreen-monitor nei propri profili versionati. Il mapping persistente usa identità fisiche affidabili e non nomi di connettore o ID runtime.
- Eventuali file di calibrazione OEM sono importabili solo per modello/revisione esatti, con unità e sistema di coordinate documentati e validazione dei coefficienti.

## Archivio profili e provenienza

Ogni profilo importato contiene almeno:
- vendor e product ID, bus e modello/revisione quando disponibili;
- tipo di dispositivo e capability richieste;
- produttore/autore e classe di provenienza: Manufacturer, Application Vendor, Community o User;
- URL/sorgente originale, versione/data, licenza e SHA-256;
- formato e versione schema;
- campi importati, campi ignorati e motivazione;
- esito di validazione e dispositivo/modello a cui si applica.

L'importazione è non eseguibile: niente script, shell command o macro arbitrarie. È limitata a campi tipizzati in allowlist. Deve offrire anteprima, validazione, rollback e non modificare campi assenti dal file. File sconosciuti, ambigui o malformati non modificano il profilo attivo.

## Migrazione del codice esistente

La migrazione è un trasferimento, non una riscrittura:
1. Inventariare tutti i moduli input, manager, store, API, dispatcher, test e documenti esistenti.
2. Creare il crate `aurea-input` e spostare prima tipi neutrali, eventi, identità, discovery e manager senza cambiare semantica.
3. Spostare mouse, touchpad, touchscreen e tablet un gruppo alla volta, preservando i comportamenti e i profili già implementati.
4. Lasciare temporaneamente nel compositor il bootstrap, il ciclo di vita della sessione e il bridge verso il seat Smithay; in seguito sostituirli con il backend/session manager e il router Wayland nativi AureaOS.
5. Rimuovere i vecchi duplicati soltanto quando tutti i call site sono migrati.
6. Aggiornare API pubbliche, documentazione italiana/inglese, packaging e manifesti licenze dei dati upstream.
7. Verificare in seguito build, test e hardware secondo la sequenza di sviluppo approvata; non dichiarare completato un percorso non verificato.

La migrazione procede direttamente su `main`, senza creare branch alternativi.

## Stato iniziale già presente nel repository

Il repository contiene già implementazioni e API da riutilizzare, tra cui:
- `Aurea-Platform/aurea-compositor/src/input/pointing/manager.rs` e i moduli `manager/{buttons,inventory,preferences}.rs` come facciata/adattatori durante la migrazione;
- `Aurea-Platform/aurea-input/src/mouse.rs` (`MouseManager`) per i profili runtime del mouse, `mouse_buttons.rs` per pulsanti fisici e aggregazione seat, `mouse_scroll.rs` per la policy delle rotelle, `mouse_acceleration.rs` per il piano di accelerazione indipendente dal backend e `mouse_shake.rs` per il riconoscimento del gesto shake-to-locate;
- provider normalizzati per mouse, touchpad e touchscreen;
- preferenze e persistenza touchpad/mouse;
- calibrazione touchscreen, mapping monitor e gestione degli slot multi-touch;
- calibrazione tablet, registry penna e adapter libwacom;
- API input condivise in `Aurea-APIs/aurea-desktop-api/src/input/`.

Questi moduli sono la base della migrazione: non vanno duplicati in un secondo sistema parallelo.

## Riferimenti tecnici

- Linux HID report descriptors: https://docs.kernel.org/hid/hidintro.html
- libinput device quirks: https://wayland.freedesktop.org/libinput/doc/latest/device-quirks.html
- libwacom: https://github.com/linuxwacom/libwacom
- libwacom tablet definition files: https://github.com/linuxwacom/libwacom/wiki/Tablet-Definition-Files
- libratbag: https://github.com/libratbag/libratbag
- libratbag device definition example: https://github.com/libratbag/libratbag/blob/master/data/devices/device.example
- Wacom Linux integration: https://developer-docs.wacom.com/docs/icbt/linux/building-driver/bldg-driver-overview/

## Touchpad preference ownership

Per-device touchpad preference state is owned by `aurea-input::TouchpadManager`.
The service accepts updates only for devices currently registered as touchpads,
keeps profiles isolated by runtime device ID, and clears state on
reclassification or disconnect. It has no Smithay, libinput, udev, or Wayland
dependency.

The compositor's `PointingDeviceSettings` is now a compatibility adapter over
that service. Durable profile storage remains in the compositor persistence
adapter, while live capability discovery and application remain in the Linux
backend. A stored preference is not evidence that hardware supports it; the
existing per-setting application report remains authoritative.

## Touchpad gesture policy ownership

Validated per-device gesture profiles are owned by
`aurea-input::TouchpadGestureManager`. It isolates profiles by runtime device
ID, validates finger assignments and finite movement thresholds, rejects
unknown/non-touchpad devices, and clears profiles on reclassification or
disconnect. It has no compositor, Smithay, libinput, or Wayland dependency.

The compositor retains durable profile storage keyed by the device's stable
privacy-preserving identity and restores it through the service after device
discovery. Gesture event sequencing, interpretation into desktop intents, and
actual desktop action dispatch remain separate compositor responsibilities.
This extraction does not claim additional gesture hardware support: the Linux
backend still reports only capabilities observed from the connected device.


## Touchscreen calibration ownership

The affine touchscreen calibration model and its runtime per-device profile
manager are now owned by `aurea-input`. The service validates finite,
invertible transforms, fits normalized measured/target samples using the
existing least-squares algorithm, applies the transform with bounded normalized
coordinates, and isolates active profiles by runtime `InputDeviceId`.
It has no Smithay, libinput, udev, DRM, or Wayland dependency.

The compositor keeps a compatibility type alias while migrating its existing
call sites. It remains responsible for guided physical-contact capture,
temporary touch-slot bridging, stable physical-identity persistence, monitor
assignment, and output lifecycle. Touch contact and slot identifiers in the
final path must be AureaOS-owned types, not Smithay types. The extraction does not change the
five-target capture policy or imply that rotated-output and unusual-device
calibration have been hardware-validated.


## Absolute-device display assignment ownership

The shared `aurea_input::AbsoluteDeviceOutputMap<O>` now owns the
hardware-neutral policy for assigning absolute input devices to display
identities. It retains explicit targets, marks devices unavailable when a
target disappears, supports explicit suspension, and permits automatic
routing only when exactly one enabled output exists. A stale or ambiguous
assignment never redirects input to another display.

The compositor binds this generic service to its private runtime `OutputId`
for both touchscreen and absolute-pointer routing. DRM output discovery,
stable physical monitor identity, persistence, device-kind validation, and
physical event dispatch remain outside the service. Runtime output IDs are
not persisted and this extraction does not change monitor identity policy.
