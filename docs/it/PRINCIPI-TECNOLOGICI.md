<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# Principi tecnologici e architetturali di AureaOS

## Strategia per desktop universale, multimedialità e accessibilità

AureaOS deve essere adatto a bambini, anziani, utenti alle prime armi, studenti, professionisti creativi e d'ufficio, amministratori e sviluppatori, attraverso un unico desktop coerente. Accessibilità, multimedialità e produttività sono requisiti fondamentali del prodotto.

Il progetto adotta tre livelli di selezione tecnologica: fondamenta mature e compatibili con Fedora per i percorsi critici; infrastruttura Linux consolidata integrata tramite esperienza e API AureaOS; prototipi isolati per tecnologie nuove o immature. I componenti sperimentali non devono diventare silenziosamente dipendenze obbligatorie del rilascio.

La mappa tecnologica dettagliata, i criteri di adozione, i confini multimediali, la strategia dei portali, gli obiettivi di accessibilità, i criteri di valutazione del toolkit UI e le priorità immediate sono descritti nella [Strategia del desktop universale e delle tecnologie](../architecture/UNIVERSAL-DESKTOP-TECHNOLOGY-STRATEGY.md).

## 1. Piattaforma e architettura del prodotto

**Sviluppato dal progetto non significa codice chiuso.** AureaOS progetta e mantiene il proprio ambiente desktop, la shell, l’integrazione del compositor, i servizi di sistema e le applicazioni con un nome e una funzione propri. Sono componenti sviluppati direttamente per AureaOS, ma il codice originale del progetto è distribuito con licenza GPL-3.0-or-later, salvo diversa indicazione esplicita nel singolo file.

Nella comunicazione pubblica, quando si parla di codice o architettura, preferire le espressioni *sviluppato da AureaOS*, *prima parte* o *nativo AureaOS* a *proprietario*. La titolarità del prodotto e dell’identità visiva non equivale a una licenza software proprietaria. Si veda [Identità e terminologia del progetto](../PROJECT-IDENTITY-AND-TERMINOLOGY.md).

AureaOS Roma 1.0 è destinato a Fedora Linux 45 su amd64 (x86-64).

AureaOS è una distribuzione Linux basata su Fedora, orientata all’interfaccia grafica e destinata a una sessione esclusivamente Wayland. X11 e XWayland sono esclusi. Tutto il codice desktop, shell, UI e applicazioni grafiche sviluppato da AureaOS è scritto in Rust. Non sono ammesse dipendenze runtime da GNOME, KDE Plasma, Xfce o altri ambienti desktop e relativi framework.

L’architettura è suddivisa in due livelli principali:

- **Fondazione Fedora:** fornisce kernel Linux, driver, firmware, Mesa/EGL/GLES, servizi, gestione dispositivi e pacchetti di base.
- **Livello prodotto AureaOS:** fornisce ambiente desktop Rust, toolkit UI, controlli, funzioni, integrazione di sistema, esperienza utente e applicazioni sviluppate specificamente per AureaOS.

L'immagine Live corrente usa soltanto i repository ufficiali Fedora 45 e updates. RPM Fusion, COPR e remoti Flathub/Flatpak di terze parti non sono abilitati. Qualsiasi fonte aggiuntiva richiede una decisione esplicita con verifica hardware, licenze e sicurezza. Vedi [Architettura della piattaforma desktop AureaOS](ARCHITETTURA-PIATTAFORMA-DESKTOP-AUREAOS.md).

Fedora è la fondazione tecnica, non l’identità dell’esperienza desktop.

AureaOS progetta e sviluppa il proprio livello superiore. Questo non significa che ogni applicazione disponibile agli utenti debba essere sviluppata dal progetto.

Per la prima versione, AureaOS unirà un desktop integrato e applicazioni di sistema essenziali sviluppati dal progetto ad applicazioni di terze parti selezionate e distribuite attraverso Aurea Store.

## 2. Criteri di selezione delle tecnologie

Le tecnologie devono essere scelte in base alle necessità di AureaOS e dei suoi utenti.

