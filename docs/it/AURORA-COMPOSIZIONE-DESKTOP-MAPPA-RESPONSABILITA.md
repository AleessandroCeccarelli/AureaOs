<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# Composizione desktop — Mappa delle responsabilità attuali

**Stato:** inventario delle sorgenti e mappa dei confini. Questo documento non approva un'implementazione e non introduce API.

## 1. Scopo

Mantenere modulare la composizione desktop. Ogni livello possiede una sola categoria di responsabilità: nessun manager deve assorbire presentazione Shell, ciclo di vita dei servizi, proprietà della sessione Linux e risorse del compositor.

## 2. Confini presenti nel codice

| Area | Sorgente attuale | Responsabilità visibile | Confine |
|---|---|---|---|
| Avvio del processo | `components/aurea-desktop/src/main.rs` | Diagnostica, preferenze, selezione del servizio layout tastiera, configurazione wallpaper, avvio Shell | Entry point e assemblaggio degli input desktop attuali |
| Factory desktop | `components/aurea-desktop/src/compositor_factory.rs` | Crea l'implementazione compositor fornita alla Shell | Adapter di costruzione del compositor |
| Applicazione Shell | `Aurea-Shell/aurea-shell/src/app.rs` | Crea controller/servizi Shell, avvia il worker compositor, coordina readiness, avvia Shell Runtime e gestisce l'arresto | Ciclo di vita dell'applicazione Shell e presentazione |
| Worker Shell | `Aurea-Shell/aurea-shell/src/app/compositor_worker.rs` | Crea il compositor sul thread proprietario, trasferisce la capability privata, attende il segnale di avvio ed esegue il dispatch | Ciclo di vita del thread compositor |
| Readiness Shell | `Aurea-Shell/aurea-shell/src/app/readiness.rs` | Attende l'inizializzazione del compositor e unisce il worker se l'inizializzazione fallisce | Solo handshake di avvio |
| Helper di arresto Shell | `Aurea-Shell/aurea-shell/src/app/shutdown.rs` | Pubblica la richiesta di arresto e attende il worker compositor | Solo meccanismi di arresto Shell |
| AURORA Runtime | `Aurea-Platform/aurea-runtime/src/runtime/` | Registra servizi, ordina dipendenze, avvia servizi ed esegue rollback/arresto | Ciclo di vita generico dei servizi; non è la composizione desktop |
| Aurea Session | `Aurea-Platform/aurea-session/src/session.rs` | Possiede Seat libseat e registrazioni dei dispositivi | Autorità della sessione e dei dispositivi di piattaforma |

## 3. Lacune di integrazione verificate

- `components/aurea-desktop/Cargo.toml` non dipende da `aurea-runtime` né da `aurea-session`.
- L'entry point desktop chiama `app::run_with_keyboard_layout_manager`; non costruisce `AuroraRuntime` e non chiama `AureaSession::open()`.
- `aurea-runtime` non ha dipendenze esterne ed espone `ServiceLifecycle: Send + Sync`, con `start()` e `stop()` sincroni.
- La registrazione Runtime viene chiusa quando inizia l'avvio. Il Runtime segue l'ordine delle dipendenze; se l'avvio di un servizio fallisce, arresta il servizio fallito ed esegue il rollback dei servizi già avviati in ordine inverso.
- `ShellRuntime` e `DesktopSession` sono concetti del ciclo di vita Shell. Non sono `AureaSession`, che possiede libseat.
- Il worker compositor viene creato e atteso dalla Shell. Questo ciclo di vita del worker non coincide con il registro servizi AURORA.

## 4. Discrepanza importante tra sorgente e contratto

L'attuale callback di `AureaSession::open()` conferma `SeatEvent::Disable` chiamando `seat.disable()` direttamente nella callback e solo dopo accoda `SessionEvent::Pause`. Questo comportamento non realizza la sequenza quiescenza-prima-della-conferma descritta in [Sospensione e conferma Disable della sessione](18-SESSION-DISABLE-QUIESCENCE-ACKNOWLEDGEMENT.md) e [Coordinatore sessione e politica di errore](20-SESSION-COORDINATOR-DISPATCH-AND-FAILURE-POLICY.md).

Il contratto architetturale è un vincolo per il target, non la prova che l'implementazione corrente della sessione lo rispetti già. La discrepanza va risolta prima di dichiarare disponibile un coordinatore di sessione di produzione.

## 5. Confini dei prossimi documenti modulari

Le decisioni sul ciclo di vita devono restare separate:

1. **Proprietà della composizione:** quale componente costruisce e possiede ogni risorsa di livello superiore.
2. **Sequenza di avvio:** prerequisiti e confini di readiness, senza incorporare i dettagli del rollback.
3. **Errore di avvio e rollback:** rilascio delle sole risorse acquisite con successo, con proprietà esplicita.
4. **Arresto normale:** blocco delle nuove operazioni, arresto servizi, quiescenza partecipanti e rilascio finale delle risorse.
5. **Integrazione del coordinatore sessione:** dispatch sul thread proprietario e transizioni Disable/Enable, coerenti con i documenti 18 e 20.

Ogni documento deve rimandare agli altri invece di duplicarne i contratti. Non creare un manager universale del ciclo di vita né API speculative tra servizi.

## 6. Esclusioni

Questa mappa non definisce trait Rust, struct coordinatrici, canali, enum di stato, timeout o nuove API Runtime. Non autorizza modifiche al codice, build, test, CI, generazione ISO o verifiche hardware.
