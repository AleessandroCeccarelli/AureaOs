<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# Servizio notifiche AureaOS

**Stato:** nucleo implementato nel sorgente e verificato con test unitari; non integrato con produttori, trasporto o presentazione nella Shell  
**Revisione:** 18 dicembre 2026  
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

## Non ancora implementato

Trasporto D-Bus e collegamento dell'autenticazione del chiamante, sink di presentazione nella Shell/OSD, interfaccia del centro notifiche, cronologia durevole, pianificazione delle ore silenziose, localizzazione dei testi e raggruppamento. Il servizio è in-process e la cronologia vive solo in memoria.

## Primo produttore: Aurea Terminal

Aurea Terminal segnala i comandi durati 10 secondi o più e terminati mentre la finestra o la scheda non erano osservate, usando solo `NotificationProvider` (non dipende da questo crate). La vista del Terminale accetta un provider opzionale; **oggi non ne è collegato nessuno**, quindi non compare alcuna notifica. Vedi [Aurea Terminal](../apps/aurea-terminal/README.it.md).

## Roadmap

Si completa prima il blocco Terminale; poi riprende il blocco delle notifiche di sistema con trasporto, collegamento dell'autenticazione, sink della Shell e centro notifiche.
