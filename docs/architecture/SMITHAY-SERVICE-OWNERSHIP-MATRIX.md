<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# AureaOS — Smithay Service Ownership Matrix
# AureaOS — Matrice di responsabilità dei servizi rispetto a Smithay

- Status / Stato: **Initial repository audit / Prima verifica del repository**
- Baseline / Base: Smithay 0.7.0 compatibility fork, Wayland-only, Fedora Linux 45.
- Scope / Ambito: ownership of product services, framework mechanisms and integration adapters.
- Rule / Regola: retain Smithay as the compositor framework; move AureaOS-specific behavior and service contracts into AureaOS-owned modules incrementally.

## 1. Purpose / Scopo

This document distinguishes three responsibilities that must not be conflated:

1. **AureaOS service / Servizio AureaOS:** owns product behavior, policy, state, permissions, lifecycle and stable contracts.
2. **Smithay mechanism / Meccanismo Smithay:** supplies generic Wayland compositor, input, rendering or Linux-backend primitives that AureaOS chooses to reuse.
3. **Adapter / Adattatore:** translates between Smithay/platform resources and AureaOS-owned service contracts.

Keeping Smithay does not mean delegating product ownership to Smithay. Conversely, moving product logic into AureaOS does not justify reimplementing generic Wayland, DRM/KMS, EGL/GLES, GBM, libinput or libseat infrastructure.

Questa matrice è una prima fotografia del repository, non una dichiarazione che tutte le estrazioni siano già state completate.

## 2. Ownership matrix / Matrice delle responsabilità

