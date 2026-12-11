<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# Smithay 0.7 — Text Input Lifecycle Hook
# Smithay 0.7 — Hook per il ciclo di vita del Text Input

- Status / Stato: **Integrated on AureaOS main; lifecycle hook and idempotence guard implemented / Integrata in main di AureaOS; hook lifecycle e protezione idempotenza implementati**
- Target / Destinazione: Smithay `v0.7.0`
- AureaOS owner / Responsabile AureaOS: `aurea-compositor::compositor::text_focus`
- Related contract / Contratto correlato: `aurea-desktop-api::text_services`

## 1. Purpose / Scopo

**EN**

AureaOS must invalidate a captured text insertion target whenever the active `zwp_text_input_v3` lifecycle changes, including a disable/re-enable transition of the same Wayland object between two polling snapshots.

Smithay 0.7 exposes the active text-input handle through `TextInputSeat::text_input().with_active_text_input()`, but it does not expose a public activation/deactivation callback. Polling the active resource ID cannot observe a transient lifecycle transition when the same object is disabled and re-enabled before the next poll.

The current upstream development API introduced `TextInputActivation`, which informed the original design. The required lifecycle hook and idempotence guard have since been integrated on AureaOS `main`; the implementation and acceptance evidence are recorded in the status and verification sections below.

**IT**

AureaOS deve invalidare un destinatario di inserimento testo già acquisito ogni volta che cambia il ciclo di vita di `zwp_text_input_v3`, compresa una transizione disable/enable dello stesso oggetto Wayland che avvenga tra due snapshot di polling.

Smithay 0.7 espone l'handle del text-input attivo tramite `TextInputSeat::text_input().with_active_text_input()`, ma non espone un callback pubblico di attivazione/disattivazione. Il polling dell'ID della risorsa non può osservare una transizione temporanea quando lo stesso oggetto viene disabilitato e riabilitato prima del polling successivo.

L'API upstream in sviluppo ha introdotto `TextInputActivation`, che ha ispirato il progetto originale. Il hook di ciclo di vita e la protezione di idempotenza richiesti sono stati successivamente integrati in `main` di AureaOS; implementazione e criteri di accettazione sono riportati nelle sezioni sullo stato e sulla verifica.

## 2. Source inspection / Ispezione del sorgente

The following observations were verified against the upstream tag `v0.7.0`:

Le seguenti osservazioni sono state verificate sul tag upstream `v0.7.0`:

| Source / Sorgente | Verified behavior / Comportamento verificato |
|---|---|
| `src/wayland/text_input/mod.rs` | `TextInputManagerState` implements `GlobalDispatch` and `Dispatch`; `delegate_text_input_manager!` delegates manager and text-input resources to that state. / `TextInputManagerState` implementa `GlobalDispatch` e `Dispatch`; `delegate_text_input_manager!` delega le risorse manager e text-input a quello stato. |
| `src/wayland/text_input/text_input_handle.rs` | `TextInput` stores private `active_text_input_id`; public handle exposes the active object by callback, not its lifecycle generation. / `TextInput` conserva `active_text_input_id` privato; l'handle pubblico espone l'oggetto attivo tramite callback, non la sua generazione di ciclo di vita. |
| `TextInputManagerState::request` | Enable/Disable are staged in pending state and applied on Commit. The active ID is set or cleared at that point. / Enable/Disable vengono accodati nello stato pending e applicati al Commit. L'ID attivo viene impostato o azzerato in quel momento. |
| `TextInputManagerState::destroyed` | Destroy can deactivate the input method when the focused client's final text-input instance disappears. / Destroy può disattivare l'input method quando scompare l'ultima istanza text-input del client focalizzato. |
| `TextInputHandle::leave` | Clears `active_text_input_id` as part of leaving the focused surface. / Azzera `active_text_input_id` quando viene lasciata la superficie focalizzata. |

The upstream development branch contains a `TextInputActivation` trait with `activated(content_type)` and `deactivated()` callbacks. Its current implementation invokes the activation callback after the input method is activated, invokes deactivation after Disable is committed, and invokes deactivation when destruction requires the input method to be deactivated.

