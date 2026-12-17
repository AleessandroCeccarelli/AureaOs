<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# Contratto di interoperabilità del desktop

## Scopo

AureaOS è responsabile della propria esperienza desktop e della relativa implementazione, ma non deve inventare un sostituto privato per ogni convenzione desktop. Le applicazioni devono comportarsi in modo prevedibile quando vengono installate, avviate, aperte da un file, autorizzate ad accedere a risorse o quando devono mostrare notifiche.

Questo documento definisce la direzione di interoperabilità di AureaOS. È un contratto architetturale e una roadmap, non la dichiarazione che ogni elemento sia già implementato.

## Principio di compatibilità

- Mantenere identità visiva, shell, impostazioni e applicazioni di prima parte progettate in modo indipendente da AureaOS.
- Preferire specifiche consolidate del desktop Linux per metadati delle applicazioni, gestione MIME, notifiche, integrazione sandbox e cartelle utente.
- Utilizzare API documentate e versionate per le funzionalità specifiche AureaOS.
- Non obbligare le applicazioni a dipendere da dettagli interni e privati della shell.
- Non dichiarare compatibilità X11 o XWayland: AureaOS punta a una sessione nativa Wayland.
- Valutare la compatibilità applicativa in base ai requisiti reali di esecuzione e grafica, non alla sola presenza di un’applicazione su Flathub.

## Interoperabilità con il desktop Linux

Il progetto dovrebbe implementare e testare le specifiche freedesktop.org/XDG pertinenti al prodotto.

| Ambito | Obiettivo di interoperabilità | Responsabilità AureaOS |
|---|---|---|
| Avvio applicazioni | Specifica Desktop Entry | Individuare, validare, avviare e gestire le applicazioni installate |
| Associazioni file | Database Shared MIME-info e dichiarazioni MIME nei desktop entry | Selezione prevedibile dell’applicazione e gestione delle applicazioni predefinite |
| Cartelle utente | Convenzioni XDG Base Directory e user-dirs | Rispettare percorsi di dati, configurazione e cache e cartelle standard localizzate |
| Notifiche | Specifica Desktop Notifications | Presentare notifiche coerenti con azioni e semantica di sostituzione |
| Applicazioni isolate | Interfacce XDG Desktop Portal | Accesso mediato ai file, schermate, notifiche e altre capacità supportate |
| Metadati applicazioni | Metadati AppStream | Popolare il negozio con nomi, icone, riepiloghi, categorie, licenze e informazioni di versione accurate |
| Avvio automatico | Specifica XDG Autostart | Applicare una politica di avvio esplicita per utente e sistema |
| Icone | Convenzioni freedesktop per nomi e temi delle icone, dove applicabili | Fornire grafica AureaOS mantenendo ricerca prevedibile e ripieghi |

Prima di implementare ogni integrazione, AureaOS deve consultare la specifica aggiornata e verificare il comportamento effettivo di toolkit e runtime. Le specifiche freedesktop sono standard di interoperabilità, non la garanzia che ogni ambiente desktop implementi ogni interfaccia in modo identico.

## Flatpak e portali

Le applicazioni Flatpak dovrebbero utilizzare il modello dei portali per l’integrazione desktop supportata. AureaOS dovrà fornire un backend dei portali adeguato a shell e compositor oppure dichiarare chiaramente le interfacce non supportate.

Il confine dei portali è anche un confine di sicurezza:

- Concedere la capacità più limitata necessaria all’operazione richiesta.
- Richiedere un consenso esplicito dell’utente per gli accessi sensibili.
- Non trasformare silenziosamente richieste dei portali in accesso illimitato al filesystem host.
- Conservare descrittori di file e autorizzazioni del document portal secondo il contratto previsto.
- Trattare metadati e parametri forniti dalle applicazioni come input non attendibili.
- Testare rifiuto, annullamento, revoca e uscita dell’applicazione, non solo i casi di accesso riuscito.

AureaOS non deve dichiarare supportata un’interfaccia portal finché comportamento e proprietà di sicurezza non siano implementati e verificati.

### Requisiti dei portali per screenshot e registrazione

Il backend dei portali è il confine d'integrazione previsto per le applicazioni isolate che richiedono screenshot o registrazione dello schermo.