| Service or area / Servizio o area | AureaOS ownership / Responsabilità AureaOS | Smithay role / Ruolo Smithay | Current assessment / Valutazione attuale |
|---|---|---|---|
| Public desktop contracts / Contratti desktop pubblici | Own stable, technology-neutral types and semantics / Possiede tipi e semantica stabili e indipendenti | None in public API / Nessuno nelle API pubbliche | **Already separated / Già separati.** `aurea-desktop-api` has no direct Smithay dependency; keep this boundary enforced. |
| Text-input lifecycle / Ciclo di vita text-input | Own activation policy, target generation and delivery authorization / Possiede politiche di attivazione, generazione del destinatario e autorizzazione | Wayland protocol handling plus narrow compatibility callback / Gestione protocollo e callback di compatibilità | **AureaOS-owned logic with narrow fork hook / Logica AureaOS con hook ristretto nel fork.** Do not reimplement the complete protocol. |
| Clipboard service / Servizio Clipboard | Own service API, provider policy, capabilities, bounded transfers and optional history / Possiede API, politiche provider, capability, trasferimenti limitati e cronologia opzionale | Native Wayland data-device selection and ordinary client-to-client transfer / Selezione data-device Wayland e trasferimento standard tra client | **Mixed by design / Misto per scelta.** The inspected selection handler explicitly keeps ordinary native selections on Smithay and uses the AureaOS provider only for compositor-originated offers. This is not a second clipboard transport. |
| Pen and tablet settings / Impostazioni penna e tavoletta | Own profiles, calibration, mapping, curves and user-visible capabilities / Possiede profili, calibrazione, mappatura, curve e capacità visibili | Normalize tablet-tool events and protocol primitives / Normalizza eventi tablet-tool e primitive protocollo | **Partly separated / Parzialmente separato.** AureaOS has pen and pad sample models, but the inspected dispatch handles tablet-tool events only. |
| Tablet Pad buttons, rings and strips / Pulsanti, anelli e strisce Tablet Pad | Own control model, mapping, actions and settings / Possiede modello controlli, mappatura, azioni e impostazioni | Current pinned fork lacks normalized pad events and pad protocol-seat handling / Il fork fissato non espone eventi pad normalizzati né gestione pad nel tablet seat | **Known gap / Lacuna nota.** Requires a narrow backend event seam and a complete Wayland pad lifecycle implementation or a minimal upstream patch where possible. Do not mark pad controls as supported until delivered end-to-end. |
| Mouse, touchpad and touchscreen policy / Politiche mouse, touchpad e touchscreen | Own per-device preferences, gestures, mappings, calibration and UI semantics / Possiede preferenze per dispositivo, gesture, mappature, calibrazione e semantica UI | Supply libinput events and device configuration primitives / Fornisce eventi libinput e primitive di configurazione | **Mixed / Misto.** Product settings and device policy are AureaOS concepts; event decoding and device access remain platform mechanisms. Audit remaining Smithay types crossing service boundaries. |
| Keyboard shortcuts and desktop actions / Scorciatoie e azioni desktop | Own shortcut policy and semantic actions / Possiede politiche e azioni semantiche | Currently supplies key symbols and modifier types / Attualmente fornisce tipi key symbol e modificatori | **Partly coupled / Parzialmente accoppiato.** Move semantic shortcut contracts away from Smithay types where a real boundary exists; retain a small keysym adapter. |
| Window and workspace policy / Politiche finestre e workspace | Own placement, focus, tiling, workspace and interaction rules / Possiede posizionamento, focus, tiling, workspace e regole d'interazione | Supplies XDG surface and popup primitives / Fornisce primitive superfici XDG e popup | **Mixed / Misto.** AureaOS policy exists, but some compositor internals still use Smithay Window, PopupManager and surface types. Keep protocol resources at the adapter edge. |
| Notifications and OSD / Notifiche e OSD | Own notification model, priority, grouping, timeout, actions, persistence and visual behavior / Possiede modello, priorità, raggruppamento, timeout, azioni, persistenza e comportamento visivo | No product ownership; only generic Wayland surface/input/rendering primitives / Nessuna responsabilità di prodotto; solo primitive generiche | **AureaOS service target / Obiettivo servizio AureaOS.** Implementation status must be audited separately; do not infer completion from initial foundations. |
| Dock, launcher, Quick Settings and shell panels / Dock, launcher, Quick Settings e pannelli | Own all product state, layout, animation and interaction / Possiede stato, layout, animazioni e interazione | Provides only surface, input and rendering mechanisms / Fornisce solo meccanismi superfici, input e rendering | **AureaOS-owned product layer / Livello prodotto AureaOS.** Must not acquire Smithay dependencies through reusable UI or shell contracts. |
| Display intelligence and monitor preferences / Display intelligence e preferenze monitor | Own display profiles, user policy, layout intent and capability presentation / Possiede profili, politiche utente, intenzione layout e presentazione capacità | DRM/KMS and output protocol mechanisms / Meccanismi DRM/KMS e protocollo output | **Mixed / Misto.** Keep hardware modesetting and connector access in the backend; own policy and persistent preferences in AureaOS. |
| Color management / Gestione colore | Own profile selection policy, persistence and UI / Possiede scelta profili, persistenza e UI | Supplies rendering integration primitives where needed / Fornisce primitive d'integrazione rendering | **AureaOS policy target / Obiettivo di policy AureaOS.** Audit actual implementation and protocol coverage before assigning a completion status. |
| Capture service / Servizio acquisizione | Own authorization, sessions, source policy, cancellation and delivery contract / Possiede autorizzazioni, sessioni, politiche sorgenti, cancellazione e contratto di consegna | Exposes trusted compositor output/surface and GLES integration / Espone output/superfici attendibili e integrazione GLES | **Already split by design, implementation partial / Separato per progetto, implementazione parziale.** Preserve the service/compositor boundary documented in Screen Capture and Recording. |
| Rendering and presentation / Rendering e presentazione | Own scene policy, visual elements, frame intent and renderer-facing contracts / Possiede policy scena, elementi visivi, intenzione frame e contratti verso renderer | Reuse GLES2/EGL renderer, GBM/DRM integration and buffer primitives / Riutilizza renderer GLES2/EGL e primitive GBM/DRM/buffer | **Keep Smithay mechanism / Mantenere il meccanismo Smithay.** Isolate AureaOS visual and scene policy; do not build a parallel renderer or allocator. |
| DRM/KMS, GBM and EGL / DRM/KMS, GBM ed EGL | Own lifecycle policy, recovery decisions and capability reporting / Possiede politiche ciclo di vita, recupero e segnalazione capacità | Own low-level backend mechanisms through Smithay and Fedora/Mesa / Fornisce meccanismi backend tramite Smithay e Fedora/Mesa | **Keep Smithay/platform mechanisms / Mantenere i meccanismi Smithay/piattaforma.** Extract only AureaOS lifecycle decisions and stable resource handles where this materially reduces coupling. |
| Session and device lifecycle / Ciclo di vita sessione e dispositivi | Own compositor response to pause/resume, cleanup ordering and service state / Possiede risposta pause/resume, ordine pulizia e stato servizi | Supplies libseat session and device access / Fornisce sessione libseat e accesso dispositivi | **Mixed / Misto.** Existing DRM session wrapper exposes Smithay session types directly; this is a candidate for a narrow AureaOS session adapter. |
| Wayland core protocol server / Server protocollo Wayland core | Own product policy and resource lifecycle decisions / Possiede policy prodotto e decisioni sul ciclo di vita risorse | Keep Smithay protocol handlers and delegation where they are complete and correct / Mantenere gestori e deleghe Smithay dove completi e corretti | **Keep Smithay / Mantenere Smithay.** Do not replace complete protocol handlers merely to claim ownership. |

