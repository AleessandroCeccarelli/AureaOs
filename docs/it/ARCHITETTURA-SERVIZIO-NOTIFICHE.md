<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# Servizio notifiche AureaOS

**Stato:** manager, trasporto D-Bus di sessione e controller di presentazione lato Shell implementati nel sorgente; presentazione su superfici Wayland native non ancora integrata
**Revisione:** 26 dicembre 2026
**Crate:** `Aurea-APIs/aurea-notifications`  
**Controparte inglese:** [Aurea Notification Service](../architecture/AUREA-NOTIFICATION-SERVICE.md)

## Decisione

Le notifiche di sistema sono un unico servizio condiviso. Ogni applicazione, di prima o di terza parte, pubblica attraverso il contratto `NotificationProvider` di `aurea-desktop-api`; nessuna applicazione disegna superfici di notifica, tiene una propria cronologia o implementa un proprio Non disturbare. È la regola di piattaforma per cui notifiche, aspetto, accessibilità e permessi sono esperienze condivise.

## Responsabilità

I contratti (richiesta, urgenza, categoria, durata, azioni, politica di consegna, eventi del ciclo di vita, `NotificationProvider`, `NotificationCenterProvider`) stanno in `aurea-desktop-api`. Il crate `aurea-notifications` è l'implementazione fidata che sta dietro di essi. Un file, una responsabilità, un manager:

| File | Responsabilità |
|---|---|
| `manager.rs` | `NotificationManager`: l'unico punto che combina identità, politica, limite di frequenza, cronologia, scadenza, eventi e presentazione |
| `scoped.rs` | `ScopedNotifier`: un provider legato a una sola identità di produttore; un'applicazione può pubblicare e chiudere solo come se stessa |
| `source.rs` | `NotificationSource`: id e categoria del produttore assegnati dal livello fidato; un'applicazione non può rivendicare l'identità di sistema |
| `record.rs` | `NotificationRecord` e il suo stato (attiva, chiusa, scaduta, con azione eseguita) |
| `history.rs` | cronologia limitata in memoria |
| `rate_limit.rs` | limite a finestra scorrevole per produttore (il principal di sistema è escluso) |
| `expiry.rs` | tempo a schermo in base a urgenza e durata richiesta; le notifiche critiche restano finché non vengono chiuse |
| `ids.rs` | identificatori opachi e univoci |
| `events.rs` | distribuzione degli eventi del ciclo di vita; gli eventi portano solo metadati |
| `sink.rs` | `PresentationSink`: come Aurea System OSD nella Shell mostra e ritira le notifiche |
| `clock.rs` | orologio monotono iniettabile |

## Comportamento

- **Politica.** `NotificationPolicy` dell'API decide per ogni notifica: mostrare, tenere solo nel centro notifiche o sopprimere. Le notifiche critiche aggirano Non disturbare. Solo quelle che la politica lascia passare arrivano al sink di presentazione; le altre restano nella cronologia del centro.
- **Proprietà.** Solo il produttore o il sistema può chiudere una notifica. Gli identificatori di azione sono validati rispetto alla notifica originale; le applicazioni non forniscono mai callback o comandi.
- **Lock.** Le modifiche di stato avvengono sotto un solo lock; sink e sottoscrittori degli eventi vengono chiamati dopo il rilascio.
- **Autorizzazione.** L'adattatore del permission broker `AuthorizedNotificationProvider` esiste già in `aurea-desktop-api`; collegare un chiamante autenticato a un `ScopedNotifier` spetta al futuro trasporto.

## Trasporto (implementato)

La Shell possiede un `NotificationManager` per sessione e lo espone sul D-Bus di sessione come standard `org.freedesktop.Notifications` (spec 1.2): tutte le app, Flatpak incluse, notificano sul canale Linux usuale. Modulo: `aurea-shell/src/notification_bus/`.

