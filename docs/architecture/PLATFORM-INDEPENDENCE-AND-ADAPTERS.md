<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# AureaOS — Platform Independence and Adapter Architecture
# AureaOS — Indipendenza dalle piattaforme e architettura degli adattatori

- Status / Stato: **Architecture decision / Decisione architetturale**
- Applies to / Ambito: compositor, desktop services, platform integration and first-party applications / compositor, servizi desktop, integrazione piattaforma e applicazioni proprietarie.
- Current baseline / Base attuale: Smithay 0.7.0, Wayland, DRM/KMS, EGL/OpenGL ES, Fedora Linux 45.
- Owner / Responsabile: AureaOS architecture.

## 1. Decision / Decisione

**EN**

AureaOS owns its product contracts, service behavior, policies, lifecycle, state and user experience. Third-party projects are implementation providers behind explicit adapters; they are not the owners of AureaOS behavior.

Smithay remains the current Wayland-compositor implementation because it provides valuable protocol, input, rendering and Linux-backend infrastructure. AureaOS will neither rewrite a complete compositor merely to avoid a dependency nor allow Smithay's API and limitations to define the architecture of the whole product.

When a required capability is missing, AureaOS will implement the smallest safe extension at the narrowest boundary. A dependency patch is an engineering tool, not a new product architecture.

**IT**

AureaOS è proprietario dei contratti di prodotto, del comportamento dei servizi, delle politiche, del ciclo di vita, dello stato e dell'esperienza utente. I progetti di terze parti sono fornitori di implementazioni dietro adattatori espliciti: non sono proprietari del comportamento di AureaOS.

Smithay rimane l'implementazione attuale del compositor Wayland perché fornisce infrastruttura preziosa per protocolli, input, rendering e backend Linux. AureaOS non riscriverà un compositor completo soltanto per evitare una dipendenza, ma non permetterà neppure che API e limiti di Smithay definiscano l'architettura dell'intero prodotto.

Quando manca una capacità necessaria, AureaOS implementerà la più piccola estensione sicura nel confine più ristretto possibile. Una patch a una dipendenza è uno strumento ingegneristico, non una nuova architettura di prodotto.

## 2. Non-negotiable ownership rules / Regole di proprietà non negoziabili

| Area / Area | Owner / Proprietario | Rule / Regola |
|---|---|---|
| Product behavior and UX / Comportamento e UX | AureaOS | External libraries must not define product policy / Le librerie esterne non definiscono le politiche di prodotto. |
| Public contracts / Contratti pubblici | `aurea-desktop-api` | Technology-neutral; no Smithay types / Indipendenti dalla tecnologia; nessun tipo Smithay. |
| Reusable service logic / Logica dei servizi riutilizzabile | AureaOS service crates / crate di servizio AureaOS | Must not depend on compositor internals / Nessuna dipendenza dagli interni del compositor. |
| Platform integration / Integrazione piattaforma | Adapter modules / Moduli adattatori | Translate platform events and resources into AureaOS contracts / Traducono eventi e risorse della piattaforma nei contratti AureaOS. |
| Wayland compositor implementation / Implementazione compositor Wayland | Smithay initially / Smithay inizialmente | Replaceable provider, not product authority / Fornitore sostituibile, non autorità del prodotto. |
| Rendering and device backends / Rendering e backend dispositivi | Current Linux stack / Stack Linux attuale | Isolated behind compositor/platform boundaries / Isolati dietro i confini del compositor e della piattaforma. |
| Distribution and boot / Distribuzione e avvio | Fedora + KIWI initially / Fedora + KIWI inizialmente | Deployment choice, not product identity / Scelta di distribuzione, non identità del prodotto. |

A public API crate must not depend on Smithay, Wayland server resources, EGL, GBM, DRM, libinput, Fedora or a UI toolkit. Service crates may depend on the public API and on other service contracts, but not on compositor implementation details.

Un crate di API pubbliche non deve dipendere da Smithay, risorse Wayland server, EGL, GBM, DRM, libinput, Fedora o toolkit grafici. I crate di servizio possono dipendere dalle API pubbliche e da altri contratti di servizio, ma non dai dettagli d'implementazione del compositor.

## 3. Dependency boundary / Confine delle dipendenze

The intended dependency direction is:

La direzione delle dipendenze prevista è:

```text
First-party applications / Applicazioni proprietarie
                 |
                 v
       Aurea Desktop API
                 |
                 v
      AureaOS service crates
                 |
                 v
     Platform-neutral policies
                 |
                 v
      Platform adapter contracts
                 |
                 v
       Smithay / Linux backend
```

