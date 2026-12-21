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

## Non ancora implementato

Pagina impostazioni (scelta server, elenco e rimozione delle app registrate) in stile Windows 11; callback `Unregistered` quando un'app viene rimossa; silenziamento per app; backend Flatpak `org.freedesktop.portal.Notification`. I nomi del protocollo in `wire.rs` seguono la specifica D-Bus di UnifiedPush così come l'ho intesa e sono verificati solo con il nostro connettore di test, **non ancora con una vera app UnifiedPush**: è il primo controllo da fare su Fedora.