Software e firmware open source o proprietari possono essere presi in considerazione quando la scelta è giustificata tecnicamente e la distribuzione è legalmente consentita.

Ogni componente va valutato in base a:

- Compatibilità e affidabilità sulla piattaforma di destinazione.
- Sicurezza, manutenzione e supporto del progetto upstream.
- Prestazioni e consumo di risorse.
- Usabilità, accessibilità e integrazione con il sistema.
- Licenza, attribuzione, ridistribuzione, brevetti e altri termini applicabili.
- Sostenibilità nel lungo periodo e disponibilità di alternative.

AureaOS dovrebbe riutilizzare infrastrutture Linux mature invece di riscrivere tecnologie consolidate senza una ragione concreta.

Il lavoro di sviluppo deve concentrarsi sui componenti che definiscono l’esperienza AureaOS e sull’integrazione necessaria a rendere coerente il sistema.

Il lavoro originale del progetto è attualmente distribuito con licenza **GPL-3.0-or-later**, inclusi desktop, componenti di sistema, applicazioni sviluppate dal progetto, documentazione e sorgenti del sistema di progettazione, salvo indicazioni specifiche per materiali di terze parti.

I componenti di terze parti mantengono le proprie licenze. La GPL-3.0-or-later non si applica automaticamente a software di terzi solo perché viene utilizzato da AureaOS.

Qualsiasi futura modifica al modello di licenza o distribuzione è ancora da decidere e richiede una valutazione separata, compresi titolarità del copyright, diritti dei contributori e obblighi delle licenze.

## 3. Linguaggio di programmazione

Rust è il linguaggio principale per i componenti di sistema e le applicazioni sviluppati da AureaOS, dove tecnicamente appropriato.

Questo comprende ambiente desktop, servizi di sistema e applicazioni grafiche.

Un linguaggio diverso può essere utilizzato quando esiste una motivazione tecnica chiara. L’eccezione e le sue implicazioni di manutenzione devono essere documentate.

Questa regola non obbliga applicazioni di terze parti, driver, firmware, librerie o infrastrutture esterne a utilizzare Rust.

## 4. Architettura desktop e grafica

AureaOS punta a una sessione desktop **esclusivamente Wayland**. X11 e XWayland sono intenzionalmente fuori dall’architettura prevista. Il rendering nativo AureaOS usa esclusivamente OpenGL ES tramite EGL. Fedora/Mesa forniscono driver e librerie EGL/GLES; il compositor non deve diventare un secondo stack hardware. È una scelta con conseguenze sulla compatibilità, non la garanzia che ogni applicazione o toolkit Linux funzioni senza modifiche.

Il desktop è sviluppato come ambiente AureaOS, con responsabilità separate per shell, compositor, servizi di sistema e applicazioni.

### Fondamenta attuali del compositor

L’implementazione attuale di `aurea-compositor` utilizza:

- **AURORA** come framework per il compositor Wayland.
- **Wayland** per la comunicazione grafica del desktop.
- **Calloop** per l’integrazione del ciclo degli eventi.
- **libseat** per l’accesso alla sessione e ai dispositivi.
- **DRM e Udev** per il rilevamento dei dispositivi grafici e le fondamenta del ciclo di vita delle uscite video.

Il workspace Rust è organizzato per responsabilità: le API condivise si trovano in `Aurea-APIs/`, la Shell in `Aurea-Shell/`, il compositor Wayland in `Aurea-Platform/`, Aurea Terminal in `Aurea-Terminal/`; la radice di composizione desktop, il servizio media e la libreria nativa Human Interfaces restano in `components/`. I crate mantengono responsabilità distinte e non devono sostituire infrastrutture già offerte da Fedora/Linux.

- `aurea-desktop`: punto di ingresso del desktop e radice di composizione.
- `aurea-shell`: ciclo di vita della sessione e coordinamento degli eventi.
- `aurea-desktop-api`: contratti condivisi tra i componenti desktop.
- `aurea-compositor`: compositor Wayland e responsabilità grafiche e di gestione delle uscite.