The diagram is a dependency rule, not a claim that every adapter already exists. The compositor is currently the integration host for Smithay. We will extract adapters incrementally around real seams; we will not add speculative abstraction layers.

Lo schema è una regola sulle dipendenze, non l'affermazione che ogni adattatore esista già. Attualmente il compositor è il punto d'integrazione di Smithay. Estrarremo gli adattatori gradualmente, attorno a confini reali; non introdurremo livelli di astrazione speculativi.

### 3.1 Allowed platform leakage / Dipendenze di piattaforma ammesse

Smithay types may appear inside the compositor's platform adapter and in narrowly scoped compositor internals where the cost of wrapping them would add no useful isolation. They must not leak into `aurea-desktop-api`, reusable service crates, or application-facing contracts.

I tipi Smithay possono comparire nell'adattatore di piattaforma del compositor e in componenti interni strettamente circoscritti quando avvolgerli non produrrebbe un isolamento utile. Non devono propagarsi in `aurea-desktop-api`, nei crate di servizio riutilizzabili o nei contratti destinati alle applicazioni.

### 3.2 One responsibility per module / Una responsabilità per modulo

Each adapter module owns one integration concern (for example text-input lifecycle, output presentation, input-device events or session lifecycle). Do not create a single giant platform module. Keep protocol dispatch, policy, state tracking and delivery in separate modules when they have separate reasons to change.

Ogni modulo adattatore gestisce una sola responsabilità d'integrazione (per esempio ciclo di vita del text-input, presentazione degli output, eventi dei dispositivi di input o ciclo di vita della sessione). Non creare un unico enorme modulo di piattaforma. Separare dispatch dei protocolli, politiche, tracciamento dello stato e consegna quando hanno motivi distinti per cambiare.

## 4. Handling a missing upstream capability / Gestione di una capacità mancante

Use this decision sequence:

Seguire questa sequenza decisionale:

1. **Existing public API / API pubblica esistente.** Use it if it expresses the required semantics and lifecycle correctly. / Usarla se esprime correttamente semantica e ciclo di vita richiesti.
2. **AureaOS adapter / Adattatore AureaOS.** Compose existing APIs and own the missing policy without changing upstream. / Comporre le API esistenti e gestire la politica mancante senza modificare il progetto esterno.
3. **Small upstream patch / Piccola patch upstream.** If the missing event or primitive is hidden inside the dependency, patch only the smallest public seam needed. Keep the patch isolated, documented, pinned and reproducible. Propose it upstream when appropriate. / Se l'evento o la primitiva mancante è nascosta nella dipendenza, modificare soltanto il più piccolo punto pubblico necessario. Mantenere la patch isolata, documentata, fissata a una revisione e riproducibile. Proporla al progetto originale quando opportuno.
4. **Owned protocol implementation / Implementazione proprietaria del protocollo.** Replace an upstream protocol handler only when the smaller options cannot satisfy correctness, security or lifecycle requirements. Preserve protocol conformance and test interoperability. / Sostituire un gestore di protocollo upstream soltanto quando le opzioni più piccole non soddisfano correttezza, sicurezza o requisiti di ciclo di vita. Preservare la conformità e testare l'interoperabilità.
5. **Replace the provider / Sostituzione del fornitore.** Consider replacing Smithay only after a capability and maintenance assessment shows that the adapter boundary is no longer economical. / Valutare la sostituzione di Smithay soltanto quando un'analisi di capacità e manutenzione dimostra che il confine dell'adattatore non è più conveniente.

A full Smithay fork or a full custom Wayland compositor is not the default response to an isolated missing hook.

Un fork completo di Smithay o un compositor Wayland interamente proprietario non sono la risposta predefinita a un singolo hook mancante.

## 5. Smithay 0.7 compatibility strategy / Strategia di compatibilità con Smithay 0.7

**EN**

The workspace currently pins Smithay to exactly `=0.7.0` in `components/aurea-compositor/Cargo.toml`. This preserves a known baseline. Do not silently switch to an unreleased development branch or assume that master-only APIs will be backported to 0.7.

For a required upstream fix, prefer this lifecycle:
- reproduce the missing behavior against the pinned version;
- inspect the exact upstream source and public extension points;
- write a minimal patch with focused tests;
- keep the patch in a dedicated, versioned integration location;
- pin the exact upstream base and patch revision;
- document why the patch exists, its compatibility impact and removal condition;
- periodically check whether an official release includes the capability;
- remove the local patch only after the supported API is verified and the integration tests pass.

The exact patch transport (upstream contribution plus temporary pinned Git revision, or a maintained patch series) must be selected after checking Cargo reproducibility, licensing and CI behavior. Do not vendor the entire dependency merely for convenience.

**IT**

