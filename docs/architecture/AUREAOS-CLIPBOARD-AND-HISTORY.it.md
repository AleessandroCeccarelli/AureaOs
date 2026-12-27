<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# Architettura Clipboard di AureaOS

### Deadline assolute dei trasferimenti

Il percorso IPC applica una deadline monotona assoluta di 35 secondi a ogni frame completo in ingresso (header e payload) e una deadline condivisa di 10 secondi a ogni risposta completa in uscita (status, lunghezza e payload). Nel percorso Wayland compositor-owned, ogni chunk scritto sul pipe del destinatario ha una deadline assoluta di 30 secondi condivisa tra tutte le scritture parziali. Il progresso parziale non rinnova queste scadenze; la cancellazione resta verificata durante la consegna. Questi limiti proteggono i worker da peer che inviano o consumano dati lentamente senza modificare il percorso nativo diretto implementazione del protocollo Wayland AureaOS tra due applicazioni Wayland.

## Proprietà

AureaOS possiede un unico provider Clipboard per la sessione desktop. Non è una funzionalità implementata dentro un'applicazione e non appartiene al Terminale, a Human Interfaces o a un altro client.

- **ClipboardService** è l'unica autorità in-process per l'offerta attiva, i metadati MIME, i permessi dei client e il ciclo di vita dei trasferimenti.
- **Shell** crea il provider una sola volta per sessione e ne gestisce il ciclo di vita.
- **Compositor** mantiene la proprietà e il ciclo di vita delle selezioni native; pubblica nello stato data-device Wayland del compositor soltanto le offerte originate dal provider AureaOS.
- **Desktop API** definisce i contratti condivisi per le applicazioni; non possiede la selezione attiva.
- **Le applicazioni** sono client. Pubblicano e richiedono dati attraverso lo stesso percorso di sistema; nessuna applicazione può creare un secondo provider Clipboard.

Il flusso è:

`Applicazione A → Wayland wl_data_device → Applicazione B` (copia/incolla ordinario); le offerte originate da AureaOS usano separatamente il percorso di lettura limitato del provider.

## Protocollo e trasferimenti

- I client Wayland nativi e Flatpak Wayland usano il protocollo standard `wl_data_device`.
- I MIME vengono validati e negoziati rispetto all'offerta della sorgente.
- I payload serviti da ClipboardService (incluse le offerte pubblicate dal Compositor e le letture tramite API AureaOS) sono trasferiti a blocchi limitati (64 KiB), con limite complessivo di 256 MiB e timeout di inattività di 30 secondi. Le selezioni Wayland native tra applicazioni restano sul percorso data-device Wayland diretto e non passano attraverso questi limiti del provider.
- I worker di trasferimento non devono bloccare l'event loop Wayland.
- Sostituzione dell'offerta, revoca dei permessi, cancellazione di una lettura o disconnessione della sorgente devono terminare i trasferimenti interessati e rilasciare la sorgente.
- Clipboard e drag-and-drop restano responsabilità distinte del protocollo.
- La compatibilità XWayland è un'integrazione separata e non deve introdurre una seconda autorità Clipboard.

## Integrazione nel Compositor

**Stato del runtime nativo — 26 dicembre 2026:** il percorso server-side data-device non è ancora implementato nel nuovo servizio Wayland. Il modulo Wayland attuale espone lo scaffolding iniziale di wl_compositor/wl_surface e un wl_seat senza capability; non contiene ancora wl_data_device_manager, wl_data_device, wl_data_source, wl_data_offer o gestione della selezione.

Il modello di proprietà previsto resta:

1. Il compositor possiede gli oggetti e il ciclo di vita del protocollo Wayland data-device e inoltra direttamente le selezioni native tra applicazioni.
2. ClipboardService resta l'unica autorità per le offerte originate dal provider AureaOS, i permessi, le letture limitate e la cronologia.
3. Le offerte provider-owned devono essere pubblicate nel data-device dal relativo adapter server e servite al client destinatario autenticato con il suo ID di protocollo.
4. Le selezioni native delle applicazioni non devono essere copiate nel provider per consentire il normale copia/incolla. La cattura testo per la cronologia è un'operazione separata, opt-in e limitata.
5. Il percorso IPC autenticato resta separato dal normale trasferimento Wayland; non deve diventare una seconda autorità di selezione.