La radice di composizione collega i componenti, ma non deve assorbirne le responsabilità interne. La shell coordina la sessione e non deve possedere rendering del compositor o gestione dei dispositivi video.

Il desktop AureaOS è stato osservato in esecuzione su hardware Lenovo reale durante la sessione del 7–8 dicembre 2026, senza sfarfallii visibili segnalati. La sessione ha confermato una superficie desktop visibile, l'apertura del Launcher tramite tastiera e il funzionamento del tasto Super. Non certifica tutte le interazioni o l'intero parco hardware: menu contestuale, tap singolo del touchpad, rifinitura del Launcher, Dock e tiling con finestre reali restano da completare o verificare. La presentazione fisica osservata non equivale alla qualificazione di una nuova ISO riproducibile.

### OpenGL ES ed EGL

OpenGL ES tramite EGL è l'unico percorso grafico del compositor AureaOS. AureaOS possiede l'integrazione del compositor; Fedora/Mesa fornisce l'implementazione grafica e Linux espone DRM/KMS e GBM. Le funzionalità opzionali devono essere verificate a runtime e non possono diventare requisiti impliciti dell'hardware.

### Confine Wayland e compatibilità

Le applicazioni native Wayland sono il bersaglio di compatibilità desktop. Le applicazioni che richiedono X11 o XWayland non rientrano nel bersaglio iniziale.

La presenza di un’applicazione su Flathub non garantisce che funzioni su AureaOS. Occorre valutare protocollo grafico, toolkit, runtime, dipendenze e API di rendering effettivamente richieste.

### Acquisizione dello schermo e registrazione (fondazioni implementate parzialmente)

AureaOS sta sviluppando una funzionalità di prima parte per screenshot e registrazione dello schermo. È una capacità di sistema, non una responsabilità applicativa del compositor. Nel codice sono presenti contratti e sessioni di acquisizione limitati, inbox di frame legata alla sessione, controlli di autorizzazione tramite broker e un adapter screenshot GLES2/EGL offscreen con readback sincrono. Il loop di output attivo, la consegna alla sessione di acquisizione, i portali/UI, l'esportazione PNG, la registrazione e l'audio PipeWire non sono ancora completati.

- La shell gestisce i punti di accesso, l'interfaccia di selezione della sorgente, le scorciatoie globali, l'indicatore persistente e il comando di arresto.
- Il compositor mantiene lo stato attendibile di superfici e uscite Wayland e fornisce i fotogrammi finali autorizzati. Non deve gestire codifica video, mix audio o file di destinazione.
- Un servizio di acquisizione dedicato coordina sessioni autorizzate, sorgenti, annullamento, permessi e risultati.
- OpenGL ES tramite EGL resta l'unico percorso di rendering del compositor AureaOS. L'acquisizione nativa deve riutilizzare il percorso dei fotogrammi finali e usare trasferimenti GPU asincroni con buffer limitati, senza introdurre un secondo renderer o bloccare la presentazione.
- PipeWire gestisce il trasporto audio e, dove opportuno, i flussi video; WirePlumber gestisce instradamento e politiche audio. GStreamer è il framework previsto per codifica e muxing, subordinatamente alla verifica di pacchetti, codec, licenze e capacità hardware.
- Audio di sistema e microfono sono sorgenti distinte e richiedono autorizzazioni separate. Quando entrambi vengono registrati, la sincronizzazione deve essere preservata e devono poter rimanere tracce separate.
- PNG è il formato previsto per gli screenshot. Contenitori e codec video saranno scelti in base alle capacità effettivamente verificate; l'accelerazione hardware è facoltativa e deve esistere un ripiego software testato.

Per le applicazioni isolate, l'interoperabilità passa dalle interfacce XDG Screenshot e ScreenCast. Il backend deve dichiarare solo versioni e sorgenti realmente supportate. Un flusso video ScreenCast non garantisce di per sé l'acquisizione dell'audio di sistema: l'audio richiede una sorgente PipeWire e un'autorizzazione separate.