Il ramo upstream in sviluppo contiene un trait `TextInputActivation` con i callback `activated(content_type)` e `deactivated()`. L'implementazione attuale richiama il callback di attivazione dopo l'attivazione dell'input method, richiama la disattivazione dopo il Commit di Disable e richiama la disattivazione quando la distruzione richiede di disattivare l'input method.

## 3. Compatibility constraint / Vincolo di compatibilità

**EN**

The current upstream branch has also evolved its dispatch infrastructure: its text-input module uses the newer `Dispatch2` / `GlobalDispatch2` model, while 0.7.0 uses the original `wayland_server::Dispatch` / `GlobalDispatch` implementations and the exported `delegate_text_input_manager!` macro.

Therefore, do not cherry-pick the current upstream files wholesale. Backport only the lifecycle trait and callback invocations into the 0.7.0 implementation, retaining the 0.7 dispatch model and macro behavior.

**IT**

Il ramo upstream attuale ha evoluto anche l'infrastruttura di dispatch: il modulo text-input usa il nuovo modello `Dispatch2` / `GlobalDispatch2`, mentre 0.7.0 usa le implementazioni originali `wayland_server::Dispatch` / `GlobalDispatch` e la macro esportata `delegate_text_input_manager!`.

Pertanto non bisogna copiare integralmente i file upstream attuali. Va retroportato soltanto il trait di lifecycle e le chiamate ai callback nell'implementazione 0.7.0, conservando il modello di dispatch e il comportamento della macro della versione 0.7.

## 4. Minimal patch contract / Contratto della patch minima

The backport should introduce a public trait equivalent to:

La retroportazione dovrebbe introdurre un trait pubblico equivalente a:

```rust
pub trait TextInputActivation {
    fn activated(
        &mut self,
        content_type: Option<(ContentHint, ContentPurpose)>,
    ) {}

    fn deactivated(&mut self) {}
}
```

The exact trait bounds must be added to the 0.7 `Dispatch<ZwpTextInputV3, TextInputUserData, D>` implementation and propagated through the manager delegation bounds as required by Rust coherence. Keep the existing delegate macro available and source-compatible.

I vincoli esatti del trait devono essere aggiunti all'implementazione 0.7 di `Dispatch<ZwpTextInputV3, TextInputUserData, D>` e propagati ai vincoli della delega manager secondo quanto richiesto dalla coerenza dei trait Rust. La macro di delega esistente deve rimanere disponibile e compatibile a livello di sorgente.

Required callback semantics / Semantica obbligatoria dei callback:

1. On a committed Enable transition, set the active resource, release the internal text-input mutex, activate the input method, then invoke `activated` with the committed content type. / Su una transizione Enable confermata dal Commit, impostare la risorsa attiva, rilasciare il mutex interno del text-input, attivare l'input method e poi invocare `activated` con il content type confermato.
2. On a committed Disable transition, clear the active resource, release the mutex, deactivate the input method, then invoke `deactivated`. / Su una transizione Disable confermata dal Commit, azzerare la risorsa attiva, rilasciare il mutex, disattivare l'input method e poi invocare `deactivated`.
3. When destruction of a text-input instance causes input-method deactivation, invoke `deactivated` exactly once for that deactivation. / Quando la distruzione di un'istanza text-input causa la disattivazione dell'input method, invocare `deactivated` esattamente una volta per quella disattivazione.
4. Do not invoke callbacks for requests discarded because there is no input method, the client is unfocused, the instance is unknown, or the request is rejected by existing protocol rules. / Non invocare callback per richieste scartate perché manca l'input method, il client non è focalizzato, l'istanza è sconosciuta o la richiesta viene rifiutata dalle regole di protocollo esistenti.
5. Never invoke AureaOS callbacks while holding Smithay's internal text-input mutex. / Non invocare mai callback AureaOS mantenendo il mutex interno del text-input di Smithay.

The backport must preserve all existing 0.7 serial handling, pending-state behavior, input-method activation order, resource destruction behavior and protocol messages.

La retroportazione deve preservare tutta la gestione seriali della versione 0.7, il comportamento dello stato pending, l'ordine di attivazione dell'input method, la gestione della distruzione delle risorse e i messaggi di protocollo.

