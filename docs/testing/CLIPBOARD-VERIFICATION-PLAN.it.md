<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# AureaOS Clipboard — Piano di verifica e ciclo di vita dei dati

## Scopo

Questo documento definisce le verifiche di sicurezza, correttezza, riservatezza e resilienza necessarie prima di considerare Clipboard pronto per la produzione. Segue ogni dato dall'applicazione che lo copia fino a quella che lo riceve e, solo quando consentito esplicitamente, attraverso la cronologia.

I test unitari sono necessari ma non sufficienti: servono anche verifiche di interoperabilità dei protocolli, integrazione desktop e comportamento reale della sessione su Fedora.

## Ciclo di vita e confini di fiducia

1. **Acquisizione:** un'applicazione o un client Wayland pubblica le rappresentazioni MIME e fornisce i byte tramite uno stream limitato.
2. **Autenticazione e autorizzazione:** il servizio identifica il chiamante e controlla la capability pertinente. Lettura, scrittura, lettura cronologia e cancellazione cronologia sono permessi distinti.
3. **Validazione:** rifiutare MIME malformati, rappresentazioni non supportate, sorgenti non valide, chunk troppo grandi, stream non validi e identificativi di offerte scadute. Mai troncare silenziosamente.
4. **Pubblicazione:** l'offerta corrente diventa l'unica selezione autorevole. L'acquisizione della cronologia è indipendente e non deve bloccare o compromettere copia e incolla.
5. **Classificazione:** solo i contenuti `General` esplicitamente classificati da una sorgente attendibile possono essere candidati alla cronologia. `Sensitive`, `Ephemeral`, contenuti sconosciuti e offerte Wayland non classificate devono essere esclusi in caso di dubbio.
6. **Acquisizione e conservazione:** un worker limitato legge uno snapshot immutabile, applica policy MIME e limiti di byte e invia una registrazione atomica allo storage.
7. **Lettura e incolla:** il destinatario richiede una specifica rappresentazione MIME. Il servizio ricontrolla i permessi, trasferisce chunk limitati e comunica un esito terminale esplicito.
8. **Sostituzione, revoca, cancellazione o uscita:** gli stream obsoleti vengono annullati; le vecchie sorgenti vengono rilasciate; la cancellazione invalida le acquisizioni in corso; i dati solo-sessione vengono eliminati al termine della sessione.

## Suite di test richieste

### A. Acquisizione e validazione
- Testo UTF-8 valido, varianti plain text, PNG e negoziazione MIME supportata.
- Più MIME pubblicati e selezione della rappresentazione richiesta.
- MIME malformati, duplicati/non supportati e offerte non valide.
- Payload vuoto, chunk vuoti, chunk troppo grandi e payload complessivo oltre il limite.
- Sorgente scomparsa, non valida, in panic, bloccata o con errore di trasporto.
- Sostituzione dell'offerta durante una lettura o uno snapshot della cronologia.
- Verificare che l'acquisizione non blocchi sincronicamente il Compositor o il ciclo eventi.

### B. Integrità dei dati e incollaggio
- Round-trip byte per byte per testo, PNG e GIF nel percorso della selezione live.
- Payload grandi suddivisi in chunk limitati senza byte persi, duplicati, riordinati o troncati.
- Il destinatario riceve il MIME richiesto; MIME non supportati e identificativi scaduti producono errori espliciti.
- Lettori concorrenti ricevono la stessa generazione immutabile dell'offerta.
- La sostituzione influenza le nuove letture e annulla quelle della generazione precedente senza corrompere la nuova offerta.
- Disconnessione e cancellazione del destinatario terminano il trasferimento e rilasciano le risorse.
- Test end-to-end obbligatorio della sequenza proprietaria: **App A → unico AureaOS Clipboard Service → App B**. Verificare che App B non legga direttamente da App A e che entrambe le operazioni passino dallo stesso provider della sessione.
- Round-trip testo: copiare testo UTF-8 da un'app nativa AureaOS, incollarlo in una seconda app nativa, quindi ripetere in direzione inversa.
- Round-trip immagini: copiare un'immagine PNG da un'applicazione sorgente e incollarla in un editor/destinazione compatibile; verificare byte, MIME e dimensioni senza passare da file temporanei.
- Interoperabilità incrociata: app AureaOS ↔ app Wayland indipendente ↔ app Flatpak Wayland, per testo e immagini nei formati effettivamente offerti.
- Verificare che sostituire la selezione in App A renda disponibile la nuova offerta a tutte le app e che la chiusura del mittente, la revoca o la cancellazione non lascino sorgenti leggibili obsolete.
- Per Taglia, verificare che App A elimini il testo selezionato solo dopo la pubblicazione riuscita nel servizio centrale.
- Test d'integrazione: copia nell'app A e incolla nell'app B, poi percorso inverso e interoperabilità tra client proprietari e terze parti supportati.

### C. Classificazione e dati sensibili
- La classificazione predefinita è Sensitive, salvo scelta esplicita di una sorgente attendibile.
- Testo, immagini, GIF, credenziali simulate e contenuti sconosciuti classificati Sensitive o Ephemeral non entrano mai nella cronologia.
- Le offerte Wayland prive di classificazione attendibile vengono escluse.
- I flussi password manager, passkey, chiavi private e pagamenti si testano solo con fixture sintetiche: mai usare segreti reali nei test o nei log.
- I formati binari non generano anteprime testuali. Le anteprime testuali devono essere UTF-8 valide, limitate e sanificate.
- AI, diagnostica, telemetria e crash report non devono ricevere implicitamente contenuti Clipboard.