Questi punti descrivono il contratto architetturale desiderato, non un'implementazione server già presente nel runtime nativo. Il campo Clipboard ancora trasportato dal CompositorCreateInfo è transitorio e non prova che il nuovo server Wayland consumi il provider.

## Adapter Wayland condiviso lato applicazione

L'implementazione riutilizzabile lato client si trova in `Aurea-APIs/aurea-wayland-clipboard`. Non è un secondo provider Clipboard né un servizio di sessione:

- `aurea-desktop-api` definisce il contratto asincrono e indipendente dalla tecnologia `TextClipboardBackend`.
- Human Interfaces fornisce `TextEditor` e `TextClipboardActions`, che consumano il contratto senza dipendere da un client toolkit o dai proxy Wayland.
- Ogni host applicativo Wayland che usa questo adapter deve possedere una sola istanza `WaylandClipboardClient` nel proprio event loop e può passare il relativo handle `WaylandClipboardBackend` ai controlli testuali condivisi.
- L'host deve collegare il data-device al seat, inoltrare le callback di selezione e sorgente, drenare le richieste e fornire un seriale ottenuto da un evento di input reale.
- La pubblicazione è confermata dopo l'installazione della sorgente e il flush della richiesta Wayland; il protocollo non fornisce una conferma separata che un destinatario abbia letto i dati.
- Copy, Cut e Paste dei controlli condivisi sono asincroni e cancellabili. Cut modifica il buffer soltanto dopo la conferma di pubblicazione e se il controllo e la selezione originali sono ancora validi.

**Matrice d'integrazione verificata sul sorgente:**

| Componente | Stato |
|---|---|
| `aurea-wayland-clipboard` | Adapter Rust condiviso implementato; limiti di coda, payload e sorgenti conservate documentati. |
| Host Wayland del Terminale | Primo host integrato: delega gli oggetti del protocollo data-device e inoltra le richieste della vista all'adapter condiviso. |
| Human Interfaces `TextEditor` | Contratto e dispatch asincrono implementati; non risulta ancora collegato a un'applicazione grafica reale. |
| Altri host Wayland first-party | Nessun secondo host indipendente individuato nel repository durante questa ricognizione; non va creato un host fittizio né dichiarata un'integrazione inesistente. |

Il modulo Clipboard dell'host Terminale resta un adattatore verso il backend condiviso, non un trasporto o provider speciale. Il suo percorso di selezione del terminale non dimostra da solo che i controlli `TextEditor` di Human Interfaces siano già cablati nelle applicazioni. Quando verrà introdotto un altro host Wayland first-party reale, dovrà riutilizzare lo stesso adapter o un'implementazione standard equivalente, senza socket, provider o registri di selezione paralleli.

## Stato dell'autorizzazione e lavoro restante

Le capability del provider sono distinte dall'identità dell'applicazione installata. I grant di sessione per i peer Wayland non sostituiscono il PermissionBroker e non devono essere usati per attribuire un'identità applicativa attendibile.

**IPC applicativo:** il codice IPC autenticato è collegato alla sessione Shell. clipboard_services::attach crea il provider, avvia la sessione cronologia e tenta l'avvio di ClipboardIpcSession con il resolver dei chiamanti e il permission-consent adapter. Se l'avvio fallisce, la Shell segnala il servizio non disponibile; non va quindi descritto come un listener sempre attivo senza considerare l'esito di startup.

**Integrazione server Wayland:** resta da implementare nel runtime nativo. Il provider è ancora presente nel campo transitorio CompositorCreateInfo, ma non è stata individuata una lettura del campo nel nuovo aurea-compositor/aurea-wayland. Il lato client condiviso è invece già usato da Aurea Terminal.