Il workspace blocca attualmente Smithay alla versione esatta `=0.7.0` in `components/aurea-compositor/Cargo.toml`. Questo conserva una base nota. Non passare silenziosamente a un ramo di sviluppo non rilasciato e non presumere che le API presenti soltanto in master vengano retroportate in 0.7.

Per una correzione upstream necessaria, seguire questo ciclo:
- riprodurre il comportamento mancante sulla versione fissata;
- ispezionare il sorgente upstream esatto e i punti di estensione pubblici;
- scrivere una patch minima con test mirati;
- mantenere la patch in una posizione d'integrazione dedicata e versionata;
- fissare esattamente revisione upstream e revisione della patch;
- documentare perché esiste, l'impatto sulla compatibilità e la condizione per rimuoverla;
- verificare periodicamente se una release ufficiale include la capacità;
- rimuovere la patch locale soltanto dopo aver verificato l'API supportata e superato i test d'integrazione.

Il trasporto esatto della patch (contributo upstream più revisione Git temporaneamente fissata, oppure serie di patch mantenuta) va scelto dopo aver verificato riproducibilità Cargo, licenze e comportamento CI. Non incorporare l'intera dipendenza soltanto per comodità.

## 6. First application: text-input lifecycle / Prima applicazione: ciclo di vita del text-input

The current text insertion path already has an AureaOS-owned request contract, bounded Shell-to-Compositor channel, compositor-issued target generation and final delivery on the compositor event-loop thread. The remaining known limitation is that Smithay 0.7 exposes the active text-input resource but does not expose a public activation/deactivation callback or generation. Sampling the resource identity cannot detect a disable/re-enable transition of the same resource that occurs entirely between two snapshots.

Il percorso attuale di inserimento testo dispone già di un contratto di richiesta proprietario AureaOS, un canale limitato Shell-Compositor, una generazione del destinatario emessa dal compositor e la consegna finale nel thread del ciclo eventi del compositor. Il limite noto rimanente è che Smithay 0.7 espone la risorsa text-input attiva ma non un callback pubblico di attivazione/disattivazione né una generazione. Campionare l'identità della risorsa non può rilevare una transizione disable/enable della stessa risorsa che avvenga interamente tra due snapshot.

Decision / Decisione:
- keep `aurea-text-services` and `aurea-desktop-api` independent of Smithay;
- keep focus-generation ownership in AureaOS;
- add the missing activation/deactivation observation at the narrowest Smithay protocol-dispatch boundary;
- prefer a minimal Smithay patch exposing lifecycle events over reimplementing all of `zwp_text_input_v3`;
- deliver events into the AureaOS tracker and keep the final authorization check on the compositor thread;
- retain fail-closed behavior if lifecycle state is unknown;
- remove the legacy insertion path only after the complete flow is verified.

Decisione:
- mantenere `aurea-text-services` e `aurea-desktop-api` indipendenti da Smithay;
- mantenere in AureaOS la proprietà delle generazioni di focus;
- aggiungere l'osservazione mancante di attivazione/disattivazione nel punto più ristretto del dispatch del protocollo Smithay;
- preferire una patch minima a Smithay che esponga gli eventi del ciclo di vita, anziché reimplementare tutto `zwp_text_input_v3`;
- inoltrare gli eventi al tracker AureaOS e mantenere il controllo finale di autorizzazione nel thread del compositor;
- mantenere un comportamento fail-closed quando lo stato del ciclo di vita è sconosciuto;
- rimuovere il percorso di inserimento legacy soltanto dopo la verifica del flusso completo.

This is an implementation decision, not a claim that the patch is already present. The exact upstream patch and its integration are a separate engineering change.

Questa è una decisione d'implementazione, non l'affermazione che la patch sia già presente. La patch upstream esatta e la sua integrazione costituiscono una modifica ingegneristica separata.

## 6.1 Detailed text-input patch specification / Specifica dettagliata della patch text-input

The exact Smithay 0.7 lifecycle-hook backport, callback semantics, compatibility constraints, test matrix and integration acceptance gate are specified in [Smithay 0.7 — Text Input Lifecycle Hook](SMITHAY-TEXT-INPUT-LIFECYCLE-PATCH.md). That document is normative for this first adapter extension. The patch itself is not yet integrated; its dependency transport must be reproducible before the Smithay dependency source is changed.

La retroportazione esatta dell'hook lifecycle per Smithay 0.7, la semantica dei callback, i vincoli di compatibilità, la matrice di test e i criteri di accettazione sono specificati in [Smithay 0.7 — Text Input Lifecycle Hook](SMITHAY-TEXT-INPUT-LIFECYCLE-PATCH.md). Quel documento è normativo per questa prima estensione dell'adattatore. La patch non è ancora integrata; il trasporto della dipendenza deve essere riproducibile prima di modificare la sorgente della dipendenza Smithay.