- Implementare le interfacce XDG Screenshot e ScreenCast secondo le versioni pubblicate e i relativi contratti di richiesta e risposta.
- Mostrare un selettore delle sorgenti controllato dal sistema; le applicazioni non devono poter scegliere silenziosamente schermi o finestre arbitrari.
- Limitare ogni autorizzazione all'operazione, alla sorgente e alla sessione richieste. Screenshot, video dello schermo, microfono e audio di sistema sono capacità distinte.
- Restituire solo flussi, descrittori o risultati autorizzati dal contratto del portale. Non esporre buffer arbitrari del compositor o percorsi illimitati del filesystem host.
- Gestire annullamento, rifiuto, chiusura della sessione, disconnessione dell'applicazione e revoca.
- Dichiarare onestamente sorgenti e opzioni non supportate. Non pubblicizzare selezione area, modalità cursore, persistenza o acquisizione audio finché non siano implementate e verificate.
- Utilizzare il document portal o un flusso equivalente mediato dall'utente per i file di destinazione delle applicazioni isolate.

Il flusso video ScreenCast non concede automaticamente accesso all'audio di sistema o al microfono. L'acquisizione audio deve seguire un percorso PipeWire separato, con autorizzazioni e instradamento dedicati.

### Contratto Clipboard

Il contratto Rust condiviso è definito in `aurea-desktop-api::clipboard`. Espone offerte MIME tipizzate, identificatori opachi di generazione, stati espliciti dei permessi di lettura/scrittura, errori tipizzati, stream incrementali limitati e cancellazione cooperativa. Snapshot e metadati diagnostici non contengono i byte del contenuto degli appunti.

Il provider in-process `aurea-clipboard` possiede l'offerta attiva, il ciclo di vita della sorgente, i permessi per client e il registro dei trasferimenti. Il compositor associa ogni `ClientId` Wayland a un `ClipboardClientId` opaco rilasciato dal provider, autorizza ogni richiesta di ricezione e revoca il client alla disconnessione. Le sorgenti native vengono lette tramite stream Unix e worker limitati; il relay verso il descrittore del client avviene fuori dal loop grafico. La sostituzione o revoca di un'offerta invalida la relativa generazione e annulla i trasferimenti interessati.

I trasferimenti usano blocchi massimi di 64 KiB, una coda limitata a otto blocchi, al massimo otto worker di lettura concorrenti, un limite complessivo di 256 MiB e un timeout di 30 secondi senza avanzamento. Il provider applica backpressure cancellabile e non conserva i byte del contenuto.

**Regola di proprietà:** Clipboard appartiene ad AureaOS. Esiste una sola istanza autorevole di `ClipboardService` per sessione desktop, creata dalla Shell e condivisa con ShellRuntime e Compositor. Ogni applicazione, comprese quelle native AureaOS, è soltanto una sorgente o una destinazione: nessuna app può creare un provider di sistema parallelo, mantenere una selezione globale privata o trasferire direttamente il payload a un'altra app.

Il flusso obbligatorio è:

`APP A — copia testo/immagine → AUREAOS CLIPBOARD → APP B — incolla testo/immagine`

```mermaid
sequenceDiagram
    participant A as App A (sorgente)
    participant W as Compositor / adattatore Wayland
    participant C as AureaOS Clipboard
    participant B as App B (destinazione)

    A->>W: Copia: offerta MIME e sorgente
    W->>C: Pubblica l'offerta nel servizio centrale
    C->>C: Verifica identità, permessi, MIME e limiti
    C-->>W: Conferma offerta e generazione corrente
    B->>W: Incolla: richiesta dei formati
    W->>C: Richiede una rappresentazione compatibile
    C->>C: Autorizza il destinatario e verifica l'offerta
    C-->>B: Stream limitato del contenuto
    B->>B: Inserisce il contenuto nel proprio documento
```

**Trasporti e interoperabilità:**
- Le applicazioni native Wayland e Flatpak Wayland usano il protocollo standard `wl_data_device` per il normale copia/incolla. Il Compositor instrada sorgente e destinatario verso la stessa istanza Clipboard.
- Le applicazioni AureaOS possono usare anche `ApplicationClipboard` tramite `ApplicationContext::clipboard()` per operazioni tipizzate specifiche del sistema, ad esempio quelle relative alla cronologia. L'adattatore IPC autenticato raggiunge lo stesso servizio: non è un secondo Clipboard e non è necessario per il normale copia/incolla Wayland.
- Aurea Terminal è attualmente l'applicazione AureaOS separata collegata al bootstrap IPC tipizzato. L'SDK risolve il socket fisso `$XDG_RUNTIME_DIR/aureaos/clipboard.sock`; l'app non sceglie il percorso né dichiara la propria identità. L'iniezione del contesto tipizzato nelle future applicazioni native resta da estendere.
- La compatibilità X11/XWayland non è implicata dal percorso Wayland e deve essere valutata separatamente.