### D. Autorizzazione e isolamento
- Chiamante non autenticato, UID/sessione errati, identità falsificata e capability assente vengono rifiutati.
- ClipboardRead non implica ClipboardHistoryRead né ClipboardHistoryClear.
- La revoca durante un trasferimento annulla rapidamente lo stream del chiamante interessato.
- Revoca o disconnessione di un'app non deve revocare né esporre lo stato di un'altra.
- Le app non possono enumerare la cronologia privata altrui né accedere a percorsi di storage o handle del database.
- Framing IPC, credenziali del peer, lunghezza messaggi, connessioni concorrenti e limiti risorse richiedono test dedicati prima di dichiarare pronto il protocollo IPC.

### E. Perdita dei dati, guasti e recupero
- La saturazione della coda cronologia scarta solo la copia destinata alla cronologia; copia e incolla live continuano a funzionare.
- Errore sorgente, panic worker, storage pieno, errore transazione e archivio corrotto non cancellano l'offerta live corrente.
- Scritture cronologia fallite o parziali non lasciano voci visibili incomplete.
- Una cancellazione concorrente con un'acquisizione non deve ripopolare la cronologia con dati precedenti alla cancellazione.
- Retention e limiti di elementi/byte restano rispettati dopo errori e recupero al riavvio.
- La cronologia solo-sessione non è disponibile dopo la fine della sessione; quella durevole si ripristina solo quando è configurato un backend approvato.
- Nessun fallback RAM silenzioso se lo storage durevole fallisce. Lo stato degradato/non disponibile della cronologia va separato da quello del Clipboard live.

### F. Immagini e formati animati
- Testare negoziazione MIME e integrità byte separatamente per `image/png`, `image/gif` e ogni formato approvato in futuro.
- Validare firme dei formati e comportamento dei decoder prima di introdurre anteprime, miniature o trasformazioni.
- Applicare limiti a byte compressi, dimensioni decodificate, numero di frame, pixel totali decodificati e tempo di elaborazione, per prevenire attacchi di esaurimento risorse.
- Non decodificare immagini/GIF nel thread del Compositor.
- Un formato non ancora ammesso esplicitamente dalla policy cronologia può essere supportato per copia/incolla live e restare escluso dalla cronologia.

## Confine dell'implementazione attuale

L'allowlist della cronologia include attualmente varianti di testo UTF-8 e `image/png`; **non** include `image/gif`. GIF può essere trasportato come offerta MIME live, ma il motore cronologia non deve conservarlo finché una revisione della policy e dei limiti delle risorse non lo approva. L'acquisizione PNG conserva i byte offerti, ma non dichiara ancora una validazione strutturale completa né una verifica tramite decoder PNG.

Il modulo test esistente copre già ciclo di vita dei client, variazioni dei permessi, cancellazione, offerte obsolete, streaming limitato, errori/panic delle sorgenti, snapshot stabili, esclusione dei contenuti sensibili e incompatibilità della modalità di persistenza. Questa modifica aggiunge test di incollaggio live PNG/GIF byte per byte e verifica il confine attuale della cronologia (PNG ammesso, GIF escluso, PNG Sensitive escluso).

## Criteri di rilascio

Clipboard non deve essere dichiarato completamente pronto per la produzione finché:
- tutti i test unitari e avversari non passano localmente su Fedora;
- i test di protocollo e interoperabilità tra almeno due client indipendenti non passano;
- non sono verificati comportamento non bloccante del Compositor, cancellazione e rilascio risorse;
- recupero e fault injection della persistenza non sono testati sul backend durevole approvato;
- validazione MIME/immagini e limiti contro l'esaurimento risorse non sono implementati per ogni formato binario conservato;
- le azioni Copia/Taglia/Incolla del menu contestuale non sono collegate al target con focus e testate end-to-end;
- documentazione IPC e modello permessi corrispondono all'implementazione effettivamente distribuita.

## Esecuzione e registrazione dei test

Dopo il pull su Fedora, eseguire i test del crate interessato, quindi i controlli workspace pertinenti e gli scenari d'integrazione su sessione e hardware. Registrare toolchain, commit, comandi, risultati e test saltati. Lo stato della CI GitHub non sostituisce la verifica Fedora. Non dichiarare mai superati test non eseguiti realmente.


## Incremento dei test aggiunto su main

Sono stati aggiunti anche:
- verifica che uno stream che invia alcuni byte e poi fallisce termini con `Failed`, mai con `Finished` (nessun incollaggio dichiarato riuscito su dati incompleti);
- rifiuto di identificativi MIME malformati prima della pubblicazione;
- esclusione dalla cronologia di un candidato che supera il limite, senza troncamento;
- verifica del modello del menu contestuale testo: Copia, Taglia e Incolla riflettono le capability del controllo con focus;
- verifica che Incolla nel menu dello sfondo cartella sia attivo solo quando la destinazione dichiara di poter ricevere;
- verifica delle scorciatoie condivise Ctrl+X, Ctrl+C e Ctrl+V.

Questi sono test dei contratti e del comportamento dei modelli, non dimostrano ancora che il menu grafico sia collegato al servizio live. L'integrazione runtime del menu applicativo richiede il canale IPC e il dispatch verso l'applicazione proprietaria del controllo; il Compositor non deve leggere o indovinare il contenuto privato del client.