- **Mappatura.** `Notify` diventa una `NotificationRequest`: markup rimosso, titolo ≤ 256 e corpo ≤ 2048 caratteri, al massimo 4 azioni con etichetta, `urgency=2` ridotta a Normale per le app, categoria mappata solo su Communication/Download/General, timeout mappato in durata.
- **Identità.** Il mittente è risolto dalla connessione al bus tramite il resolver di `aurea-security`; se non verificabile, la chiamata usa un'identità condivisa «non verificata» con un proprio limite di frequenza.
- **Id.** Gli id numerici freedesktop sono legati al proprietario: solo lui può sostituire o chiudere la notifica.
- **Segnali.** `NotificationClosed` (1 scaduta, 2 chiusa), `ActionInvoked` e `ActivationToken` (Desktop Notifications 1.3) sono emessi dagli eventi di ciclo di vita.
- **Clic per portare in primo piano.** Un clic sul corpo della notifica invoca l'azione `default`. Prima, il livello di presentazione chiede al compositor un token `xdg_activation_v1` e lo passa a `NotificationManager::provide_activation_token`; il servizio emette `ActivationToken(id, token)` e poi `ActionInvoked(id, "default")`. `aurea-notification-client` riporta entrambi come `NotificationEvent`, solo per le notifiche dell'applicazione stessa; il Terminale risponde mostrando la scheda e chiamando `xdg_activation_v1.activate`. Senza token (presentatore che non lo ha ancora, o compositor senza il protocollo) cambia solo la scheda e il focus resta al compositor. `ToastRequest::Invoke` porta ora un `activation_token` opzionale e la shell (`apply_toast_requests`) lo inoltra prima dell'azione; un token vuoto viene ignorato. **Da fare:** il compositor deve ottenere il token al clic e riempire il campo; il centro notifiche segue lo stesso percorso.
- **Capacità.** Solo `body` e `actions`.

## Presentazione

Il servizio notifiche è collegato alla Shell: NotificationManager, NotificationBusSession, ToastSink, NotificationToastController e controller del centro notifiche/settings sono creati e collegati nel runtime Shell. La Shell espone inoltre OsdController e i controller Quick Settings tramite il canale interazioni. aurea-panel-raster contiene i builder grafici per toast, centro, Quick Settings e OSD. Tuttavia, il runtime Wayland nativo corrente non possiede ancora ruoli/superfici Shell, renderer di scena o consumer che disegnino questi snapshot. La descrizione visiva seguente è quindi il target di prodotto e non prova una presentazione end-to-end già funzionante.

**Movimento d'entrata.** Un nuovo toast scorre di 36 px da destra mentre appare in dissolvenza (280 ms, ease-out cubico; completamente opaco poco prima della fine dello scorrimento, così il testo non si legge mai semitrasparente) e le card sotto scendono fluide nei loro posti invece di saltare. La curva e lo spostamento della pila sono funzioni pure in `notification_toast_motion`; il controller dei toast ricorda quando ogni notifica è apparsa la prima volta (una notifica solo aggiornata non rifà l'animazione) ed espone l'avanzamento con lo snapshot, come la dissolvenza dell'OSD. Con "riduci animazioni" i toast compaiono già assestati. La rimozione non è ancora animata: una card chiusa sparisce e quelle sotto salgono di colpo.

## Tile delle impostazioni rapide