## 5. AureaOS adapter behavior / Comportamento dell'adattatore AureaOS

The compositor will implement the lifecycle trait only in the Smithay adapter layer. The callback must update an AureaOS-owned tracker; it must not expose Smithay resource types or handles through `aurea-desktop-api` or `aurea-text-services`.

Il compositor implementerà il trait di lifecycle esclusivamente nel livello adattatore Smithay. Il callback aggiornerà un tracker proprietario AureaOS; non dovrà esporre tipi o handle Smithay tramite `aurea-desktop-api` o `aurea-text-services`.

On activation:
- advance the text-input lifecycle generation;
- record the active lifecycle state;
- associate the activation with the current compositor-owned focus context.

On deactivation:
- advance the lifecycle generation even if the same Wayland resource becomes active again later;
- clear the active lifecycle state;
- make all target tokens captured before deactivation stale.

All generation changes and final text insertion validation remain serialized on the compositor event-loop thread. Unknown or inconsistent lifecycle state must fail closed.

All'attivazione:
- incrementare la generazione del ciclo di vita text-input;
- registrare lo stato di lifecycle attivo;
- associare l'attivazione al contesto di focus posseduto dal compositor.

Alla disattivazione:
- incrementare la generazione del ciclo di vita anche se la stessa risorsa Wayland verrà riattivata in seguito;
- cancellare lo stato di lifecycle attivo;
- rendere obsoleti tutti i token acquisiti prima della disattivazione.

Tutte le modifiche alle generazioni e la validazione finale dell'inserimento testo restano serializzate nel thread del ciclo eventi del compositor. Uno stato di lifecycle sconosciuto o incoerente deve fallire in modo sicuro.

## 6. Required tests / Test obbligatori

Smithay patch tests / Test della patch Smithay:
- Enable + Commit invokes activation once. / Enable + Commit invoca una sola attivazione.
- Disable + Commit invokes deactivation once. / Disable + Commit invoca una sola disattivazione.
- Enable/Disable without Commit does not invoke lifecycle callbacks. / Enable/Disable senza Commit non invoca callback.
- Destroying the final focused text-input instance deactivates once. / La distruzione dell'ultima istanza text-input focalizzata disattiva una sola volta.
- Rejected/unfocused requests do not emit false lifecycle events. / Le richieste rifiutate o non focalizzate non generano eventi lifecycle falsi.
- Existing serial and pending-state behavior remains unchanged. / La gestione seriali e pending esistente resta invariata.

AureaOS adapter tests / Test dell'adattatore AureaOS:
- Activation invalidates a token captured before activation. / L'attivazione invalida un token precedente.
- Deactivation invalidates a token even when the resource ID remains unchanged. / La disattivazione invalida un token anche se l'ID risorsa resta invariato.
- Disable then Enable of the same resource advances the generation twice. / Disable seguito da Enable della stessa risorsa incrementa due volte la generazione.
- Focus changes and lifecycle changes independently invalidate captured targets. / Cambi di focus e lifecycle invalidano indipendentemente i destinatari acquisiti.
- No active target, stale target, shutdown and transport failures remain fail-closed. / Destinatario assente, obsoleto, arresto e errori di trasporto mantengono il comportamento fail-closed.

## 7. Integration and patch transport / Integrazione e trasporto della patch

**EN**

The compatibility patch is maintained in the AureaOS Smithay fork and pinned by immutable Git revision:

1. Fork: https://github.com/AleessandroCeccarelli/smithay
2. Compatibility branch: `aureaos/text-input-lifecycle-v0.7.0`
3. Pinned revision: `9a3a9e5bd5cd576d85576f732561022ea5aa1814`
4. AureaOS consumes that exact revision from `Aurea-Platform/aurea-compositor/Cargo.toml`; `Cargo.lock` records the same source.
5. The integration was merged into AureaOS `main` in commit `c974107ccbaa9ba378af60f1bd000d06d7c9593f`. The idempotence refinement was merged in commit `877b0466a956590f22efba9b8a9a666cee7268ff`.
6. GitHub Actions run #44 passed the Smithay library test step, workspace checks, focused AureaOS tests, DRM/GLES compilation and formatting.

