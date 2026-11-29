<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# Decoder HEIF / HEIC e AVIF — decisione d'integrazione Fedora

- Data: 29 novembre 2026
- Stato: **selezionato per il profilo Fedora 45; compilazione nativa e verifica runtime ancora da eseguire**
- Responsabile: `components/aurea-media`
- Ambito: esclusivamente decodifica di singole immagini statiche per gli sfondi
- Documento inglese: [HEIF-AVIF-DECODER-DECISION.md](HEIF-AVIF-DECODER-DECISION.md)

## Confine di prodotto

AureaOS supporta HEIF/HEIC e AVIF come formati di immagini statiche. La prima implementazione decodifica soltanto l'immagine principale. Non abilita riproduzione di sequenze, video o pipeline di riproduzione multimediale.

L'adattatore deve:
- rifiutare sequenze e contenitori con più immagini;
- restituire pixel RGBA8 posseduti e compatti;
- lavorare sul worker multimediale già limitato;
- mantenere i dettagli dei codec nativi fuori dal compositor e dal renderer Vulkan;
- applicare limiti a input, numero di pixel e memoria prima e durante parsing/decodifica.

## Tecnologia selezionata

Il decoder scelto è **libheif**, tramite **libheif-rs 3.0.0**.

Evidenze dei pacchetti Fedora Linux 45:
- `libheif` è disponibile negli aggiornamenti Fedora 45 alla versione 1.23.7-1.fc45.
- `libheif-devel` è disponibile nello stesso repository Fedora 45.
- Il pacchetto runtime Fedora di libheif include moduli plugin decoder come dav1d, AOM, JPEG e altri in `/usr/lib64/libheif/`. L'immagine iniziale non richiede un pacchetto separato per ogni decoder.
- Il profilo immagine include `libheif` e `libheif-devel`; la compilazione desktop abilita la feature `heif`. Il pacchetto di sviluppo viene rimosso dall'immagine finale dopo la compilazione; runtime libheif e moduli decoder restano installati.

Evidenze ufficiali dei pacchetti:
- https://packages.fedoraproject.org/pkgs/libheif/libheif/fedora-45-updates.html
- https://packages.fedoraproject.org/pkgs/libheif/libheif-devel/fedora-45-updates.html

Riferimenti upstream e wrapper:
- https://github.com/strukturag/libheif
- https://docs.rs/libheif-rs/3.0.0/libheif_rs/
- https://docs.rs/libheif-rs/3.0.0/libheif_rs/struct.SecurityLimits.html
- https://docs.rs/libheif-rs/3.0.0/libheif_rs/struct.HeifContext.html

## Requisiti del decoder

1. Applicare i limiti alla dimensione compressa prima di passare i byte a libheif.
2. Creare il contesto e applicare i limiti di sicurezza prima del parsing dei dati non attendibili.
3. Limitare i pixel tramite `DecodeLimits.max_pixels()`.
4. Limitare la memoria totale tramite `DecodeLimits.max_output_bytes()` o un budget di lavoro documentato e più restrittivo.
5. Eseguire il parsing da un buffer preso in prestito che rimane vivo per tutta la durata del contesto.
6. Rifiutare `has_sequence()` e qualsiasi contenitore che non esponga esattamente una singola immagine statica di primo livello.
7. Validare dimensioni, pixel, limiti per asse e byte di output con aritmetica controllata prima della decodifica.
8. Decodificare in RGBA interleaved a 8 bit. La conservazione HDR è fuori dalla policy iniziale degli sfondi.
9. Validare piano, stride e byte leggibili. Copiare riga per riga in un vettore RGBA8 compatto allocato in modo fallibile; non assumere che lo stride nativo sia larghezza × 4.
10. Rilasciare immagine nativa, handle e contesto prima di restituire il buffer Rust posseduto.

Le feature del wrapper devono includere il livello API che espone le API di sicurezza e rilevamento sequenze richieste (attualmente `v1_20`). Non abilitare implicitamente la feature mobile `latest`: selezionare deliberatamente l'API minima necessaria.

## Identificazione del contenitore

Usare i brand ISO-BMFF `ftyp`, non l'estensione del file:
- Brand AVIF statici: `avif`; rifiutare il brand sequenza `avis`.
- Brand HEIC statici: `heic` e `heix`; rifiutare il brand sequenza `msf1`.
- Il solo brand generico `mif1` non dimostra il supporto HEIC/AVIF.
- Validare lunghezza dei box, overflow interi e allineamento dei brand compatibili.
- Il rilevamento firma seleziona soltanto il decoder. Parsing libheif, rifiuto sequenze e validazione output restano obbligatori.

## Sicurezza e manutenzione

libheif è un parser nativo di contenuti non attendibili e costituisce un confine sensibile per la sicurezza. Prima del rilascio, esaminare gli avvisi e le note upstream correnti, mantenere la libreria aggiornata tramite Fedora, conservare limiti risorse e test su input malformati e valutare un processo helper ristretto se il modello di minaccia richiede isolamento.

## Stato delle verifiche

Nomi e versioni dei pacchetti Fedora sono stati controllati sui metadati ufficiali Fedora 45 e registrati nel registro dipendenze. Il profilo KIWI include ora pacchetti runtime e sviluppo e abilita la feature Rust. Non è ancora stata eseguita una build KIWI Fedora, un test del decoder con la build Fedora di libheif o una prova runtime nella ISO. HEIF/AVIF non va dichiarato pronto per la produzione finché tali verifiche non sono superate.