**Cronologia nativa:** ClipboardService espone gli hook per la cattura testo e la Shell avvia il motore di cronologia opt-in. Non è stato individuato nel nuovo server Wayland un callback di selezione che invii il testo a record_native_text. La cattura delle selezioni native non va quindi considerata integrata end-to-end.

## Comportamento delle applicazioni

Ogni applicazione è un normale client Clipboard. Human Interfaces può uniformare semantica dei comandi Copia, Taglia e Incolla, selezione e disponibilità dei menu, ma non costituisce un secondo trasporto o proprietario. Il Terminale non riceve implementazioni o privilegi speciali: usa lo stesso percorso Wayland di tutte le altre applicazioni.

## Continuità con Windows 11

Il Clipboard di AureaOS segue Windows 11, così chi arriva da altri sistemi ritrova ciò che conosce: `Ctrl+C` / `Ctrl+X` / `Ctrl+V`, le alternative `Ctrl+Insert` (copia), `Shift+Delete` (taglia) e `Shift+Insert` (incolla), e Taglia/Copia/Incolla nei menu contestuali. **Non esistono selezione primaria né incolla con il tasto centrale**: selezionare del testo non modifica mai il Clipboard e il compositor non pubblica `wp_primary_selection`. I controlli di testo risolvono le scorciatoie con `MenuCommand::from_key_event` e `MenuCommand::from_edit_key`. Il Terminale aggiunge il comportamento di Windows Terminal: `Ctrl+C` semplice copia e annulla la selezione quando c'è testo selezionato, altrimenti resta l'interruzione della shell; `Ctrl+Shift+C/V` restano come alias.

Cronologia Clipboard (19 dic 2026): la Shell (`Aurea-Shell/aurea-shell/src/clipboard_history/`) possiede un motore di cronologia opt-in, solo in memoria; la scelta è salvata in `$XDG_CONFIG_HOME/aureaos/clipboard-history.conf` e di default è disattivata. Nulla di ciò che viene copiato è scritto su disco e disattivarla cancella quanto conservato. Poiché le applicazioni copiano tramite `wl_data_device`, il compositor legge una sola volta il testo di una nuova selezione nativa (limite 1 MiB e 2 s, `server/selection_history.rs`) e lo passa al servizio come copia per la cronologia; le selezioni marcate dai gestori di password (`x-kde-passwordManagerHint`) non vengono mai lette. Per ora si conserva solo testo.

Pannello nel Launcher (19 dic 2026): un pulsante Fluent in alto a destra nel Launcher apre sulla sua destra un pannello in stile Windows 11 con le voci della cronologia, un pulsante Fluent con il cestino che la svuota e, a cronologia spenta, un invito ad attivarla. Il clic su una voce la rende selezione attiva (così `Ctrl+V` funziona in ogni client Wayland) e la inserisce nel campo di testo a fuoco tramite il percorso di inserimento testo della Shell, senza tasti sintetici. I testi vengono da `ClipboardHistoryText` in Human Interfaces (12 lingue).

`Win+V` (Super+V, senza altri modificatori) apre il Launcher con il pannello, oppure chiude il pannello se il Launcher è già aperto (`ShortcutAction::ShowClipboardHistory`). Il pannello non sopravvive al Launcher.

Mouse e tastiera condividono la stessa evidenziazione: passando su una riga o sul cestino si illumina e, con il pannello aperto, `Su`/`Giù` spostano la selezione, `Invio` incolla (o attiva il pulsante selezionato), `Canc` rimuove la voce selezionata ed `Esc` chiude prima il pannello. La scelta acceso/spento è anche un interruttore in Impostazioni > Privacy e sicurezza.

Non ancora fatto: voci di tipo immagine e file, la persistenza tra i riavvii. La parte nel compositor non è stata provata su una sessione reale.

## Curare la cronologia: fissati, ricerca e assistente (27 dic 2026)

Tre aggiunte nel motore della cronologia (`aurea-clipboard/src/history/curation.rs`), che arrivano al pannello tramite la Shell. Nessuna cambia il formato su disco né quello del protocollo IPC: i segni sono stato di sessione.