Il pannello che si apre dal contenitore di sistema della Dock (volume, Bluetooth, rete) inizia con i tile a interruttore: **Non disturbare** per primo, **Modalità aereo** di fianco. Non disturbare imposta la policy delle notifiche su solo prioritarie. Modalità aereo blocca o sblocca tutte le radio tramite rfkill di Linux (stato da `/sys/class/rfkill`, modifiche da `/dev/rfkill`); è indicata come non disponibile se la macchina non ha radio o se un interruttore hardware ne tiene una bloccata. Un tile che non può funzionare è disegnato disattivato, mai come controllo funzionante. La Shell pubblica lo stato (`QuickTilesController`), il compositor lo disegna e rimanda i clic; la geometria di pannello e tile (`quick_tiles_layout`) è condivisa da disegno e input. Sotto i tile ci sono due slider reali, **luminosità** e **volume** (`QuickSlidersController`, `quick_sliders_layout`). Il servizio della Shell (`quick_sliders`) legge i backend di schermo e audio solo a pannello aperto (subito all'apertura, poi ogni secondo), applica il livello a cui l'utente trascina e pubblica ciò che rilegge; un servizio mancante (nessuna retroilluminazione, nessun `wpctl`) è pubblicato come assente e il suo slider non viene disegnato. Il compositor disegna binario e cursore e segue il trascinamento (pressione sul binario, movimento, rilascio; il trascinamento continua anche fuori dalla riga; trascinare il volume da muto lo riattiva; la luminosità non scende sotto il 5 %). Un clic sull'icona dell'altoparlante silenzia. Le icone sono simboli Fluent sopra il pannello e seguono lo stato (sole/sole basso, altoparlante/basso/muto). Le vecchie righe segnaposto (Night Shift, rete, Bluetooth, media) sono state rimosse: non avevano dati e avevano testo italiano fisso, e un controllo non disponibile non deve sembrare funzionante. Torneranno quando esisteranno i servizi. Gli slider non sono mai stati visti su uno schermo reale.

## Centro notifiche

Win+N apre (e chiude) il centro notifiche: un pannello sul bordo destro con tutto ciò che non è stato ancora chiuso, la più recente in alto, comprese le notifiche già uscite dallo schermo o trattenute da Non disturbare. Ogni riga ha la X Fluent; "Cancella tutto" nell'intestazione svuota il centro. Un clic fuori lo chiude. La Shell pubblica `NotificationCenterController` da `NotificationManager::center_entries()`; i clic tornano come `CenterRequest` (`remove_from_center`, `clear_history`). La geometria di pannello e righe (`notification_center_layout`) è condivisa da disegno e input. Il centro mostra le voci più recenti che entrano; scorrimento, raggruppamento e impostazioni per app non ci sono.

## Non ancora implementato

Cronologia durevole, ore silenziose e raggruppamento. I tasti del volume (XF86 audio alza/abbassa/muto) sono consumati dal compositor, riportati come fatti `HardwareKey` e applicati dalla Shell (`hardware_keys`) all'uscita predefinita PipeWire tramite `wpctl` (`aurea-system-status::WpctlVolume`, passi di 5 punti, cambiare il volume toglie il muto); l'OSD mostra il livello riletto dal servizio audio e non mostra nulla se non è raggiungibile. I tasti luminosità cambiano la retroilluminazione dello schermo integrato a passi di 5 punti (mai sotto il 5 %): si legge `/sys/class/backlight` (prima firmware, poi platform, poi raw) e si scrive tramite systemd-logind `Session.SetBrightness`, quindi senza root; senza retroilluminazione (PC fisso) non succede nulla e non si mostra nulla. I monitor esterni (DDC/CI) non sono gestiti. Gli adattatori `wpctl` e logind non sono mai stati provati su hardware reale. Le icone Fluent Airplane, Brightness High e Luna sono mappate (`SymbolName::Airplane`, `DisplayBrightness`, `DoNotDisturb`) e l'OSD della luminosità le usa; i tile del Quick Settings disegnano le icone Luna e Aereo come texture GPU sopra il pannello (così seguono la sua animazione; bianche su un tile attivo, attenuate se non disponibile). Toast e OSD non sono ancora verificati in una sessione reale. La cronologia vive solo in memoria.

## Primo produttore: Aurea Terminal

Aurea Terminal segnala i comandi durati 10 secondi o più e terminati mentre la finestra o la scheda non erano osservate, usando solo `NotificationProvider` (non dipende da questo crate). La vista del Terminale accetta un provider opzionale; **oggi non ne è collegato nessuno**, quindi non compare alcuna notifica. Vedi [Aurea Terminal](../apps/aurea-terminal/README.it.md).

## Roadmap

Si completa prima il blocco Terminale; poi riprende il blocco delle notifiche di sistema: il trasporto è fatto; seguono il sink di presentazione (toast/OSD) e il centro notifiche.