The fork remains intentionally narrow. Keep future changes limited to the text-input lifecycle adapter and its directly related tests. When an official Smithay release exposes equivalent hooks, migrate back to the official crate and retire the compatibility fork.

**IT**

La patch di compatibilità è mantenuta nel fork Smithay di AureaOS ed è fissata tramite una revisione Git immutabile:

1. Fork: https://github.com/AleessandroCeccarelli/smithay
2. Ramo di compatibilità: `aureaos/text-input-lifecycle-v0.7.0`
3. Revisione fissata: `9a3a9e5bd5cd576d85576f732561022ea5aa1814`
4. AureaOS utilizza esattamente questa revisione in `Aurea-Platform/aurea-compositor/Cargo.toml`; `Cargo.lock` registra la stessa sorgente.
5. L'integrazione è stata unita in `main` di AureaOS con il commit `c974107ccbaa9ba378af60f1bd000d06d7c9593f`. Il perfezionamento dell'idempotenza è stato integrato con il commit `877b0466a956590f22efba9b8a9a666cee7268ff`.
6. La GitHub Actions run #44 ha superato il test della libreria Smithay, i controlli del workspace, i test mirati AureaOS, la compilazione DRM/GLES e la formattazione.

Il fork resta volutamente circoscritto. Le modifiche future devono limitarsi all'adattatore del ciclo di vita text-input e ai test direttamente correlati. Quando una release ufficiale di Smithay esporrà hook equivalenti, torneremo al crate ufficiale e ritireremo il fork di compatibilità.

## 8. Acceptance gate / Criteri di accettazione

The implementation and CI acceptance gate is complete for the current scope:
- the 0.7-compatible patch is pinned and reproducible;
- Smithay helper-level lifecycle/idempotence tests and AureaOS adapter tests pass;
- the full workspace and DRM/GLES feature compile in GitHub Actions;
- stale targets are invalidated on committed lifecycle callbacks, independently of resource identity;
- no Smithay types leak into API/service crates;
- the exact patch revision and retirement condition are documented above.

Protocol-level Wayland client integration tests for every rejected request and destruction/focus interleaving remain a possible future expansion, not a blocker for this completed implementation scope.

L'implementazione e i criteri CI sono completati per l'ambito attuale:
- la patch compatibile con 0.7 è fissata e riproducibile;
- i test a livello helper Smithay per lifecycle/idempotenza e i test dell'adattatore AureaOS sono superati;
- il workspace completo e la feature DRM/GLES compilano in GitHub Actions;
- i destinatari obsoleti vengono invalidati dai callback lifecycle confermati, indipendentemente dall'identità della risorsa;
- nessun tipo Smithay fuoriesce nei crate API/servizi;
- la revisione esatta della patch e la condizione per ritirarla sono documentate sopra.

I test d'integrazione protocol-level con client Wayland per ogni richiesta rifiutata e per tutte le intercalazioni tra distruzione e focus restano un possibile ampliamento futuro, non un blocco per l'ambito implementativo completato.

## 9. Upstream references / Riferimenti upstream

- Smithay 0.7.0 text-input manager: https://github.com/Smithay/smithay/blob/v0.7.0/src/wayland/text_input/mod.rs
- Smithay 0.7.0 text-input handle: https://github.com/Smithay/smithay/blob/v0.7.0/src/wayland/text_input/text_input_handle.rs
- Current upstream text-input manager: https://github.com/Smithay/smithay/blob/master/src/wayland/text_input/mod.rs
- Current upstream text-input handle: https://github.com/Smithay/smithay/blob/master/src/wayland/text_input/text_input_handle.rs
- Smithay changelog: https://github.com/Smithay/smithay/blob/master/CHANGELOG.md


## Transition idempotence / Idempotenza delle transizioni

Callbacks are emitted only for actual active-state transitions: repeated Enable/Disable requests for the same resource do not create duplicate lifecycle notifications. Destroying the active resource clears its identity before deactivation is reported.

I callback vengono emessi soltanto per vere transizioni dello stato attivo: richieste Enable/Disable ripetute sulla stessa risorsa non generano notifiche duplicate. La distruzione della risorsa attiva ne azzera l'identità prima di segnalare la disattivazione.
