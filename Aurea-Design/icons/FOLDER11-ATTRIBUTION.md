<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# Folder11 — autorizzazione, provenienza e attribuzione

## Fonte upstream

- Repository: https://github.com/icon11-community/Folder11
- Catalogo ICO e metadati: https://github.com/icon11-community/Folder-Ico
- Discussione di autorizzazione: https://github.com/icon11-community/Folder11/issues/214
- Risposta del maintainer/contributor: https://github.com/icon11-community/Folder11/issues/214#issuecomment-7002599191
- Risposta AureaOS: https://github.com/icon11-community/Folder11/issues/214#issuecomment-7005697765

## Permesso concesso

Nella risposta pubblica del 19 novembre 2026, il contributor di Folder11 ha confermato che il progetto è disponibile a concedere ad AureaOS il permesso di usare, modificare e ridistribuire i design delle cartelle di base.

La stessa risposta chiarisce che Folder11 non può concedere diritti sui loghi e marchi di terze parti incorporati nelle icone. Questi elementi sono esclusi dal permesso e non devono essere inclusi nei pacchetti, nel repository AureaOS o nelle immagini di installazione.

Il contributor avverte inoltre che parte del materiale potrebbe essere ispirata o derivata da icone esterne non sempre tracciate o attribuite. La presenza di un file nel repository Folder11 non costituisce quindi, da sola, prova sufficiente che sia un design di base coperto dal permesso.

## Regole di selezione per AureaOS

1. Importare esclusivamente design di cartelle di base che siano riconoscibili come tali e non contengano loghi, marchi o elementi distintivi di terzi.
2. Escludere icone applicative, loghi commerciali, marchi registrati e varianti che riproducono branding di terzi.
3. Mettere in quarantena gli asset la cui provenienza o natura di design di base non sia verificabile; non inserirli nel runtime o nell'ISO.
4. Conservare il file originale upstream, l'autore e il percorso sorgente per ogni asset approvato.
5. Le modifiche AureaOS (dimensioni, ottimizzazione, palette o adattamenti) devono essere registrate senza cancellare la provenienza originale.
6. Attribuzione minima richiesta: collegamento al repository Folder11. AureaOS manterrà anche il riferimento alla discussione di autorizzazione.
7. Non applicare automaticamente GPL-3.0-or-later di AureaOS agli asset Folder11. Il permesso specifico e gli eventuali diritti dei singoli autori restano distinti dal codice AureaOS.
8. Il disclaimer pubblico Folder11 deve essere rispettato e la documentazione AureaOS deve dichiarare che i marchi di terzi sono esclusi e che Folder11 non garantisce diritti su opere di terzi.

## Stato

Autorizzazione scritta documentata per i design di cartelle di base, con esclusione esplicita dei loghi e marchi di terzi. Nessun import massivo è autorizzato da questo documento. Ogni file deve essere selezionato e registrato individualmente prima dell'inclusione nel repository, nei pacchetti o nell'ISO.



## Famiglia cartelle Fides — direzione visiva

Il riferimento visivo scelto per AureaOS è **Windows 11 / Microsoft Fluent**. La famiglia deve mantenere una sola grammatica grafica: cartella tridimensionale, stessa prospettiva, proporzioni, profondità, illuminazione e trattamento dei bordi. La differenza tra le categorie deve essere affidata al simbolo o all'elemento centrale, non a stili di illustrazione incompatibili.

La selezione privilegia le varianti Folder11 più vicine alle cartelle di Windows 11. Quando una categoria comune non è disponibile come design Folder11 autorizzabile, AureaOS può creare un derivato partendo dalla silhouette base autorizzata, usando simboli neutrali originali coerenti con Fluent. Ogni derivato deve essere dichiarato come tale e mantenere l'attribuzione alla base Folder11. Non si devono inventare corrispondenze con icone di applicazioni o marchi.

### Categorie previste

- Cartella standard
- Home personale
- Desktop
- Documenti
- Download
- Immagini
- Video
- Musica
- Pubblica / Condivisa
- Modelli
- Rete
- Cestino

### Inventario preliminare upstream (22 dicembre 2026)

La scansione dell'albero svg/ di Folder11 ha individuato file pertinenti per folder11.svg, downloads.svg, audio.svg, music.svg, pictures.svg (con varianti) e trash.svg. È presente anche network_server.svg, che rappresenta un server e non va automaticamente trattato come cartella Rete.

Non sono stati individuati, con questi nomi o equivalenti evidenti, design standard dedicati per Home, Desktop, Documenti, Video, Pubblica/Condivisa o Modelli. La mancanza di una variante dedicata non autorizza a riutilizzare un'icona applicativa o un simbolo branded.

Questo inventario è una ricognizione dei nomi e della struttura, non un'approvazione visiva o legale dei singoli SVG. Prima dell'importazione ogni file candidato va controllato nel dettaglio per contenuto, marchi, provenienza e coerenza con la famiglia; fino a quel controllo resta escluso dal runtime e dall'ISO.

_Last reviewed: 2026-12-22.