## 3. Priority order / Ordine delle priorità

Priorities are based on known gaps and product ownership, not on a goal to remove the most Smithay imports.

1. **Tablet Pad completion:** a confirmed missing capability with existing AureaOS data types and device classification. Define the complete event-to-Wayland path.
2. **Session/device adapter:** reduce Smithay session types escaping the DRM/session boundary while preserving Smithay/libseat implementation.
3. **Input event adapter:** translate backend-specific events into AureaOS semantic samples before they reach product policy. Do this incrementally, not as a rewrite of all input.
4. **Keyboard shortcut contract:** keep desktop actions and user bindings independent of Smithay key/modifier representations.
5. **Window/popup boundary:** keep XDG resources and Smithay popup machinery in protocol integration; keep focus, placement and workspace policy in AureaOS.
6. **Notifications/OSD and other unique services:** keep all state, behavior and user-facing contracts in AureaOS; use Smithay only to present surfaces and route input.
7. **Display/color/capture boundaries:** audit each service and extract only where current code crosses a meaningful ownership boundary.

## 4. Rules for moving a capability into AureaOS / Regole per trasferire una capacità in AureaOS

A capability is considered AureaOS-owned only when all applicable items are true:

- Its product contract and state types are defined outside Smithay-specific modules.
- Product policy does not import Smithay types.
- A narrow adapter translates backend/protocol events into AureaOS-owned events.
- Lifecycle, threading, cancellation, disconnect and failure behavior are documented.
- No second implementation of an existing standard protocol or backend is introduced unnecessarily.
- User-visible support is claimed only when the complete path is implemented, not merely when a device is detected or a data structure exists.

Una capacità non è completa solo perché esiste un tipo Rust o viene rilevato un dispositivo: deve essere collegata dall'evento reale fino al comportamento e, quando richiesto, al protocollo Wayland interoperabile.

## 5. Upgrade policy / Politica di aggiornamento

At each Smithay upgrade:

1. Compare the exact upstream release with the pinned fork.
2. Identify which local compatibility hooks or missing capabilities are now upstream.
3. Replace local hooks only after API, lifecycle and behavior compatibility are confirmed.
4. Keep AureaOS service contracts unchanged whenever possible.
5. Retain AureaOS-owned behavior even if Smithay later provides a generic mechanism for it.
6. Remove only redundant adapter code; never remove AureaOS policy or service ownership.

Ad ogni aggiornamento Smithay si valuta il ritiro delle sole integrazioni diventate ridondanti. I servizi, le politiche e i contratti AureaOS restano di proprietà del progetto.

## 6. Audit limitations / Limiti della verifica

This is an initial source-based classification of inspected files and existing architecture documents. It is not a complete symbol-level dependency graph, runtime validation or claim that all listed service implementations are complete. No build or test was run as part of this audit.

La prossima revisione dovrà associare ogni area ai file, ai tipi Smithay che attraversano i confini, ai chiamanti e ai punti di adattamento esatti. Build e test restano rinviati fino al completamento del blocco video, secondo la sequenza di sviluppo stabilita.
