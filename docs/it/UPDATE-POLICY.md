<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# Politica degli aggiornamenti di AureaOS

> **AGGIORNAMENTI UFFICIALI DEL SISTEMA: SOLO AUREA UPDATE**
>
> AureaOS non supporta gli aggiornamenti diretti del sistema Fedora/DNF su un'installazione AureaOS. L'esecuzione di `sudo dnf update`, `sudo dnf upgrade`, `dnf distro-sync`, `dnf system-upgrade`, operazioni di aggiornamento tramite PackageKit o altri strumenti che modificano la base del sistema operativo aggira la qualificazione AureaOS e non è supportata. Queste operazioni possono rendere incompatibili il desktop, lo stack grafico, l'avvio, i servizi o altri componenti. AureaOS non può garantire stabilità o possibilità di recupero di un sistema modificato in questo modo.

## 1. Decisione e ambito

AureaOS è una distribuzione indipendente derivata da Fedora. Fedora Linux 45 è la base upstream selezionata per Roma 1.0 e fornisce software e infrastruttura di piattaforma. AureaOS è un piccolo progetto indipendente e non dispone delle risorse di ingegneria, rilascio, collaudo, risposta alla sicurezza e distribuzione di Fedora/Red Hat.

Per questo motivo AureaOS adotta una politica di aggiornamento deliberatamente controllata:

**Aurea Update è l'unico meccanismo ufficiale e supportato per aggiornare un sistema AureaOS installato.**

Un aggiornamento Fedora diretto non è approvato per AureaOS solo perché Fedora lo ha pubblicato, è firmato o è disponibile da un mirror Fedora. L'autenticità upstream non dimostra la compatibilità d'integrazione con la specifica versione di AureaOS.

La politica riguarda l'intera base del sistema operativo e i componenti AureaOS: kernel, firmware, driver e stack grafico, Mesa, librerie di sistema, systemd, input, audio, componenti di avvio, desktop, compositor, shell, servizi e applicazioni incluse nel sistema.

## 2. Responsabilità

- **Fedora upstream** rimane la sorgente upstream dei pacchetti selezionati, delle correzioni e dell'infrastruttura di piattaforma.
- **I manutentori AureaOS** decidono quali versioni upstream e quali componenti AureaOS sono qualificati per ogni release.
- **Aurea Update** è l'unico client e coordinatore supportato delle transazioni ufficiali di aggiornamento.
- **I repository AureaOS**, quando operativi, pubblicano esclusivamente pacchetti e metadati approvati per la release corrispondente.

AureaOS non promette di replicare tutti i pacchetti Fedora, mantenere un fork Fedora o costruire un'infrastruttura di livello enterprise. Il pacchetto di software supportato sarà curato e limitato alle risorse che il progetto può mantenere responsabilmente.

## 3. Cosa devono e non devono fare gli utenti

- Utilizzare **Aurea Update** per gli aggiornamenti ufficiali del sistema.
- Non utilizzare direttamente DNF5 per aggiornare, sincronizzare, migrare, retrocedere o sostituire l'insieme dei pacchetti del sistema operativo installato.
- Non abilitare Fedora Updates, COPR, RPM Fusion, repository RPM di terze parti o altre sorgenti per aggiornamenti di sistema, salvo esplicita documentazione e supporto di una futura release AureaOS.
- Non utilizzare PackageKit, servizi di aggiornamento automatico, agenti di terze parti o script per aggirare Aurea Update.
- Non presumere che un pacchetto Fedora installato manualmente sia compatibile con AureaOS.

Il terminale rimane disponibile per sviluppo, diagnostica e attività amministrative supportate. Questo non rende DNF un percorso di manutenzione supportato. I privilegi amministrativi possono aggirare i controlli: AureaOS non può garantire il comportamento di una macchina dopo che un amministratore ha modificato deliberatamente la base dei pacchetti al di fuori di Aurea Update.

## 4. Repository di build e canali di aggiornamento runtime sono distinti

I repository Fedora dichiarati nella configurazione KIWI sono input di build utilizzati per assemblare l'immagine e risolvere il gruppo di pacchetti Fedora selezionato. La loro presenza nella configurazione di build non autorizza i sistemi AureaOS installati a ricevere direttamente aggiornamenti Fedora.

Il sistema installato dovrà essere configurato in modo che i repository Fedora non siano un canale diretto abilitato per gli aggiornamenti di sistema. La futura infrastruttura AureaOS dovrà fornire le sorgenti pacchetti e i metadati di release autorizzati da Aurea Update.