## 7. Repository audit baseline / Base di verifica del repository

Observed in the current repository snapshot / Osservato nello snapshot corrente del repository:

- `smithay = "=0.7.0"` is declared in the compositor manifest; no other workspace manifest was identified as a direct Smithay dependency in the initial manifest review. / `smithay = "=0.7.0"` è dichiarato nel manifest del compositor; nella prima revisione dei manifest non è stato identificato un altro crate del workspace con dipendenza Smithay diretta.
- Smithay imports and protocol delegation are concentrated in `components/aurea-compositor`, but are spread across compositor, server, DRM, GLES, input and rendering modules. / Gli import Smithay e la delega dei protocolli sono concentrati in `components/aurea-compositor`, ma distribuiti tra moduli compositor, server, DRM, GLES, input e rendering.
- `aurea-desktop-api` and `aurea-text-services` are already intended to be technology-independent; this must remain enforced. / `aurea-desktop-api` e `aurea-text-services` sono già concepiti come indipendenti dalla tecnologia; questa proprietà va preservata.
- The current text-focus tracker explicitly documents the same-resource lifecycle gap. / Il tracker del focus testuale documenta esplicitamente il limite relativo al ciclo di vita della stessa risorsa.

This is a first-pass audit, not a complete dependency graph. Before moving a module across a boundary, inspect all its callers, trait implementations, protocol delegates and feature-gated build paths.

Questa è una prima verifica, non un grafo completo delle dipendenze. Prima di spostare un modulo oltre un confine, ispezionare tutti i chiamanti, le implementazioni dei trait, i delegati dei protocolli e i percorsi di build condizionati dalle feature.

## 8. Required documentation for every adapter or patch / Documentazione obbligatoria per ogni adattatore o patch

Every integration must record both Italian and English documentation for:
- purpose and ownership / scopo e responsabilità;
- public contract and invariants / contratto pubblico e invarianti;
- upstream dependency and exact version or revision / dipendenza upstream e versione o revisione esatta;
- why the native upstream API is insufficient / perché l'API upstream non è sufficiente;
- lifecycle, threading and cancellation / ciclo di vita, threading e cancellazione;
- failure modes and fail-safe behavior / modalità di errore e comportamento sicuro;
- tests and CI coverage / test e copertura CI;
- upgrade and removal procedure / procedura di aggiornamento e rimozione.

No adapter is complete merely because it compiles. It must have a documented owner, focused contract tests, failure-path coverage and an integration check.

Un adattatore non è completo soltanto perché compila. Deve avere un responsabile documentato, test mirati del contratto, copertura dei percorsi di errore e una verifica d'integrazione.

## 9. Delivery roadmap / Piano di consegna

1. **Inventory / Inventario:** map direct dependency use, public type leakage, protocol delegation and feature gates. / Mappare uso diretto delle dipendenze, propagazione dei tipi pubblici, delega dei protocolli e feature gate.
2. **Text lifecycle / Ciclo di vita del testo:** implement and verify the minimal Smithay lifecycle hook and AureaOS adapter. / Implementare e verificare l'hook minimo del ciclo di vita Smithay e l'adattatore AureaOS.
3. **Compositor seams / Confini del compositor:** isolate high-value boundaries incrementally (text input, session/device lifecycle, output presentation, rendering). / Isolare gradualmente i confini più importanti (text input, ciclo di vita sessione/dispositivi, presentazione output, rendering).
4. **Workspace enforcement / Garanzie del workspace:** add CI checks preventing Smithay dependencies in API and service crates. / Aggiungere controlli CI che impediscano dipendenze Smithay nei crate API e di servizio.
5. **Provider replacement readiness / Preparazione alla sostituzione:** maintain platform-neutral contracts and a small adapter conformance suite. / Mantenere contratti indipendenti dalla piattaforma e una piccola suite di conformità degli adattatori.

Do not attempt a broad compositor rewrite as part of this roadmap. Each stage must preserve the bootable desktop and land as a coherent, reviewable change on `main` before the next ISO build.

Non tentare una riscrittura generale del compositor nell'ambito di questo piano. Ogni fase deve preservare il desktop avviabile e arrivare su `main` come modifica coerente e verificabile prima della prossima build ISO.

## 10. References / Riferimenti

- [Smithay releases](https://github.com/Smithay/smithay/releases)
- [Smithay 0.7.0 API documentation](https://docs.rs/smithay/0.7.0/smithay/)
- [Wayland protocol specifications](https://wayland.freedesktop.org/)
- [Freedesktop specifications](https://specifications.freedesktop.org/)
