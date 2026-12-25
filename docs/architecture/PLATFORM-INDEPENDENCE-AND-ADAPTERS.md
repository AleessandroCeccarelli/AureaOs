<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# AureaOS — Service Ownership and Platform Boundaries

- Stato: **decisione architetturale vincolante**
- Ambito: tutti i crate, servizi, applicazioni e componenti AureaOS.
- Obiettivo: **zero dipendenze legacy compositor backend in ogni componente AureaOS**.
- Riferimento operativo: [Matrice di proprietà dei servizi](legacy compositor backend-SERVICE-OWNERSHIP-MATRIX.md).

## 1. Decisione

AURORA non sarà un clone di un framework esterno e non ne copierà la suddivisione interna. Non realizzerà una corrispondenza uno-a-uno tra ogni tipo, trait, manager o backend esterno e un nuovo tipo AureaOS.

legacy compositor backend è una dipendenza transitoria da eliminare completamente da tutti i componenti del progetto. Non è un framework di riferimento, un'architettura da replicare o un'autorità sulle responsabilità di AureaOS.

Il progetto parte dai propri domini e dai comportamenti richiesti dal prodotto. Per ogni dominio AureaOS definisce:
- responsabilità e confini;
- stato posseduto e relativo lifecycle;
- policy e regole di sicurezza;
- API e contratti tra servizi;
- eventi e flussi di dati necessari;
- integrazioni esterne strettamente necessarie.

Solo dopo aver definito questi elementi si scelgono le API Linux o gli standard interoperabili da usare ai confini. Non si introduce un'astrazione per imitare una API legacy compositor backend e non si crea un manager generico senza consumatori e semantica reali.

## 2. Cosa possiede AureaOS

AureaOS possiede il comportamento del proprio sistema, non i driver hardware o gli standard pubblici.

| Dominio | Proprietario AureaOS | Responsabilità |
|---|---|---|
| Input | Aurea Input | Identità e capacità dei dispositivi, lifecycle, tastiere e layout, scorciatoie, puntamento, touch, gesture, penna, Tablet Pad, calibrazione e policy. |
| Sessione e dispositivi | AureaOS Platform | Sessione utente, autorizzazioni, accesso ai device, sospensione, ripresa, hotplug e cleanup. |
| Video e output | Aurea Video / Platform | Inventario display, configurazione, policy multi-monitor, modeset, presentazione, sincronizzazione e recovery. |
| Rendering | Aurea Renderer | Risorse grafiche, superfici renderizzabili, scene, composizione, danni, frame e lifecycle del renderer. |
| Compositor | Aurea Compositor | Finestre, superfici, focus, stacking, popup, workspace, routing input e coordinamento della presentazione. |
| Server Wayland | Aurea Compositor | Client, seat, risorse, global, protocolli standard e interoperabilità con applicazioni Wayland. |
| Shell | Aurea Shell | Dock, launcher, pannelli, OSD, notifiche visuali, Quick Settings e interazione desktop. |
| Servizi applicativi | Servizi AureaOS dedicati | Clipboard, notifiche, power, color, capture, font, testo, storage e gli altri domini già presenti nel workspace. |

Questa tabella assegna la proprietà; non afferma che ogni comportamento sia già implementato.

## 3. Infrastrutture esterne ammesse

AureaOS può usare direttamente infrastrutture mantenute e standardizzate quando sono il livello corretto:
- kernel Linux, driver, HID ed evdev;
- libinput e udev per input e discovery;
- libseat per accesso e lifecycle della sessione grafica;
- DRM/KMS, GBM, EGL, Mesa e API grafiche per dispositivi e presentazione;
- librerie e specifiche Wayland per protocolli e interoperabilità;
- PipeWire e gli altri servizi Linux scelti esplicitamente dal progetto.

Usare queste infrastrutture non significa delegare loro le policy AureaOS. Per esempio, libinput può fornire eventi e capacità osservate; Aurea Input decide come rappresentarli, coordinarli, configurarli e applicare le policy del prodotto. Il kernel e i driver restano responsabili dell'hardware: AureaOS non li riscrive.

Wayland resta uno standard interoperabile, non un framework da clonare. AureaOS implementa i comportamenti del proprio compositor e i protocolli necessari usando le API Wayland appropriate. Non inventa un protocollo privato per sostituire uno standard disponibile.

## 4. Regole di progettazione dei servizi