Questo è un requisito di prodotto e di rilascio. Il profilo KIWI attuale contiene ancora le definizioni dei repository Fedora necessarie alla costruzione dell'immagine: l'isolamento e l'applicazione dei vincoli sui repository runtime **non sono già implementati per il solo fatto che questa politica è documentata**.

## 5. Qualificazione prima della pubblicazione

Un aggiornamento può entrare nel canale stabile ufficiale AureaOS solo dopo che i manutentori ne hanno verificato provenienza e metadati e hanno qualificato la composizione risultante per la release AureaOS di destinazione.

La qualificazione deve includere, secondo pertinenza:

- firme, checksum, metadati dei repository e provenienza della release;
- versioni esatte, chiusura delle dipendenze, conflitti, sostituzioni e rimozioni inattese;
- compatibilità con la base Fedora supportata e con le versioni dei componenti AureaOS;
- avvio, kernel, firmware, grafica, DRM/KMS, Mesa/EGL/GLES, input, audio, rete, servizi di sistema e sessione desktop;
- impatto e urgenza di sicurezza;
- manifesto di release documentato e possibilità di ritirare una pubblicazione difettosa.

Una transazione completata dal package manager o la sola firma upstream di un pacchetto non costituiscono una qualificazione sufficiente.

## 6. Canali di rilascio e limiti del progetto

AureaOS potrà introdurre canali interni, anticipati e stabili quando il progetto avrà la capacità di gestirli. Un pacchetto non deve essere dichiarato qualificato finché i controlli pertinenti non sono stati realmente eseguiti e registrati.

Il progetto è piccolo e non può promettere disponibilità enterprise, assistenza 24/7, certificazione universale dell'hardware o assenza assoluta di regressioni. Il percorso ufficiale è progettato per ridurre il rischio di incompatibilità; non è una garanzia assoluta che non possano mai verificarsi guasti.

Le correzioni di sicurezza devono avere priorità ed essere qualificate il più rapidamente possibile con responsabilità. Questa politica non autorizza a lasciare vulnerabilità note senza correzione a tempo indeterminato.

## 7. Stato dell'implementazione e condizioni di rilascio

La politica è adottata da ora. La sua applicazione tecnica è un'attività distinta e deve essere completata prima che AureaOS venga presentato come distribuzione installabile supportata.

Condizioni necessarie per il rilascio:

1. Disabilitare o rimuovere i repository Fedora runtime direttamente abilitati nel sistema installato, conservando quelli necessari all'ambiente di build KIWI.
2. Disabilitare i percorsi di aggiornamento automatico e grafico che possono modificare il sistema al di fuori di Aurea Update.
3. Impedire che le normali operazioni DNF update/upgrade modifichino silenziosamente la base installata; mostrare un messaggio AureaOS chiaro che indirizzi ad Aurea Update.
4. Dotare Aurea Update di una sorgente pacchetti autenticata, firmata e versionata e della verifica dell'intera transazione prima dell'applicazione.
5. Mantenere possibili le attività amministrative di recupero e diagnostica senza trasformarle in un canale alternativo di aggiornamento supportato.
6. Verificare la politica nell'immagine generata e su un sistema installato reale, includendo tentativi tramite DNF5, PackageKit, strumenti system-upgrade e servizi in background.
7. Rendere visibile l'avviso nel sistema installato, nell'aiuto del terminale, nella documentazione utente, nelle note di rilascio e nell'interfaccia iniziale/di aggiornamento.

Non dichiarare che gli aggiornamenti DNF sono già disabilitati finché l'implementazione e i relativi test non sono presenti nell'immagine.

## 8. Rapporto con Aurea Time

Aurea Time mantiene la responsabilità dell'esperienza di backup e ripristino AureaOS per i dati utente e per l'ambito di sistema esplicitamente supportato da Aurea Time. Questa politica non ridefinisce Btrfs come sistema di backup e non assegna a Btrfs la responsabilità del rollback degli aggiornamenti. Il recupero delle transazioni di aggiornamento e il backup/ripristino Aurea Time sono responsabilità separate e devono essere progettate e documentate separatamente.

## 9. Regola normativa

Per un sistema AureaOS installato, l'unico percorso ufficiale e supportato per aggiornare il sistema è **Aurea Update e nessun altro package manager o servizio di aggiornamento esterno**. Gli aggiornamenti diretti del sistema tramite Fedora/DNF non sono supportati e possono compromettere AureaOS. Questo avviso deve essere visibile ovunque si spieghi agli utenti come mantenere o aggiornare il sistema operativo.
