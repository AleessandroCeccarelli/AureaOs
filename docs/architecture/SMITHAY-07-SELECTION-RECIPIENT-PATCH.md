# Smithay 0.7 — Selection Recipient Identity Patch

**Status:** source-integrated in AureaOS main; Fedora build and runtime verification pending.  
**Smithay base:** `a0dac56eee7ff361dd707c64f987fd7feb24b210`  
**AureaOS Smithay fork branch:** `aurea/selection-recipient-identity`  
**Fork head:** `de538167e1b59220bb46b7c934cc7dec4148d82a`

## Purpose and ownership

The clipboard provider must authorize the exact Wayland client that issued a selection `receive` request. The compositor owns this authorization decision; Smithay owns protocol dispatch and therefore must preserve the requester's `ClientId` when invoking the compositor callback.

## Upstream limitation

In the pinned Smithay 0.7 selection API, `allow_selection_receive` receives the requesting `ClientId`, but `send_selection` does not. The latter is used for compositor-owned selection offers. Inferring the recipient from current keyboard focus is weaker than using the identity already present in the protocol request: focus is mutable and the callback can serve core data-device and data-control receive requests.

## Narrow fork change

- Add `client_id: wayland_server::backend::ClientId` to `SelectionHandler::send_selection`.
- Forward the exact `client_id` from `OfferReplyData::request` when dispatching `OfferReplySource::Compositor`.
- Do not change client-owned `receive_selection` behavior or selection ownership semantics.
- AureaOS maps that identity to its provider-issued `ClipboardClientId`, then calls `read_for(recipient, offer_id, mime_type)`. The provider rechecks the grant and exact offer generation.

## Security and lifecycle invariants

- The recipient identity comes from the Wayland request dispatch, never from request payload bytes or mutable focus state.
- Unknown/disconnected clients fail closed.
- The provider authorizes each read against the active offer ID and the recipient's current grant.
- MIME types are validated against the offer before a transfer starts.
- Payload streaming remains bounded and off the Wayland event loop.
- The patch does not add a second clipboard authority and does not expose storage or provider internals.
- The extension applies to core data-device and Smithay data-control offer receive dispatch because they share `OfferReplyData::request`.

## Upgrade and maintenance

Keep the fork based on Smithay 0.7.0 and pin AureaOS to an immutable commit. When rebasing, preserve the new callback argument and its forwarding call. Search all `SelectionHandler` implementations and `send_selection` invocations; update each explicitly. Do not silently fall back to focus-based recipient inference.

## Verification required on Fedora

1. Build the Smithay fork and AureaOS compositor with the workspace's pinned toolchain.
2. Run focused Smithay selection tests and AureaOS clipboard tests locally.
3. With two independent Wayland clients, verify that a client with ClipboardRead denied cannot read a compositor-owned offer even while another client is focused.
4. Verify allowed reads, focus changes, stale offer IDs, permission revocation during transfer and client disconnect.
5. Exercise core `wl_data_device` and enabled data-control receive paths independently.
6. Record exact commands, toolchain and results. No test or build is claimed by this document.

---

# Smithay 0.7 — Patch per l'identità del destinatario della selezione

**Stato:** sorgenti integrate in main di AureaOS; build Fedora e verifica runtime ancora da eseguire.  
**Base Smithay:** `a0dac56eee7ff361dd707c64f987fd7feb24b210`  
**Branch del fork Smithay AureaOS:** `aurea/selection-recipient-identity`  
**Testa del fork:** `de538167e1b59220bb46b7c934cc7dec4148d82a`

## Scopo e responsabilità

Il provider Clipboard deve autorizzare esattamente il client Wayland che ha inviato la richiesta `receive`. Il compositor possiede la decisione di autorizzazione; Smithay gestisce il dispatch del protocollo e deve quindi conservare il `ClientId` del richiedente quando invoca il callback del compositor.

## Limite dell'API upstream

Nell'API di selezione Smithay 0.7 fissata dal progetto, `allow_selection_receive` riceve il `ClientId` richiedente, mentre `send_selection` non lo riceve. Quest'ultimo callback serve le offerte di selezione create dal compositor. Dedurre il destinatario dal focus tastiera corrente è meno sicuro dell'utilizzo dell'identità già disponibile nella richiesta: il focus è mutabile e il callback serve sia il data-device core sia le richieste data-control.

## Modifica circoscritta al fork

- Aggiungere `client_id: wayland_server::backend::ClientId` a `SelectionHandler::send_selection`.
- Inoltrare il `client_id` esatto da `OfferReplyData::request` quando viene gestito `OfferReplySource::Compositor`.
- Non modificare il comportamento di `receive_selection` per le offerte possedute dai client né la semantica di ownership.
- AureaOS converte l'identità in `ClipboardClientId` del provider e invoca `read_for(recipient, offer_id, mime_type)`. Il provider verifica nuovamente il permesso e la generazione esatta dell'offerta.

## Invarianti di sicurezza e ciclo di vita

- L'identità del destinatario proviene dal dispatch della richiesta Wayland, mai dal payload della richiesta o dal focus mutabile.
- Client sconosciuti o disconnessi vengono rifiutati.
- Il provider autorizza ogni lettura rispetto all'ID dell'offerta attiva e al permesso corrente del destinatario.
- Il MIME viene validato rispetto all'offerta prima dell'avvio del trasferimento.
- Lo streaming resta limitato e fuori dal thread degli eventi Wayland.
- La patch non introduce una seconda autorità Clipboard e non espone storage o dettagli interni del provider.
- L'estensione vale per data-device core e data-control Smithay perché condividono `OfferReplyData::request`.

## Aggiornamento e manutenzione

Mantenere il fork basato su Smithay 0.7.0 e fissare AureaOS a un commit immutabile. Durante i rebase preservare il nuovo argomento del callback e il relativo inoltro. Cercare tutte le implementazioni di `SelectionHandler` e le invocazioni di `send_selection`, aggiornandole esplicitamente. Non ripiegare silenziosamente sulla deduzione del destinatario dal focus.

## Verifiche richieste su Fedora

1. Compilare il fork Smithay e il compositor AureaOS con la toolchain fissata nel workspace.
2. Eseguire localmente i test mirati di selezione Smithay e i test Clipboard AureaOS.
3. Con due client Wayland indipendenti, verificare che un client senza ClipboardRead non possa leggere un'offerta compositor-owned anche quando un altro client è a fuoco.
4. Verificare letture consentite, cambi di focus, ID offerta obsoleti, revoca durante il trasferimento e disconnessione.
5. Provare separatamente il percorso core `wl_data_device` e i percorsi data-control abilitati.
6. Registrare comandi esatti, toolchain e risultati. Questo documento non dichiara eseguiti build o test.
