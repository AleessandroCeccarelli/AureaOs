<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# AureaOS Roma — Aurea AI, pacchetti Provider e Bus di contatto

- Stato: decisione architetturale approvata per AureaOS Roma.
- Destinazione: AureaOS Roma, Fedora Linux 45.
- Primo pacchetto provider: OpenAI / ChatGPT.
- Direzione futura: pacchetti provider scollegabili dietro un unico contratto stabile; nessun altro provider è promesso per Roma.
- Contratti pubblici per le applicazioni: `aurea-desktop-api`.
- Lingua: edizione italiana; vedere anche la [versione inglese](AUREAOS-ROMA-CHATGPT-INTEGRATION-AND-CAPABILITY-BUS.md).
- Sicurezza e privacy: questa decisione è subordinata ai contratti [Sicurezza dell'interfaccia privilegiata Aurea AI](AUREA-AI-PRIVILEGED-INTERFACE-SECURITY.md), [Consapevolezza visiva e privacy](AUREA-VISUAL-AWARENESS-AND-PRIVACY.md) e [Piano di controllo del sistema](AUREA-SYSTEM-CONTROL-PLANE.md).

## 1. Decisione di prodotto

Aurea AI è una **console di comando del sistema e un gateway delle capacità**, non un modello di intelligenza artificiale indipendente. È una funzionalità opzionale di AureaOS che l'utente può attivare o disattivare completamente dalle Impostazioni.

AureaOS pubblica le capacità di sistema utilizzabili. Aurea AI le presenta e le governa, applica la policy di sicurezza e privacy di AureaOS e media ogni richiesta. Un provider collegato fornisce l'intelligenza che comprende le richieste dell'utente e propone i comandi. Il provider non decide quali permessi esistono.

La relazione approvata è:

`Capacità e servizi AureaOS → Aurea AI (policy e permessi) → Bus di contatto Provider → Pacchetto Provider collegato → Provider AI`

Per Roma, il primo pacchetto collegato sarà ChatGPT/OpenAI. In futuro altri pacchetti potranno collegare provider differenti senza modificare i contratti delle capacità di AureaOS o il modello dei permessi di Aurea AI.

## 2. Responsabilità e autorità

| Livello | Responsabilità | Non deve |
|---|---|---|
| Servizi AureaOS | Possiedono stato, capacità ed esecuzione del sistema; espongono interfacce tipizzate e versionate. | Delegare al provider la proprietà dello stato o della policy di sicurezza. |
| Aurea AI | Console di comando opzionale; individua le capacità disponibili; applica policy, autorizzazioni, consenso, conferme, filtri del contesto e validazione delle richieste. | Diventare un modello, fidarsi ciecamente dell'output del provider o consentirgli di concedersi permessi. |
| Bus di contatto Provider | Canale di comunicazione scollegabile e versionato per richieste, contesto, risposte in streaming, proposte strutturate, risultati, cancellazione e stato. | Gestire permessi, credenziali, capacità di sistema o esecuzione privilegiata. |
| Pacchetto Provider (la “scatola”) | Racchiude tutto ciò che è specifico di un provider: client API, traduzione dei protocolli, autenticazione, metadati dei modelli, streaming ed errori. | Aggirare Aurea AI, esporre interfacce OS privilegiate o eseguire autonomamente operazioni di sistema. |
| Provider AI | Comprende la richiesta dell'utente, ragiona sul contesto e sugli strumenti ricevuti e restituisce risposte o proposte strutturate. | Accedere direttamente ai servizi OS, ai permessi, ai segreti o a IPC privilegiati. |

**L'autorità non viene mai trasferita al provider.** AureaOS possiede ed esegue le capacità. Aurea AI decide la policy e media i permessi. Il bus trasporta soltanto messaggi. Il provider fornisce soltanto l'intelligenza del modello.

## 3. Impostazioni e ciclo di vita per l'utente

Aurea AI deve avere una sezione dedicata e facilmente individuabile nelle Impostazioni di sistema.

- **Interruttore generale:** attiva o disattiva completamente Aurea AI. Quando è disattivata, il sistema non deve inviare richieste AI, mantenere sessioni provider, acquisire contesto per l'AI o accettare proposte provenienti dal provider.
- **Gestione provider:** mostra il pacchetto collegato, lo stato della connessione e le funzionalità supportate. In Roma sarà inizialmente disponibile soltanto ChatGPT.
- **Collegamento / accesso:** avvia il flusso di autenticazione supportato dal provider, preferibilmente tramite browser di sistema quando disponibile. L'utente si autentica direttamente presso il provider e usa il proprio account, il proprio piano e le eventuali abilitazioni API.
- **Scollegamento / logout:** revoca o cancella la connessione locale, annulla le richieste attive, chiude gli stream, rilascia il contesto temporaneo e invalida le autorizzazioni di sessione. Desktop e sistema operativo continuano a funzionare normalmente.
- **Cambio pacchetto:** in futuro sarà possibile scollegare un provider e collegarne un altro compatibile. Non dovrà essere necessario modificare le API delle capacità OS o il modello dei permessi.
- **Informative:** prima dell'attivazione, spiegare identità del provider, modalità di accesso, dati che lasciano il dispositivo, condizioni note di conservazione/addestramento e possibili costi.

Un abbonamento ChatGPT non deve essere presentato come se includesse automaticamente l'utilizzo delle API. Il pacchetto deve seguire il percorso di autenticazione e le abilitazioni API realmente disponibili all'utente e segnalare eventuali costi API separati. AureaOS non stabilisce prezzi, piani account o policy sui dati del provider.

La disattivazione di Aurea AI deve essere reale, non un semplice interruttore grafico. Le funzioni non AI del sistema restano disponibili.

## 4. Pacchetti Provider: le “scatole” scollegabili

Ogni integrazione provider è racchiusa dietro un contratto stabile, il Provider Package Contract. Il pacchetto è un'unità implementativa sostituibile, non un secondo livello di autorità.

Il contratto deve coprire:

- identità, versione e intervallo di compatibilità del pacchetto;
- identità del provider, modelli e funzionalità supportate;
- collegamento dell'account e logout tramite browser o altro flusso approvato dal provider;
- passaggio e conservazione protetta di credenziali/token;
- invio delle richieste, eventi di risposta in streaming e proposte strutturate di tool call;
- modalità supportate (testo, immagini, audio e futuri media);
- cancellazione, scadenze, concorrenza limitata e limiti dei payload;
- quote, utilizzo, avvisi relativi alla fatturazione ed errori del provider;
- informative specifiche del provider su conservazione, addestramento e regione, quando note;
- stato di salute, connessione e arresto pulito.

SDK, schemi API e dettagli di autenticazione specifici del provider restano all'interno del pacchetto. Non devono contaminare i servizi AureaOS, Shell, compositor o SDK pubblico delle applicazioni.

Il pacchetto non deve contenere segreti condivisi incorporati nel binario. Le credenziali sono associate all'utente, protette dal servizio credenziali del sistema e accessibili soltanto al percorso host/pacchetto fidato che ne ha bisogno. Il pacchetto non riceve credenziali di controllo del sistema, handle del broker privilegiato o autorità OS implicita.

Per Roma implementiamo e rendiamo disponibile soltanto il pacchetto ChatGPT. Il contratto è predisposto per future sostituzioni, ma non dobbiamo distribuire implementazioni alternative inattive né dichiarare disponibilità inesistenti.

## 5. Bus di contatto Provider

Il Bus di contatto Provider collega Aurea AI al pacchetto provider attualmente collegato. È un confine di trasporto e ciclo di vita, non un motore di policy.

Trasporta esclusivamente messaggi tipizzati e limitati:
- richieste di inferenza e allegati di contesto autorizzati;
- metadati delle capacità del provider e stato della connessione;
- output testuale/audio in streaming ed eventi di risposta strutturati;
- proposte di tool/action con schema e identificatori di correlazione;
- risultati limitati restituiti dopo autorizzazione Aurea AI ed esecuzione OS;
- cancellazione, scadenze, errori ed eventi del ciclo di vita.

Il bus deve essere versionato, autenticato tra componenti locali fidati, limitato nell'uso delle risorse e isolato dalle normali applicazioni di terze parti. Non deve esporre credenziali provider o socket OS privilegiati alle applicazioni. Un pacchetto provider non può usare il bus per invocare metodi di sistema arbitrari.

La direzione di un'operazione è sempre:

1. AureaOS pubblica ad Aurea AI le capacità tipizzate disponibili.
2. Aurea AI le filtra in base a utente, sessione, policy, permessi e attività corrente.
3. Aurea AI invia attraverso il bus soltanto gli strumenti consentiti e il contesto necessario.
4. Il provider restituisce una risposta o una proposta strutturata non fidata.
5. Aurea AI valida la proposta e verifica nuovamente l'autorizzazione.
6. Il servizio AureaOS proprietario della funzione valida ed esegue l'operazione.
7. Se necessario, Aurea AI restituisce al provider un risultato circoscritto attraverso il bus.

Nessuna proposta del provider costituisce un'autorizzazione. Gli strumenti disponibili vengono calcolati per ogni richiesta, non concessi come permesso globale permanente.

## 6. Pubblicazione delle capacità e permessi

AureaOS possiede le capacità di dominio e le espone attraverso contratti tipizzati e versionati. Aurea AI è l'unico gateway AI per la policy. Una capacità è visibile al provider soltanto se il servizio proprietario è disponibile e la policy corrente lo consente.

Le famiglie di capacità potranno includere:
- aspetto: tema chiaro/scuro, colore principale e personalizzazione supportata;
- audio: volume in uscita, muto, instradamento e sessioni multimediali;
- schermo: luminosità, risoluzione supportata, frequenza e disposizione;
- connettività: operazioni Wi-Fi e Bluetooth supportate dai relativi servizi;
- alimentazione: blocco, sospensione, riavvio e spegnimento, con le conferme necessarie;
- desktop: avvio di applicazioni installate, cambio workspace, focus e disposizione finestre, apertura delle impostazioni;
- notifiche: lettura e gestione autorizzate dall'utente;
- accessibilità e testo: contenuti selezionati, dettatura e lettura ad alta voce;
- file e applicazioni: soltanto risorse selezionate dall'utente o esplicitamente autorizzate e azioni pubblicate dalle app;
- consapevolezza visiva: contesto di monitor/finestra/area abilitato esplicitamente;
- acquisizione audio/video: permessi separati per microfono, videocamera e cattura schermo.

Il permesso di usare l'AI è distinto dai permessi per accedere a file, schermo, microfono, videocamera, clipboard, notifiche o controlli di sistema. La riproduzione audio è distinta dall'acquisizione del microfono; la visualizzazione di media è distinta dall'acquisizione di videocamera/schermo.

Applicare dichiarazione, policy di sistema, consenso utente e autorizzazione al momento dell'operazione. Le azioni rischiose, distruttive, visibili all'esterno, finanziarie o sensibili per la sicurezza richiedono una conferma contestuale oppure devono essere rifiutate. Il servizio proprietario convalida indipendentemente ogni operazione.

## 7. Contesto, consapevolezza visiva e informazioni protette

Il contesto è esplicito, tipizzato, circoscritto, dichiarato e revocabile. Nessun provider ottiene accesso implicito al desktop, alla home directory, alla clipboard, al microfono o alle notifiche.

La consapevolezza visiva può includere uno o più monitor selezionati dall'utente per una sessione attiva. Richiede un indicatore visibile e controlli immediati di pausa, arresto e revoca. Quando appropriato, privilegiare metadati di accessibilità e OCR locale limitato. Non acquisire la schermata di blocco o la sessione di un altro utente.

Le seguenti esclusioni sono assolute e non concedibili ad Aurea AI o a qualsiasi pacchetto provider:
- superfici, notifiche, anteprime, file vault e API di Aurea Wallet;
- password, campi password, contenuti dei password manager e segreti di compilazione automatica;
- password amministrative, finestre di autenticazione privilegiata e segreti di autenticazione;
- passkey, chiavi private, segreti degli autenticatori e scambi con il broker delle credenziali;
- numeri delle carte di pagamento registrate, codici di sicurezza e superfici di pagamento protette.

Le esclusioni devono essere applicate prima che pixel o dati semantici entrino nel contesto AI. Le stesse regole valgono per accessibilità, OCR, clipboard, notifiche, estrazione documenti, log e riepiloghi derivati. Se una sorgente non può essere classificata in modo sicuro, il sistema deve negarla. Output del provider e contenuti visivi sono dati non fidati e non possono modificare la policy o autorizzare un'azione.

## 8. Pacchetto OpenAI / ChatGPT per Roma

Il primo pacchetto utilizza interfacce OpenAI ufficiali, selezionate e verificate al momento dell'implementazione. Le interfacce previste comprendono:
- Responses API per testo, comprensione delle immagini, output strutturati e tool calling;
- Realtime API per sessioni vocali attivate esplicitamente e interazione audio;
- schemi function/tool rigorosi per proporre capacità AureaOS tipizzate.

Le API native AureaOS sono il meccanismo principale per il controllo del sistema. OpenAI Computer Use non sostituisce l'architettura delle capacità e dei permessi e non è il percorso predefinito per controllare il desktop.

Il pacchetto deve implementare il percorso account realmente supportato per AureaOS. Valutare l'idoneità a Sign in with ChatGPT; in alternativa, supportare un flusso sicuro ed esplicito per le credenziali API, ove appropriato. Non presumere che ogni abbonamento ChatGPT includa l'accesso API. Prima del rilascio, verificare nuovamente documentazione OpenAI, idoneità del prodotto, fatturazione API e controlli sui dati.

Riferimenti ufficiali:
- [Responses API](https://developers.openai.com/api/docs/guides/migrate-to-responses)
- [Function calling e strumenti](https://developers.openai.com/api/docs/guides/tools)
- [Realtime API](https://developers.openai.com/api/docs/guides/realtime)
- [Sign in with ChatGPT](https://developers.openai.com/siwc/quickstart)
- [Controlli sui dati API](https://developers.openai.com/api/docs/guides/your-data)
- [Fatturazione ChatGPT e API](https://help.openai.com/en/articles/9039756-managing-billing-for-chatgpt-and-the-api-platform)

## 9. Confine per le applicazioni di terze parti

Le applicazioni di terze parti usano i contratti pubblici di `aurea-desktop-api` per richiedere inferenza AI consentita oppure pubblicare azioni tipizzate e contesti di cui sono proprietarie. Non si collegano al Bus di contatto Provider, non caricano pacchetti provider, non gestiscono credenziali provider, non scelgono un provider per richiesta e non ricevono l'identità fidata di Aurea AI.

Il permesso di inferenza AI di un'app non implica l'accesso ai controlli del sistema operativo. Le azioni pubblicate dall'app restano di proprietà dell'app e vengono eseguite da essa, con mediazione Aurea AI e validazione lato app. Il contratto completo per sviluppatori e permessi applicativi resta in [Aurea Intelligence — API per sviluppatori terzi e modello dei permessi](AUREA-INTELLIGENCE-THIRD-PARTY-DEVELOPER-API.md).

## 10. Privacy europea e conformità AI

L'implementazione deve rispettare privacy by design e by default, limitazione delle finalità, minimizzazione dei dati, trasparenza, sicurezza, controlli di conservazione, governance di responsabili/sub-responsabili, diritti degli interessati e garanzie applicabili ai trasferimenti internazionali.

Prima di ogni elaborazione remota, dichiarare provider, finalità, categorie di dati, percorso account/fatturazione e condizioni note di conservazione/addestramento. Non dichiarare conservazione zero se lo specifico account provider, endpoint e configurazione non la garantiscono. Evitare di conservare per impostazione predefinita prompt grezzi, screenshot, OCR, audio e documenti.

Determinare i ruoli di titolare/responsabile per ogni flusso di dati. Effettuare una DPIA quando richiesta e ottenere una revisione legale specialistica su GDPR, trasferimenti internazionali e obblighi progressivi applicabili dell'AI Act europeo prima del rilascio. Una finestra di consenso, da sola, non stabilisce una base giuridica né garantisce la conformità.

## 11. Stato di implementazione e ordine di consegna

Questo documento registra l'architettura approvata; non dimostra che la funzionalità completa sia già implementata.

1. Allineare i contratti e la documentazione Aurea AI al modello di responsabilità qui definito.
2. Implementare interruttore generale e sezione Impostazioni di Aurea AI, incluso uno stato realmente disattivato.
3. Definire e implementare Provider Package Contract e Bus di contatto Provider versionato.
4. Implementare il pacchetto ChatGPT, collegamento account/browser sicuro, logout e ciclo di vita delle credenziali.
5. Collegare Aurea AI al registro delle capacità di sistema e al Permission Broker.
6. Implementare validazione delle proposte, autorizzazione al momento dell'operazione, conferma e restituzione dei risultati.
7. Aggiungere le prime capacità sicure soltanto quando i servizi proprietari AureaOS e l'interfaccia dei permessi saranno pronti.
8. Aggiungere voce e consapevolezza visiva con permessi indipendenti e protezione delle sorgenti.
9. Aggiungere integrazione per sviluppatori tramite API pubbliche AureaOS, mai tramite il bus provider.
10. Completare verifiche europee di privacy, sicurezza, accessibilità e rilascio.

Nessuna fase può aggirare il confine dei permessi gestito dal sistema operativo o le esclusioni protette.

## 12. Criteri di accettazione

- Aurea AI può essere attivata e completamente disattivata dalle Impostazioni.
- Roma offre ChatGPT come primo e unico pacchetto provider distribuito.
- L'utente collega e scollega il proprio account tramite il flusso supportato dal provider.
- Codice API e autenticazione specifici del provider restano all'interno del relativo pacchetto.
- Il Bus di contatto Provider può essere scollegato senza destabilizzare il desktop.
- Soltanto Aurea AI filtra e autorizza le capacità esposte all'AI secondo la policy AureaOS.
- Le proposte del provider vengono nuovamente validate e autorizzate prima dell'esecuzione da parte del servizio proprietario.
- Nessun pacchetto provider o app di terze parti può accedere a interfacce privilegiate del broker o ai dati esclusi.
- I futuri pacchetti provider possono implementare lo stesso contratto senza modificare le API delle capacità AureaOS.
- Ogni affermazione sull'implementazione viene verificata separatamente; la sola documentazione non significa che una funzione sia già distribuita.