Il protocollo Wayland `ext-image-copy-capture-v1` potrà essere valutato con la sua maturazione, ma non è una dipendenza obbligatoria finché resta in staging. Il protocollo deprecato `wlr-screencopy` non è una dipendenza architetturale.

Per responsabilità, sicurezza, pipeline e verifiche si veda [Acquisizione e registrazione dello schermo](../architecture/SCREEN-CAPTURE-AND-RECORDING.md).

## 5. Modularità e responsabilità

La modularità è un requisito architetturale, non una preferenza estetica.

- Ogni componente deve avere una responsabilità primaria chiara.
- I confini tra componenti devono essere espressi tramite API e contratti documentati.
- La radice di composizione coordina, ma non ingloba la logica dei componenti.
- La shell gestisce il ciclo di vita della sessione; il compositor gestisce superfici, rendering e uscite.
- L’API desktop espone contratti condivisi e non deve duplicare il comportamento interno dei componenti.
- La gestione dei dispositivi e delle uscite deve avere un proprietario definito: non devono esistere due componenti che competono per lo stesso dispositivo o per la stessa configurazione video.
- Preferire moduli piccoli, testabili e con una responsabilità singola. Evitare moduli monolitici che accorpano specifiche o sottosistemi indipendenti.

Ogni integrazione deve avere un modulo responsabile, un contratto documentato, test mirati e uno stato esplicito: implementata, parziale, sperimentale o pianificata.

## 6. Infrastruttura Linux e servizi

AureaOS intende riutilizzare infrastrutture consolidate per le funzioni che non definiscono direttamente la propria identità:

- PipeWire per l’infrastruttura audio e multimediale.
- NetworkManager per la gestione della rete.
- systemd per avvio, servizi e gestione del sistema.
- DRM/KMS e Udev per le interfacce hardware grafiche.
- Flatpak come infrastruttura Fedora; eventuale integrazione Flathub futura tramite Aurea Store, non attiva nell'immagine corrente.

L’integrazione deve rispettare standard Linux documentati e mantenere confini di sicurezza chiari. Non si devono inventare sostituti privati quando uno standard esistente offre interoperabilità e manutenzione migliori.

## 7. Distribuzione e aggiornamenti

AureaOS distingue tre domini di aggiornamento:

1. **Base Fedora:** pacchetti e aggiornamenti di sicurezza forniti da Fedora.
2. **Sistema AureaOS:** componenti desktop, applicazioni, servizi e risorse di sistema mantenuti dal progetto.
3. **Applicazioni Flatpak:** applicazioni di terze parti installate e gestite tramite Aurea Store e Flatpak, da sorgenti supportate come Flathub.

Ogni dominio deve avere responsabilità chiare, verifica d’integrità e procedure di aggiornamento adeguate.

La politica stabilisce Aurea Update come unico percorso ufficiale e supportato per gli aggiornamenti di sistema; l'applicazione e l'enforcement runtime restano requisiti di rilascio, non funzionalità da considerare già completate.

## 8. Regola di verifica

Una funzionalità non è completa solo perché compila.

Prima di dichiararla pronta occorre verificare, secondo il suo ambito:

- Gestione di input validi e non validi.
- Comportamento in caso di errore, rifiuto dei permessi e annullamento.
- Interazione prevedibile con client di terze parti.
- Gestione corretta del ciclo di vita, inclusi disconnessione, riavvio e rimozione.
- Test del contratto pubblico.
- Comportamento comprensibile per l’utente e documentazione aggiornata.
- Assenza di dipendenze nascoste da X11, XWayland, renderer software o da un altro ambiente desktop.

La compilazione in CI, i test automatizzati e la validazione su hardware reale sono livelli di verifica distinti. Non devono essere confusi.

## 9. Licenza

Il lavoro originale AureaOS è attualmente distribuito con licenza **GPL-3.0-or-later**. Il termine *prima parte* identifica software progettato, sviluppato e mantenuto nell’ambito del progetto: non significa software chiuso o proprietario.

Dipendenze, firmware, applicazioni e risorse di terze parti restano soggetti alle rispettive licenze e ai relativi obblighi.