La copia pubblica una o più rappresentazioni MIME realmente disponibili (per esempio testo UTF-8 o PNG). Clipboard convalida identità, permessi di scrittura, MIME, dimensioni e ciclo di vita dell'offerta. L'incolla richiede una rappresentazione compatibile; il servizio verifica i permessi di lettura e trasferisce il contenuto con stream limitati, backpressure, timeout e cancellazione. Il destinatario inserisce i dati nel proprio documento. Per Taglia, l'app sorgente elimina la selezione solo dopo la pubblicazione riuscita.

La cronologia è indipendente dalla selezione live: disabilitarla o non avere uno storage durevole non deve interrompere Copia/Incolla. È disattivata per impostazione predefinita; contenuti sensibili o non classificati in modo attendibile non devono essere conservati. Il backend durevole dei contenuti resta soggetto al gate di approvazione previsto dall'architettura.

Il codice della composizione Shell, del listener IPC autenticato e degli adattatori è presente, ma ciò non equivale a una verifica runtime. Restano obbligatori build `--locked`, CI e prove Fedora tra client indipendenti, comprese applicazioni native e Flatpak, per testo e immagini. Non dichiarare l'interoperabilità completata prima di tali verifiche.

## Familiarità tra sistemi operativi

La continuità con Windows e macOS è un obiettivo di comportamento del prodotto, non una promessa di riprodurne API private o progettazione interna.

AureaOS dovrebbe offrire flussi familiari per:

- Navigazione da tastiera, focus, scorciatoie, copia/incolla, selezione e trascinamento.
- Spostamento, ridimensionamento, minimizzazione, massimizzazione, chiusura e cambio di finestre e workspace.
- Apertura, salvataggio, rinomina, spostamento, cestino e scelta delle applicazioni predefinite per i file.
- Connessione dei dispositivi, disposizione dei display, selezione audio e supporti rimovibili.
- Installazione, aggiornamento, permessi e rimozione delle applicazioni.
- Accessibilità, alternative da tastiera, dimensione del testo e feedback di sistema chiaro.

Quando Linux dispone già di una convenzione consolidata, AureaOS dovrebbe preferirla a un comportamento proprietario che renda più difficile l’integrazione delle applicazioni di terze parti.

## Confine Wayland e grafica

Wayland nativo è il protocollo desktop supportato. Le applicazioni che richiedono X11/XWayland sono fuori dal bersaglio iniziale di compatibilità e non devono essere presentate come supportate.

OpenGL ES tramite EGL è il percorso grafico esclusivo del compositor AureaOS. Le applicazioni di terze parti possono avere requisiti grafici propri: la compatibilità va valutata e documentata per ciascuna applicazione e runtime.

AureaOS non deve aggiungere silenziosamente un backend OpenGL del compositor per sostenere una dichiarazione di compatibilità commerciale.

## Ordine di implementazione

1. Individuazione delle applicazioni e validazione dei Desktop Entry.
2. Integrazione del database MIME e selezione delle applicazioni predefinite.
3. Cartelle utente XDG e integrazione con il gestore file.
4. Notifiche e gestione delle relative azioni.
5. Integrazione Flatpak e interfacce portal richieste dalla shell di prima parte.
6. Acquisizione dei metadati AppStream per il negozio.
7. Politica di avvio automatico e controlli visibili all’utente.
8. Verifiche di accessibilità e flussi da tastiera nella shell.

Ogni integrazione deve avere un modulo responsabile di dimensioni contenute, un contratto documentato, test mirati e un’etichetta esplicita dello stato di implementazione. Evitare un unico grande modulo di «integrazione desktop» che possieda specifiche non correlate.

## Criteri di accettazione

Un’integrazione non è completa solo perché compila. Deve dimostrare:

- Gestione di input validi e non validi.
- Comportamento in caso di rifiuto dei permessi e di errore.
- Interazione prevedibile con client di terze parti.
- Gestione corretta del ciclo di vita, inclusi disconnessione, riavvio e rimozione.
- Test del contratto pubblico.
- Comportamento chiaro per l’utente e documentazione.
- Nessuna dipendenza nascosta da X11, XWayland, stack OpenGL desktop legacy o da un altro ambiente desktop. Il renderer Smithay GLES2/EGL del compositor è una dipendenza esplicita della piattaforma.

## Riferimenti

- [Repository delle specifiche freedesktop.org](https://specifications.freedesktop.org/)
- [Panoramica delle specifiche di interoperabilità freedesktop.org](https://wiki.freedesktop.org/www/Specifications/)
- [Documentazione Flatpak](https://docs.flatpak.org/)
- [Documentazione XDG Desktop Portal](https://flatpak.github.io/xdg-desktop-portal/)