1. **Dominio prima della libreria.** Il modello nasce dalle responsabilità AureaOS, non dai tipi di una dipendenza.
2. **Un proprietario per ogni stato.** Non duplicare manager, registri, code o lifecycle tra servizio e compositor.
3. **Contratti piccoli e semantici.** Esporre solo dati e operazioni realmente necessari ai consumatori.
4. **Dipendenze orientate verso i contratti.** I servizi non importano tipi del compositor, legacy compositor backend o risorse Wayland.
5. **Adattatori al bordo.** Le API esterne sono confinate nei moduli che le utilizzano; i tipi esterni non diventano il modello interno AureaOS.
6. **Modularità motivata.** File piccoli e una responsabilità per file; manager coordinatori solo quando esiste un vero lifecycle da coordinare.
7. **Niente framework universale prematuro.** Non creare un bus, plugin ABI, provider registry o astrazione generica senza più consumatori e requisiti verificati.
8. **Niente duplicazione degli standard.** Riutilizzare protocolli e API pubbliche; possedere policy e semantica del prodotto.
9. **Nessuna perdita di comportamento.** La rimozione di legacy compositor backend non autorizza a eliminare funzioni esistenti o a dichiarare completato un percorso non collegato.
10. **Nessun vincolo ereditato.** Un'API o una struttura legacy compositor backend non giustifica una struttura equivalente in AureaOS.

## 5. Strategia di eliminazione

La rimozione riguarda l'intero workspace, non solo `aurea-compositor`. L'inventario deve includere:
- dipendenze dirette e transitive nei manifest Cargo e nel lockfile;
- crate client e strumenti, compreso ogni eventuale toolkit derivato da legacy compositor backend;
- import, macro delegate, trait, tipi, feature e adapter;
- backend input, sessione, DRM/KMS, rendering e Wayland;
- codice generato, script, workflow CI, packaging e documentazione;
- test che verificano comportamenti AureaOS e test che verificano soltanto dettagli interni legacy compositor backend.

La sequenza di lavoro è per domini e dipendenze reali, non per riprodurre l'albero di legacy compositor backend:

1. Mappare ogni dipendenza legacy compositor backend con i suoi call site, i consumatori e il comportamento che oggi abilita.
2. Identificare i servizi AureaOS già esistenti e assegnare loro la proprietà dello stato e delle policy mancanti, senza duplicare ciò che è già implementato.
3. Separare i contratti tra domini dalle API di integrazione Linux/Wayland.
4. Spostare i percorsi di produzione verso i servizi AureaOS in blocchi coerenti, mantenendo un solo proprietario per ogni comportamento.
5. Eliminare i percorsi legacy compositor backend divenuti inutilizzati; non mantenerli come fallback permanente.
6. Rimuovere la dipendenza e le feature legacy compositor backend dal grafo Cargo solo quando nessun componente le richiede più.
7. Verificare che nessun crate AureaOS dipenda direttamente o transitivamente da legacy compositor backend.

Non è richiesto di conservare la struttura di legacy compositor backend, né di ricreare ogni sua API. Le funzioni che AureaOS non richiede non devono essere reimplementate.

## 6. Criteri di completamento

La migrazione è completa solo quando:
- nessun manifest o dipendenza transitiva del workspace introduce legacy compositor backend o un suo toolkit client;
- nessun componente AureaOS importa o espone tipi legacy compositor backend;
- tutti i servizi possiedono il proprio stato, policy, lifecycle e cleanup;
- i flussi di produzione usano i contratti AureaOS e le API standard/Linux appropriate;
- non esistono duplicati temporanei rimasti attivi o fallback nascosti;
- i protocolli Wayland necessari funzionano con client reali;
- build, test mirati e prove hardware pertinenti sono stati eseguiti e registrati.

## 7. Repository e disciplina operativa

- Lavorare esclusivamente su `main`; non creare branch alternativi.
- Prima di ogni modifica leggere il contenuto e lo SHA correnti del file.
- Non usare force push.
- Non rimuovere dipendenze prima di aver identificato e migrato tutti i consumatori.
- Non considerare verdi i test come prova di indipendenza architetturale.
- Non considerare una compilazione riuscita come prova di funzionamento hardware.
- Aggiornare insieme al codice i confini architetturali e la documentazione che diventano obsoleti.

## 8. Decisioni precedenti superate

Le precedenti indicazioni che descrivevano legacy compositor backend come framework compositor da mantenere, provider sostituibile, percorso approvato GLES tramite legacy compositor backend o base da estendere con patch non sono più valide come direzione architetturale. Restano riferimenti storici per capire il codice esistente, non vincoli per il nuovo design.

La matrice [legacy compositor backend-SERVICE-OWNERSHIP-MATRIX.md](legacy compositor backend-SERVICE-OWNERSHIP-MATRIX.md) descrive i domini e le responsabilità. Questa decisione stabilisce il principio superiore: AureaOS progetta i propri servizi in base al prodotto e non ricostruisce legacy compositor backend sotto un altro nome.
