# Notifiche push di AureaOS (UnifiedPush)

Le notifiche locali (`org.freedesktop.Notifications`) servono alle app in esecuzione sul dispositivo. La **push** sveglia un'app *non* in esecuzione, da un server. AureaOS segue il modello aperto **UnifiedPush**: sul dispositivo è il *distributore* e il server lo sceglie l'utente. Nessun servizio centrale AureaOS, nessun fornitore obbligato.

## Flusso

1. L'app chiama `Register(service, token, description)` su `org.unifiedpush.Distributor.aureaos`. `service` deve essere il nome bus che il chiamante possiede davvero (verificato con `GetNameOwner`).
2. AureaOS crea un topic casuale e segreto e restituisce l'endpoint `https://<server>/aurea-<32 hex>`, che l'app dà al proprio backend.
3. Il backend fa POST su quell'endpoint. AureaOS ascolta lo stream JSON del server (compatibile ntfy) e chiama `Message(token, byte, id)` sull'app (`/org/unifiedpush/Connector`). Un'app ferma viene avviata dal bus.
4. L'app mostra ciò che vuole con la normale API delle notifiche: push e notifiche restano separate, così i toast hanno un solo aspetto.

## Struttura

`Aurea-APIs/aurea-push` è logica pura (niente D-Bus, niente schermo); `Aurea-Shell/aurea-shell/src/push_bus` la collega al bus. Un file, una responsabilità: `model`/`topic`/`server`, `registrations`/`registration_file`/`registration_store`, `ntfy`/`base64`/`backoff`, `transport`/`ntfy_http`, `sink`/`manager`; nella Shell `wire`, `distributor`, `delivery`, `session`.

## Regole

- Solo il proprietario di un token può registrarlo di nuovo o rimuoverlo.
- Ogni messaggio è consegnato una volta (si tiene l'ultimo id) e riprende dopo il riavvio; payload oltre 64 KiB scartati, mai troncati.
- Cambiare server cambia ogni endpoint; ogni app riceve il nuovo (`NewEndpoint`).
- Il server predefinito è `https://ntfy.sh` finché l'utente non ne sceglie uno; i topic non sono indovinabili ma chi gestisce il server vede i metadati del traffico, per questo l'auto-ospitazione è supportata.

## Pagina Impostazioni

Impostazioni ha la sezione **Notifiche** (barra laterale, dopo Audio) con Non disturbare (attivo = solo prioritarie), l'indirizzo del server push e le app registrate per la push, ciascuna con il pulsante Rimuovi. La Shell pubblica una proiezione (`NotificationSettingsController`), il compositor la disegna e rimanda i clic come richieste, che la Shell applica (modulo `notification_settings`). L'indirizzo del server è un campo modificabile: il clic avvia una modifica di `SettingsTextFieldController` (campo di testo a riga singola riutilizzabile delle Impostazioni, in `aurea-desktop-api`); il compositor gli instrada i tasti (Invio conferma, Esc o un clic altrove annulla, Ctrl+Backspace cancella una parola, Ctrl+A svuota) e il testo confermato arriva alla Shell come `SetPushServer`, che lo valida con `PushServer::parse` e lo applica con `PushManager::set_server`. Un indirizzo rifiutato mostra un messaggio localizzato e mantiene il server precedente. Se la push non è attiva la pagina lo dice invece di mostrare controlli morti. Ora la barra laterale è cliccabile per tutte le sezioni; la sua geometria è condivisa da disegno e input (`settings_sidebar_layout`).

## Non ancora implementato

callback `Unregistered` quando un'app viene rimossa; silenziamento per app; backend Flatpak `org.freedesktop.portal.Notification`. I nomi del protocollo in `wire.rs` seguono la specifica D-Bus di UnifiedPush così come l'ho intesa e sono verificati solo con il nostro connettore di test, **non ancora con una vera app UnifiedPush**; la pagina non è mai stata vista su uno schermo reale.