- **Voci fissate.** Fino a `MAX_PINNED_ENTRIES` (25). Una voce fissata sopravvive alla scadenza, al limite di voci (non conta nel limite) e al "Cancella" del pannello. Eliminare la voce, cancellare tutto (`clear`) o disattivare la cronologia fa dimenticare anche il fissaggio: la privacy vale più della comodità. Il contratto dello store riceve gli id protetti (`delete_expired`, `enforce_entry_limit`, `clear_except`). I limiti rigidi dello store in memoria prevalgono comunque sul fissaggio.
- **Ricerca.** `ClipboardService::search_history(query, limit)` cerca nell'anteprima di testo senza distinguere maiuscole e mette prima le voci fissate. Il pannello porta il testo digitato (`ClipboardHistoryPanelController::set_search_query`, al massimo 64 caratteri, azzerato alla chiusura) e la Shell pubblica le voci corrispondenti.
- **Porta per l'assistente (Aurea Intelligence).** Per impostazione predefinita nulla della cronologia è visibile all'assistente. L'utente condivide singole voci (`set_history_shared_with_assistant`) e `assistant_history()` restituisce solo quelle. Il servizio non autorizza il chiamante: il broker IPC deve comunque richiedere il consenso e la capacità `ClipboardHistoryRead`, e l'elaborazione remota resta dietro la capacità separata `AiRemoteProcessing`. Riprendere una voce, eliminarla, cancellare o disattivare la cronologia termina la condivisione.

Contratto del pannello: `ClipboardHistoryPanelRequest::TogglePin(id)` e `Search`; le voci portano `pinned`; `Clear` ora conserva le voci fissate. Da fare: il compositor deve disegnare il pulsante di fissaggio e la casella di ricerca e inviare queste richieste; i fissaggi non sopravvivono al riavvio (la cronologia è in memoria per scelta).

## Ambito del percorso standard

- **Tutte le applicazioni Wayland, Flatpak compresi.** La sandbox Flatpak espone il socket Wayland, quindi `wl_data_device` funziona per applicazioni con e senza sandbox. Il socket IPC nella cartella runtime non è visibile in una sandbox ed è solo per le applicazioni che usano l'API AureaOS.
- **Niente X11 né XWayland.** AureaOS è solo Wayland (`tools/iso/BUILD-STRATEGY.md`): non c'è un ponte per le selezioni X11 e le applicazioni X11 sono fuori ambito.
- **Menu contestuali.** I controlli di testo di Human Interfaces costruiscono il menu contestuale condiviso Taglia/Copia/Incolla (`TextEditor::context_menu_model`); il Terminale ha il proprio menu col tasto destro (Copia solo con una selezione, Incolla, Trova, Svuota scorrimento). Entrambi raggiungono il Clipboard solo tramite l'adapter Wayland standard.

## Stato delle verifiche

Provider, proprietà Shell, IPC autenticato e adapter client sono presenti nel sorgente. Il server data-device nativo e il bridge effettivo provider↔compositor restano da integrare. In questa sessione non sono stati eseguiti build, test, CI, ISO o verifiche runtime tra applicazioni. L'integrazione sorgente non equivale al completamento runtime.


## Pubblicazione delle offerte applicative nel data-device

Le offerte applicative autorizzate tramite Clipboard IPC/provider e le selezioni native Wayland sono due percorsi distinti. Una futura integrazione server dovrà pubblicare le offerte provider-owned nel data-device con un'associazione di generazione e autorizzare la lettura in base al client Wayland destinatario effettivo. L'ID del proprietario dell'offerta non sostituisce l'identità del destinatario.

Questa pubblicazione non è ancora implementata nel runtime Wayland nativo. Il campo Clipboard del vecchio CompositorCreateInfo è un residuo transitorio; non dimostra l'esistenza di un SelectionHandler attivo. Il listener IPC, invece, viene avviato dalla Shell tramite ClipboardIpcSession, con errore di startup gestito come servizio non disponibile.
