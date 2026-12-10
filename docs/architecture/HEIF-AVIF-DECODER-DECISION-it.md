<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# Decisione decoder AVIF e rinvio HEIC

- Data: 29 novembre 2026
- Stato: **AVIF selezionato per Fedora 45; HEIC/HEVC rinviato**
- Responsabile: `components/aurea-media`
- Ambito: decodifica di singole immagini statiche per gli sfondi

## Decisione di prodotto

AureaOS Roma 1.0 abilita la decodifica di immagini statiche AVIF tramite libheif. Le immagini HEIC/HEIF che richiedono decodifica HEVC sono esplicitamente rinviate perché i repository ufficiali Fedora 45 non forniscono attualmente un plugin decoder HEVC approvato per lo stack libheif selezionato.

Non aggiungere RPM Fusion, COPR o altri repository di terze parti alla base del sistema soltanto per ottenere il supporto HEVC. Il supporto HEIC potrà essere rivalutato dopo una revisione separata di licenze, manutenzione, sicurezza e riproducibilità.

Non sono inclusi riproduzione di sequenze, video o media player.

## Stack AVIF selezionato

- Wrapper Rust: `libheif-rs 3.0.0`.
- Runtime nativo: `libheif` Fedora 45.
- Header di sviluppo: `libheif-devel` Fedora 45.
- Feature Rust: la feature esistente `aurea-media/heif` abilita l'adapter libheif, ma il rilevatore formati accetta soltanto brand AVIF.
- Metadati pacchetto libheif Fedora 45: versione 1.23.7 negli aggiornamenti.
- Il runtime libheif Fedora include moduli decoder AV1 (tra cui varianti dav1d/AOM) usati per le immagini AVIF. Questo non implica la disponibilità della decodifica HEVC.

Riferimenti ufficiali pacchetti:
- https://packages.fedoraproject.org/pkgs/libheif/libheif/fedora-45-updates.html
- https://packages.fedoraproject.org/pkgs/libheif/libheif-devel/fedora-45-updates.html

Riferimenti upstream:
- https://github.com/strukturag/libheif
- https://docs.rs/libheif-rs/3.0.0/libheif_rs/
- https://docs.rs/libheif-rs/3.0.0/libheif_rs/struct.SecurityLimits.html

## Requisiti decoder AVIF

1. Applicare limiti alla dimensione compressa prima di passare i byte a libheif.
2. Creare il contesto e applicare i limiti di sicurezza prima del parsing dei dati non attendibili.
3. Limitare il numero massimo di pixel.
4. Limitare memoria totale del decoder e byte di output.
5. Rifiutare sequenze AV1 e contenitori che non espongono esattamente una singola immagine statica di primo livello.
6. Validare dimensioni, pixel, limiti per asse e lunghezza output con aritmetica controllata.
7. Decodificare in RGBA interleaved a 8 bit. La conservazione HDR è fuori dalla policy iniziale degli sfondi.
8. Validare piano, stride e byte leggibili. Copiare riga per riga in un vettore RGBA8 compatto allocato in modo fallibile.
9. Rilasciare immagine nativa, handle e contesto prima di restituire il buffer Rust posseduto.

Il rilevatore formato usa i brand ISO-BMFF `ftyp`. Il brand statico `avif` è accettato; il brand sequenza `avis` viene rifiutato anche se compare tra i brand compatibili. Il solo `mif1` generico non è sufficiente. I brand HEIC vengono rifiutati prima di invocare il codec.

## Rinvio HEIC / HEVC

HEIC contiene comunemente immagini codificate in HEVC. Lo stack multimediale libero dei repository ufficiali Fedora non fornisce un decoder HEVC approvato per questo profilo immagine. Il prodotto non deve pubblicizzare HEIC e poi fallire a runtime per un plugin mancante.

L'enum dei formati media Rust e l'importatore degli sfondi accettano quindi soltanto AVIF tramite libheif. Le firme HEIC/HEIF vengono rifiutate come non supportate. Per riabilitare HEIC servono:
- decoder approvato nei repository supportati;
- termini di licenza codec e redistribuzione documentati;
- manutenzione dei pacchetti e degli aggiornamenti Fedora;
- revisione di sicurezza del parser/decoder nativo;
- test positivi con file HEIC rappresentativi e input malformati.

## Stato delle verifiche

I nomi dei pacchetti Fedora sono presenti nel profilo KIWI. Il rilevatore Rust accetta soltanto AVIF e rifiuta HEIC. Un'immagine Fedora KIWI Live è stata generata e il desktop AureaOS è stato osservato in esecuzione sul Lenovo di riferimento il 7–8 dicembre 2026. Tuttavia, le informazioni disponibili non identificano il checksum/commit sorgente dell'immagine né dimostrano la decodifica AVIF su quell'immagine finale. AVIF non va dichiarato pronto per la produzione finché non viene identificata l'immagine candidata esatta e non vengono superati i test runtime AVIF.
