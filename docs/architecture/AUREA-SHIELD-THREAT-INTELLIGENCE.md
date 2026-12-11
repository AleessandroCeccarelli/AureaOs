<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# Aurea Shield — Threat Intelligence Store

- Status: approved architectural direction; source/generation metadata and typed scan request/result contracts exist. Feed ingestion, persistent generation manager, local database and scanner runtime are not yet implemented.
- Date: 2026-12-11.
- Platform: AureaOS Roma, Fedora Linux 45.
- Implementation: Rust for AureaOS-owned components.
- Parent: [Aurea Shield — Active Defense](AUREA-SHIELD-ACTIVE-DEFENSE.md).

## 1. Purpose

Aurea Shield will maintain a local, isolated and automatically refreshed threat-intelligence store. It supplies trusted, versioned indicators to file inspection, application launch checks, download checks and network reputation services.

This is not a directory of executable malware samples. It stores detection data and metadata: signatures, cryptographic hashes, file/certificate indicators, supported YARA-compatible rules, malicious-domain/URL indicators, source provenance, confidence, timestamps, expiry and revocation information.

A known-threat database is one detection input, not proof that a file is safe. Unknown malware, packed samples, fileless attacks, compromised trusted software and behavior-based threats require additional controls.

## 2. Modular ownership

Target boundaries, created only when needed:

- `aurea-shield-intel-api`: Rust contracts for source identity, indicator metadata, database status and lookup results. Initial `ThreatIntelSourceId` and `ThreatIntelGeneration` metadata contracts are implemented in `Aurea-APIs/aurea-desktop-api/src/security/threat_intelligence.rs`; they validate bounded source identifiers, non-zero versions and validity windows. `threat_lookup.rs` adds exact SHA-256 lookup, bounded indicator identifiers, source provenance and distinct Match, NoMatch, Stale and Unavailable outcomes. These contracts do not authenticate manifests, verify file hashes, query a database or prove a generation is trusted. `threat_generation.rs` adds a per-source lifecycle state model: one active generation, one previous generation and one staged candidate; it enforces source consistency, currently-valid candidates, monotonic version promotion and expiry revalidation at activation. The model is in-memory only; durable atomic activation and crash recovery must be implemented by a manager using Aurea Storage transactions.
- `aurea-shield-intel-store`: local database lifecycle, atomic activation, retention, rollback protection and read-only query interface.
- `aurea-shield-intel-update`: network retrieval, TUF verification, feed-native signature validation, rate limits and scheduling.
- `aurea-shield-scanner`: bounded file-inspection orchestration and typed outcomes; no feed credentials or update policy. The shared API now defines `ScanRequestId`, broker-resolved `ScanObjectHandle`, `ScanRequest`, `ScanResourceBudget`, `ScanResult`, `ScanVerdict` and explicit incomplete reasons in `Aurea-APIs/aurea-desktop-api/src/security/scan.rs`. A private ClamD FILDES client, bounded in-memory read-only object registry and fixed-size worker pool now exist in `Aurea-Platform/aurea-security/src/clamd/`. The registry uses opaque random handles, UID ownership and revocation; peer identity can be read from Linux `SO_PEERCRED`; the queue has bounded capacity and cooperative cancellation. Full AureaOS capability/consent authorization, trusted IPC server integration, request-priority/fair scheduling, per-request CPU/memory/I/O enforcement and packaged-daemon verification remain outstanding.
- One adapter per approved feed and format.
- Shell Security Center: source, version, last successful update, database age, coverage limits and administrative actions.

Reuse Aurea Security identity, authorization, audit and crypto contracts, plus AureaUpdate's update infrastructure where the trust model permits. Do not create a second permission broker, identity service, update framework or crypto implementation.

## 3. Local threat-intelligence container

The database is a dedicated system-managed data area, not an ordinary user-writable folder and not one mutable text file.

Requirements:

- Dedicated service ownership; applications get read-only queries through an authorized API, never direct writes.
- Separate staging and active generations. The current lifecycle contract models one staged candidate, one active generation and one previous generation per source; production retention policy and durable snapshots remain the store manager's responsibility.
- Immutable, content-addressed artifacts after verification.
- Manifest containing source, format, version, publication time, expiry, digest, signature status and scanner compatibility.
- Strict bounds on storage, decompression ratio, entry count, record length and parser work.
- Indexes for exact hashes, hash prefixes, domains/URLs, certificates and supported signature formats.
- Per-source provenance and confidence; conflicting indicators retain provenance.
- Atomic activation only after all verification and consistency checks pass.
- Crash-safe recovery to the last verified generation.
- Explicit expiry/revocation; stale data is never displayed as current.
- No live malware samples in the production intelligence store.

Protect it with filesystem ownership, SELinux, service sandboxing and operation-time authorization. Apply encryption at rest according to data classification and the approved Aurea Security key-provider lifecycle; do not claim encryption before that provider exists.

## 3A. Persistent generation protocol

The production store will use the backend-neutral `aurea-storage` contracts and the approved private backend adapter. The current repository contains the storage API only; no concrete backend is approved for production until the release gate in [AureaOS Storage Architecture](AUREAOS-STORAGE-ARCHITECTURE.md) is satisfied. In particular, do not add a direct database dependency to Shield.

The generation manager must use immutable generation records and a small per-source state record. Its logical state contains the active generation identifier, the previous known-good generation identifier and, when an update is in progress, one staged generation identifier. The source identifier and generation version form a domain key; the on-disk encoding remains owned by the private store adapter and must be explicitly versioned.

Required protocol:

1. Acquire the single-writer ownership for the source through the storage service. Do not rely on concurrent writers racing on a mutable pointer.
2. Write staged generation records using bounded record values and the archive's configured limits. A partially written stage is never visible as active.
3. Validate record count, canonical keys, duplicate/conflict rules and the complete content digest by reading back the staged data. Metadata construction alone is not verification.
4. Commit a staged-complete marker only after all records and the manifest have passed validation. A crash before this marker leaves an incomplete stage that recovery must ignore and later clean up under policy.
5. Activate by changing the per-source active/previous pointers in one `Durable` storage transaction. The old active generation becomes previous in the same commit; never delete it before the pointer switch is durably committed.
6. On startup, read the committed state, verify archive integrity and revalidate the referenced immutable generation. If the active reference is invalid, report degraded/unavailable and attempt the last verified previous generation only under explicit rollback policy. Never silently create an empty store or label unverified data current.
7. Retain at most the active and one previous verified generation per source. Remove obsolete records only after successful activation and only when no committed pointer references them.

A multi-transaction stage is intentionally allowed because feed generations may exceed a single record or transaction budget. Visibility is controlled by the final state-pointer transaction, not by assuming the entire feed fits in one transaction. The storage backend must guarantee that a successful `Durable` commit survives the documented crash/power-loss model; that guarantee must be demonstrated by backend tests before this protocol is production-ready.


### CVD authenticity profile and trust-anchor lifecycle

Aurea Shield's production acceptance profile requires the **detached CVD signature** (`.sign`) and a certificate chain validated against a locally provisioned ClamAV trust anchor. ClamAV's upstream release notes document detached `.sign` files, a dedicated certificates directory, and a FIPS-like mode that disables MD5/SHA-1 for cryptographic verification and requires `.sign` files. The legacy signature embedded in the CVD header is not an acceptable production-only trust path for AureaOS.

- Download the CVD and its detached signature as untrusted bytes. TLS protects transport but does not establish publisher authenticity.
- Verify the detached signature before unpacking or parsing the archive. Reject missing signatures, unknown signers, invalid chains, unsupported algorithms, expired/not-yet-valid certificates, invalid key usage or any verification error.
- Trust anchors are provisioned by a trusted AureaOS system package/update path, not downloaded from the same feed endpoint they authenticate. A feed response must never add, replace or remove a trust anchor.
- Root rotation is an explicit platform trust-store update: ship old and new approved roots together during a reviewed overlap period, verify the new signer chain, then retire the old root through a separately authenticated OS update. Emergency revocation is a security update and must be audited.
- Pin the accepted certificate purpose and algorithm policy after inspecting the exact upstream certificate bundle and verifier behavior. Do not infer the detached signature's algorithm or chain policy from the file extension or a successful TLS connection.
- Do not silently fall back to the legacy header signature when the detached signature or trust store is unavailable. The update result is Unverified/Unavailable; the active verified generation remains untouched.
- After signature verification, independently validate bounded CVD structure, archive integrity and content digest. The CVD header's MD5 field is legacy format metadata/checksum and is never AureaOS's content-address or integrity primitive; compute SHA-256 over the exact accepted content and bind it to the staged generation.
- Never execute CVD bytecode or other executable content as part of parsing or verification. Initially accept only explicitly reviewed static signature formats; unsupported members make the feed incomplete or rejected according to the signed format policy.

The exact Talos signing certificate chain, current root bundle, signature algorithm, key-rotation process and distribution terms must be inspected from the official release artifacts before implementation. This document deliberately does not invent certificate fingerprints, public keys, algorithm identifiers or rotation dates. The verifier must have fixture tests for valid signatures, modified CVD bytes, modified detached signatures, wrong/untrusted signer, expired and not-yet-valid certificates, unsupported algorithms, missing `.sign`, root rotation, revocation and legacy-only packages.


### Talos certificate-bundle inspection — verified findings (2026-12-11)

#### English

The official Cisco-Talos/clamav source repository currently ships one CVD trust-anchor file: `certs/clamav.crt`. Its `certs/CMakeLists.txt` installs that file into the configured `CVD_CERTS_DIRECTORY`; it does not install a general-purpose operating-system CA bundle.

The certificate was parsed independently from the PEM published in that repository. Its observed identity and properties are:

- Subject and issuer: `OU=Arbor, O=Cisco, CN=Cisco Software Identity Root CA RSA 4096 SHA512 2099` (self-issued/self-signed root).
- Serial: `0493F2B851C5D5BED1`.
- Validity: 2024-01-24 18:45:25 UTC through 2099-01-24 18:45:25 UTC.
- Public key: RSA, 4096 bits.
- Certificate signature algorithm: `sha512WithRSAEncryption`.
- Critical extensions: `CA:TRUE`; key usage is limited to Certificate Sign and CRL Sign.
- SHA-256 certificate fingerprint: `6B:3D:4E:1B:5E:26:31:8C:0B:B6:A2:2F:B1:20:6D:28:7F:A3:FB:0C:5F:E3:4E:EB:BF:86:13:95:4F:8A:64:A7`.

This establishes the identity of the root currently shipped by the upstream source tree. It does **not**, by itself, prove which intermediate and leaf signer certificates appear in a current production `.sign` artifact, nor which digest/signature algorithm that particular PKCS#7 signature uses. The root certificate's own SHA-512 signature algorithm must not be confused with the detached content-signature algorithm.

The upstream implementation provides additional format facts: the detached signature file starts with `#clamsign-1.0`; the signature payload is parsed as a PKCS#7 digital signature; the verifier checks feature-level metadata and verifies the detached binary signature against the configured X.509 store. In FIPS-like mode the legacy embedded CVD signature is disabled and the detached signature is required. Upstream code currently constructs the trust store from certificate files with `.pem` or `.crt` extensions in the configured directory. The upstream CMake install rule, however, installs only `clamav.crt`.

**Rotation remains unverified.** The upstream source files and documentation reviewed here identify the installed root but do not specify a root-rotation schedule, overlap duration, transition procedure, emergency revocation channel or historical dual-root period. We must not invent one. Before implementation is finalized, inspect a current official CVD plus its matching `.sign` file, extract and identify the signer/intermediate chain, and obtain an authoritative Talos/Cisco statement or release evidence for root rollover and revocation. Until then, AureaOS's independently authenticated OS-update rotation policy remains our platform policy, not a claim about Talos's own operational procedure.

#### Italiano

Il repository ufficiale Cisco-Talos/clamav distribuisce attualmente un solo file di trust anchor per la verifica CVD: `certs/clamav.crt`. Il relativo `certs/CMakeLists.txt` installa questo file nella directory configurata come `CVD_CERTS_DIRECTORY`; non installa un bundle generico delle CA del sistema operativo.

Il certificato è stato analizzato indipendentemente dal PEM pubblicato nel repository. Identità e proprietà osservate:

- Subject e issuer: `OU=Arbor, O=Cisco, CN=Cisco Software Identity Root CA RSA 4096 SHA512 2099` (radice self-issued/self-signed).
- Seriale: `0493F2B851C5D5BED1`.
- Validità: dal 24 gennaio 2024 alle 18:45:25 UTC al 24 gennaio 2099 alle 18:45:25 UTC.
- Chiave pubblica: RSA a 4096 bit.
- Algoritmo di firma del certificato: `sha512WithRSAEncryption`.
- Estensioni critiche: `CA:TRUE`; key usage limitato a Certificate Sign e CRL Sign.
- Impronta SHA-256 del certificato: `6B:3D:4E:1B:5E:26:31:8C:0B:B6:A2:2F:B1:20:6D:28:7F:A3:FB:0C:5F:E3:4E:EB:BF:86:13:95:4F:8A:64:A7`.

Questo identifica la radice attualmente distribuita dal sorgente upstream. **Non** dimostra da solo quali certificati intermedi e leaf siano presenti in un artefatto `.sign` di produzione attuale, né quale algoritmo di digest/firma venga usato da quella specifica firma PKCS#7. L'algoritmo SHA-512 con cui è firmato il certificato radice non va confuso con l'algoritmo della firma distaccata dei contenuti.

L'implementazione upstream fornisce altri dettagli sul formato: il file di firma distaccata inizia con `#clamsign-1.0`; il payload viene interpretato come firma digitale PKCS#7; il verificatore controlla i metadati del feature level e verifica la firma binaria distaccata rispetto allo store X.509 configurato. In modalità FIPS-like la firma legacy incorporata nell'header CVD viene disabilitata e la firma distaccata diventa obbligatoria. Il codice upstream costruisce attualmente lo store di fiducia leggendo i file con estensione `.pem` o `.crt` presenti nella directory configurata. La regola CMake upstream, tuttavia, installa soltanto `clamav.crt`.

**La rotazione non è ancora verificata.** I sorgenti e la documentazione upstream esaminati identificano la radice installata, ma non specificano calendario di rotazione, durata della sovrapposizione, procedura di transizione, canale di revoca d'emergenza o eventuali periodi storici con due radici. Non dobbiamo inventare questi dettagli. Prima di concludere l'implementazione occorre esaminare un CVD ufficiale attuale insieme al suo `.sign` corrispondente, estrarre e identificare la catena signer/intermediate e ottenere da Talos/Cisco una dichiarazione autorevole o evidenze di rilascio sulla rotazione e sulla revoca. Fino ad allora, la rotazione tramite aggiornamenti OS autenticati di AureaOS resta una nostra policy di piattaforma, non una descrizione della procedura operativa interna di Talos.


### External CVD signature acquisition and policy distinction — verified upstream behavior (2026-12-11)

#### English

FreshClam's current upstream implementation derives the detached-signature filename from the database name and the version read from the CVD header: `<database>-<version>.cvd.sign` (for example, `daily-<version>.cvd.sign`). It requests this file from the same configured database server as the CVD.

The absence of this external signature is explicitly non-fatal in the ordinary legacy-compatible path: FreshClam logs that no external signature is available and continues, relying on the legacy CVD verification method. This behavior changes when FIPS-like cryptographic limits are enabled: the official `freshclam.conf.sample` states that `FIPSCryptoHashLimits yes` requires `.sign` files to verify CVD authenticity. The same setting disables MD5 and SHA-1 for cryptographic signature verification/trust decisions; it does not mean MD5/SHA-1 can never be calculated for non-cryptographic detection or informational purposes.

Therefore, the earlier blanket statement that a detached `.sign` is always mandatory was too broad. AureaOS must define its own stricter acceptance policy explicitly rather than misrepresenting upstream defaults. Recommended policy for Aurea Shield: require a valid detached signature for all newly accepted Talos CVD artifacts; never silently downgrade to legacy verification. If compatibility with legacy databases is ever needed, it must be a separate, explicit, user-visible policy with a documented security downgrade—not an automatic fallback.

The actual current production artifact has not yet been downloaded and inspected in this work session. The versioned filename behavior and fallback policy are source-code verified; the signer/intermediate chain, PKCS#7 digest/signature algorithm for a current artifact, and rotation/revocation process remain unverified.

#### Italiano

L'implementazione upstream attuale di FreshClam ricava il nome della firma distaccata dal nome del database e dalla versione letta nell'header CVD: `<database>-<versione>.cvd.sign` (per esempio `daily-<versione>.cvd.sign`). Il file viene richiesto allo stesso server configurato per il database CVD.

L'assenza della firma esterna non è esplicitamente fatale nel normale percorso compatibile con il legacy: FreshClam registra che la firma esterna non è disponibile e prosegue affidandosi al metodo legacy di verifica CVD. Il comportamento cambia quando vengono attivati i limiti crittografici FIPS-like: il file ufficiale `freshclam.conf.sample` dichiara che `FIPSCryptoHashLimits yes` richiede i file `.sign` per verificare l'autenticità dei CVD. La stessa impostazione disabilita MD5 e SHA-1 per le verifiche crittografiche e le decisioni di fiducia; non significa che MD5/SHA-1 non possano mai essere calcolati per finalità di rilevamento non crittografiche o informative.

Di conseguenza, la precedente affermazione secondo cui la firma distaccata `.sign` sarebbe sempre obbligatoria era troppo generale. AureaOS deve definire esplicitamente una propria policy di accettazione più rigorosa, senza attribuirla erroneamente ai valori predefiniti upstream. Policy raccomandata per Aurea Shield: richiedere una firma distaccata valida per tutti i nuovi artefatti CVD Talos accettati; non effettuare mai un downgrade silenzioso alla verifica legacy. Un'eventuale compatibilità con database legacy dovrà essere una policy separata, esplicita e visibile all'utente, con downgrade di sicurezza documentato, non un fallback automatico.

L'artefatto ufficiale di produzione attualmente distribuito non è ancora stato scaricato e analizzato in questa sessione. Il comportamento relativo al nome versionato e al fallback è verificato nel codice sorgente; catena signer/intermediate, algoritmo PKCS#7 dell'artefatto corrente e procedura di rotazione/revoca restano da verificare.



### Correction: official database acquisition policy (2026-12-11)

#### English

**Correction to the preceding inspection procedure:** direct scripted downloads of ClamAV signature databases using `curl`, `wget`, or similar tools are explicitly unsupported by Cisco-Talos and may be denied by the CDN with HTTP 403. The earlier suggestion to fetch `daily.cvd` and its `.sign` file directly with `curl` must not be followed. A 403 from that direct request does not, by itself, prove that the user's IP address is blocked; it is consistent with the documented restriction on direct scripted downloads.

The supported acquisition methods are FreshClam or CVDUpdate (`cvdupdate`). Use a current supported ClamAV release and FreshClam's verbose mode when diagnosing CDN access. Do not retry direct downloads, rotate IP addresses, spoof clients, or use alternate mirrors to evade the CDN policy. If a supported client still receives 403, capture its diagnostic output (including any Cloudflare Ray identifier) and follow Cisco-Talos support guidance.

For Aurea Shield research, obtain the CVD and matching detached signature through one of those supported clients, preserving the original files and acquisition metadata. The separate cryptographic inspection must then be performed locally against the isolated official certificate bundle; acquisition authorization and signature verification are distinct checks.

#### Italiano

**Correzione alla procedura di analisi precedente:** il download diretto e automatizzato dei database ClamAV tramite `curl`, `wget` o strumenti analoghi non è supportato esplicitamente da Cisco-Talos e può essere rifiutato dal CDN con HTTP 403. La precedente indicazione di scaricare direttamente `daily.cvd` e il relativo `.sign` tramite `curl` non deve essere seguita. Un 403 ottenuto con quella richiesta diretta, da solo, non dimostra che l'indirizzo IP dell'utente sia bloccato: è compatibile con la restrizione documentata sui download automatizzati diretti.

I metodi di acquisizione supportati sono FreshClam oppure CVDUpdate (`cvdupdate`). Utilizzare una versione corrente e supportata di ClamAV e la modalità verbose di FreshClam per diagnosticare l'accesso al CDN. Non ripetere download diretti, non cambiare IP, non falsificare client e non utilizzare mirror alternativi per aggirare la policy del CDN. Se anche un client supportato riceve 403, conservare l'output diagnostico (incluso l'eventuale identificativo Cloudflare Ray) e seguire le indicazioni di supporto Cisco-Talos.

Per l'analisi di Aurea Shield, acquisire il CVD e la firma distaccata corrispondente tramite uno di questi client supportati, conservando i file originali e i metadati di acquisizione. La successiva analisi crittografica dovrà essere eseguita localmente usando il bundle ufficiale dei certificati in una directory isolata: autorizzazione all'acquisizione e verifica della firma sono controlli distinti.

#### Official policy references

- FreshClam FAQ — HTTP 403/503/1020 and explicitly unsupported scripted curl/wget downloads: https://docs.clamav.net/faq/faq-freshclam.html
- CVD FAQ — use FreshClam or CVDUpdate, manual downloads discouraged: https://docs.clamav.net/faq/faq-cvd.html
- Signature management — FreshClam usage: https://docs.clamav.net/manual/Usage/SignatureManagement.html

### Official artifact inspection procedure — supported operator workflow (direct-download correction applied) (2026-12-11)

#### English

The upstream `sigtool` manual confirms that detached CVD signatures are named `<database>-<version>.cvd.sign`, must be placed beside the target CVD, and are checked with `sigtool --verify <file.cvd> --cvdcertsdir <directory>`. The version is taken from the CVD header; do not guess or hard-code it.

For a controlled inspection on a Fedora development host, use a temporary directory and download the official CVD from `https://database.clamav.net`. Read the version from the first 512 bytes, construct the versioned signature filename, download it from the same host, then verify using the official ClamAV tool and the isolated upstream certificate directory. Do not copy these certificates into AureaOS's system trust store. Preserve the exact downloaded artifacts, their SHA-256 hashes, download timestamp, tool version, verification output and certificate inventory as inspection evidence. The inspection is not complete until the actual signer chain and PKCS#7 algorithms have been extracted from the downloaded `.sign` file.

#### Italiano

Il manuale upstream di `sigtool` conferma che le firme CVD distaccate si chiamano `<database>-<versione>.cvd.sign`, devono trovarsi accanto al CVD e vengono verificate con `sigtool --verify <file.cvd> --cvdcertsdir <directory>`. La versione deve essere letta dall'header CVD: non va indovinata né fissata nel codice.

Per un'analisi controllata su Fedora, usare una directory temporanea e scaricare il CVD ufficiale da `https://database.clamav.net`. Leggere la versione dai primi 512 byte, costruire il nome versionato della firma, scaricarla dallo stesso host e verificare con lo strumento ufficiale ClamAV e con la directory isolata dei certificati upstream. Non copiare questi certificati nello store di fiducia del sistema AureaOS. Conservare gli artefatti esatti, gli hash SHA-256, l'ora del download, la versione dello strumento, l'output della verifica e l'inventario dei certificati come evidenza dell'analisi. L'ispezione non è completa finché non sono stati estratti dalla firma `.sign` reale la catena del firmatario e gli algoritmi PKCS#7.

#### Additional primary upstream evidence

- FreshClam versioned signature download and legacy fallback: https://github.com/Cisco-Talos/clamav/blob/main/libfreshclam/libfreshclam_internal.c
- FIPS-like requirement and configuration semantics: https://github.com/Cisco-Talos/clamav/blob/main/etc/freshclam.conf.sample
- Feature history for external CVD signatures: https://github.com/Cisco-Talos/clamav/blob/main/NEWS.md

#### Primary upstream evidence

- Root certificate: https://github.com/Cisco-Talos/clamav/blob/main/certs/clamav.crt
- Installation rule: https://github.com/Cisco-Talos/clamav/blob/main/certs/CMakeLists.txt
- Detached-signature implementation: https://github.com/Cisco-Talos/clamav/blob/main/libclamav_rust/src/codesign.rs
- CVD verification path: https://github.com/Cisco-Talos/clamav/blob/main/libclamav/cvd.c
- Release notes for external `.sign` support and FIPS-like mode: https://github.com/Cisco-Talos/clamav/blob/main/NEWS.md
- Cisco PKI certificate catalogue: https://www.cisco.com/security/pki/

### Persistence and trust gates

The current `ThreatIntelGeneration` constructor validates metadata consistency and time bounds; it does not authenticate a publisher, verify a manifest signature or prove that stored records match the declared digest. The in-memory `ThreatIntelGenerationSet` is a lifecycle model, not an authorization boundary. Production activation must accept only a generation produced by a separately reviewed verification pipeline with an unforgeable in-process verification result. Ordinary applications and untrusted feed parsers must not be able to manufacture that result.

Before implementing the manager, define the verifier boundary and its trust-root lifecycle (including root rotation, revocation, threshold policy, expiry and rollback protection). The manager must not infer verification from a boolean supplied by a caller or from a public metadata constructor.

The storage contracts also need a reviewed single-writer ownership mechanism and a documented durable-commit/recovery guarantee from the concrete backend. Until both the verification boundary and backend release gate exist, the protocol above is a design contract only; no production generation may be activated or described as durably protected.

## 4. Trusted automatic updates

Each source is explicitly allow-listed and has its own adapter, format policy, trust root, cadence, expiry rules and failure behavior.

Pipeline:

1. Fetch bounded metadata and artifacts over authenticated TLS.
2. Verify the feed's native authenticity mechanism. For the initial ClamAV CVD source, validate the Talos signature and all CVD integrity metadata using a reviewed implementation and pinned trust material.
3. Use TUF when AureaOS republishes feeds through an Aurea-managed repository or when a source explicitly provides TUF metadata. TUF does not replace the source's native signature check; do not assume the public ClamAV CVD distribution is itself a TUF repository.
4. Reject expired, malformed, oversized, replayed, downgraded or untrusted artifacts.
5. Parse in a restricted, resource-bounded worker; all feed bytes are hostile input.
6. Validate schema, record limits, duplicate/conflict rules and scanner compatibility.
7. Build a staged generation without touching the active database.
8. Run integrity checks, then atomically activate.
9. Keep a bounded last-known-good generation. Any recovery rollback raises a security-health event.
10. Audit source, version and outcome without logging private browsing history, file contents or secrets.

A failed update never disables the existing verified database. Security Center reports its age and degraded status. A database beyond its policy-defined maximum age is not described as current. High-risk operations may be restricted by policy; desktop availability must not be silently misrepresented.

Use randomized scheduling/backoff and bandwidth limits. An unauthenticated feed response can never trigger Lockdown or arbitrary system actions.

## 5. Initial feed evaluation

### Initial upstream source: Cisco Talos via ClamAV CVD

**Selected as Aurea Shield's first upstream file-signature source, subject to the implementation gates below.** Cisco Talos maintains the official ClamAV signature set and ClamAV distributes it in CVD containers. The CVD format is digitally signed; ClamAV's official documentation identifies FreshClam as the supported updater and says the database is usually updated once or twice per day. AureaOS will track the upstream source's supported release policy and update cadence rather than hard-code a fixed daily schedule.

- Official signature source: Cisco Talos / ClamAV CVD.
- Distribution format: signed CVD, with CDIFF incremental updates where supported.
- Upstream updater: FreshClam is the official ClamAV updater and is included in the isolated `aurea-shield-clamav` runtime package. AureaOS will own its service lifecycle, scheduling, permissions and failure policy; FreshClam will not be exposed as a user-facing system command.
- AureaOS integration: a dedicated native-Rust feed adapter will retrieve bounded artifacts, verify the CVD signature and metadata, and stage the verified content through Aurea Shield's update pipeline.
- Engine decision: **ClamAV 1.5.5 is selected as the first isolated file-scanning backend for Aurea Shield**, packaged as `aurea-shield-clamav` under a private versioned libexec prefix. This is an explicit choice to use the upstream native ClamAV engine; it is not represented as a Rust-native implementation and does not replace AureaOS-owned policy, authorization, IPC, audit or user experience. The runtime package has been built and inspected, but the scanner/updater services and application-facing broker are not yet integrated. See [Aurea Shield — ClamAV Runtime Integration](AUREA-SHIELD-CLAMAV-RUNTIME.md).
- Format support: do not assume every CVD member is safe or supported to parse. Start with explicitly reviewed static signature formats. Exclude executable bytecode signatures unless a separate threat model, signature policy and strong sandboxing review approves them. ClamAV documentation warns that bytecode signatures are executable plugins and have a weaker sandboxing model than ordinary signatures.
- Coverage: a parser for selected ClamAV formats is not equivalent to full ClamAV engine compatibility. Unsupported formats must be reported as unsupported, never silently ignored while claiming full coverage.

Before enabling this source in production, review the CVD header/signature algorithm and trust-key rotation, parser bounds, CDIFF application and rollback behavior, upstream version support and access policy, licensing/redistribution, false-positive correction process, and compatibility with the Rust 1.100 MSRV and Fedora 45. Build conformance fixtures from benign test data and verify signature rejection, malformed-container rejection, downgrade/replay rejection and crash-safe staging.

The isolated ClamAV 1.5.5 runtime package has been built and its payload and ELF dependency closure inspected. However, no production CVD update pipeline, managed FreshClam service, managed ClamD service, authenticated broker or application-facing scanner integration is active. The package is an engine artifact, not a claim that Aurea Shield already provides production malware detection.

### URL and domain reputation

Keep URL/domain intelligence separate from file signatures. Google's published terms distinguish non-commercial Safe Browsing API use from commercial Web Risk use. AureaOS must not build a commercial dependency on a non-commercial API. Any provider requires terms, privacy, local-cache/update and fallback review.

Do not upload full URLs, browsing history, document names or file contents by default. Prefer local lookups and privacy-preserving protocols. Any remote confirmation requires separate review and disclosure.

### Additional feeds

YARA, certificate reputation and other curated feeds require documented ownership, provenance, licensing, authenticity, maintenance, false-positive process and operational support. Community feeds remain untrusted input until verified and reviewed.

## 6. Scanner results and limits

The scanner returns structured findings, never shell commands or direct containment actions:

- `CleanAccordingToCurrentDefinitions`: no supported indicator matched; not a guarantee of safety.
- `KnownThreat`: verified indicator matched, with source and signature identifier.
- `Suspicious`: heuristic/behavior evidence needs analysis.
- `Unsupported`: file type, encryption, archive depth or format is outside coverage.
- `Incomplete`: resource/time limit, I/O error or scanner failure prevented a complete check.
- `DatabaseStale`: required intelligence generation is too old for policy.

Every result includes database generation, source provenance, scan scope, limitations and event ID. Unsupported, incomplete, unknown or stale results are never silently converted to Clean.

Scanning is asynchronous, resource-bounded and isolated from compositor/shell. Initial `ScanTrigger`, `ScanWorkClass` and `ScanResourceBudget` contracts are implemented in `Aurea-APIs/aurea-desktop-api/src/security/scan.rs`. They describe policy-supplied ceilings but do not schedule jobs or enforce limits. Enforce file-size, recursion, archive-depth, decompression-ratio, CPU, memory and wall-clock limits. Never execute a file to inspect it. Do not follow symlinks or cross mount boundaries unless explicit policy permits it.


## 6A. Operating model — quiet, event-driven protection

Aurea Shield is not a traditional always-on full-disk antivirus scanner. Its default desktop operating mode is **event-driven, on-access and resource-aware**, inspired by the user experience of macOS XProtect/Gatekeeper. The comparison is about the protection model and user experience, not a claim of identical implementation or detection coverage.

Default behavior:

- Do not continuously walk the filesystem or repeatedly hash unchanged files.
- Do not run scheduled full-disk scans by default.
- Do not keep a large scanning engine or full intelligence database resident in RAM.
- Do not run expensive behavioral analysis continuously on every process.
- Keep the small policy/decision path dormant or event-driven; start bounded workers only for concrete events.
- Use the local indexed intelligence store for fast lookups. Memory-map or load only bounded index pages/segments when justified by measured performance; release transient buffers after use.
- Cache verdicts by stable file identity plus content/version metadata, not path alone. Invalidate on content change, replacement, signature database generation change, or relevant policy update.
- Use file provenance and trusted package/signature metadata to prioritize checks, without treating a valid publisher signature as proof that software is harmless.
- On first launch, changed executable, newly downloaded executable, newly installed package, or an explicit open/execute request, perform a bounded check before allowing execution where the platform integration can enforce it.
- When intelligence definitions update, re-evaluate only affected cached objects or high-risk known locations using bounded batches; never launch an unbounded whole-disk scan.
- Keep periodic work limited to small metadata refresh and security-health checks. Full scans are explicit user/admin operations, optional, cancellable, scheduled only by policy, and automatically yield to interactive workloads.

### Resource policy

Every worker must have explicit limits for CPU time, memory, I/O throughput, file size, archive depth, decompression ratio, concurrency and wall-clock duration.

- Interactive applications and compositor always take priority over background intelligence work.
- Use low-priority scheduling and I/O controls supported by the platform; do not assume one Linux scheduler feature exists on every supported kernel.
- On battery, thermal pressure, low-memory conditions or older/low-resource hardware, reduce concurrency and defer non-urgent work.
- When the system is busy, pause or yield promptly; resume from a durable cursor/checkpoint rather than restarting large jobs.
- A single event must not spawn unbounded workers. Apply deduplication, per-source queues and global concurrency caps.
- Keep the local lookup path small and predictable. If a scan exceeds its budget, return Incomplete/Deferred, not Clean.
- Security-critical launch checks may not be silently skipped due to resource pressure. If a mandatory check cannot complete, the policy must make an explicit decision (for example, block an untrusted executable or ask for an authorized override); it must not pretend the check succeeded.

### User experience

Normal protection is silent. The user sees a notification only when an action is blocked, a credible threat is found, the database is stale beyond policy, or protection is degraded. Security Center can show status and history, but there is no requirement for a permanently visible antivirus window or tray animation.

The user and administrator can request an on-demand scan. Such a scan is visible, cancellable and resource-throttled. Managed environments may define stricter schedules, but those policies must disclose their resource budget and must not silently override safety-critical interactive workloads.

## 7. Response and false-positive safety

The scanner cannot kill processes, delete files, quarantine data or activate Lockdown. It sends authenticated typed findings to Aurea Shield Core for correlation and policy evaluation.

- Confirmed malicious file before execution: block the specific open/execute operation and offer quarantine.
- Heuristic-only finding: warn or restrict the specific operation proportionally.
- False positive: preserve provenance, allow authorized review and support signed feed correction/revocation.
- Scanner unavailable or database stale: report degraded protection and apply explicit policy to high-risk operations; never claim a clean scan.

Quarantine is a separate access-controlled, non-executable area. Preserve evidence and original metadata; restore only after authorization and revalidation. Automatic deletion is not the default. A feed match alone never authorizes host-wide Lockdown.

## 8. Privacy and audit

- Local matching is the default.
- Never send file contents, clipboard data, credentials, private keys or full paths to feed providers.
- Do not upload file hashes or URLs automatically unless a separately approved privacy-preserving protocol and user/admin policy permit it.
- Audit updates, verification failures, generation activation, stale status, scan outcomes and authorized quarantine/restore operations.
- Keep events bounded and free of sensitive payloads.
- Expose database health and protection limitations in Security Center.

## 9. Implementation sequence

1. Define source, feed manifest, indicator, generation, update status and scan-result contracts in Rust. Initial source/generation metadata, exact SHA-256 lookup outcomes, per-source generation lifecycle transitions, event-trigger and resource-budget contracts are now present in `aurea-desktop-api/src/security/`; feed verification, persistent generation management, database access and scanning remain future work.
2. Inventory existing AureaUpdate/TUF, security audit, authorization and storage interfaces; reuse them. Apply TUF only to repositories that actually publish TUF metadata or to an Aurea-managed mirror.
3. Implement and independently review the Cisco Talos/ClamAV CVD adapter and its native signature verification; begin with a narrowly defined, reviewed subset of static signature formats.
4. Implement a read-only local store and deterministic test feed; no network updater yet.
5. Implement a bounded parser and atomic generation activation.
6. Add authenticated automatic updates with feed-native verification; add TUF only for compatible TUF repositories or an Aurea-managed mirror.
7. Add one scanner backend and prove coverage, false-positive handling and resource limits.
8. Connect findings to Shield Core in observe-only mode.
9. Add scoped block/quarantine only after authorization, audit and recovery tests.
10. Add URL reputation only after provider terms and privacy review.

## 10. References
- ClamAV release notes for detached CVD signatures, certificate directory and FIPS-like verification mode: https://github.com/Cisco-Talos/clamav/blob/main/NEWS.md
- ClamAV command-line documentation for detached CVD signature verification and root CA certificates: https://github.com/Cisco-Talos/clamav/blob/main/docs/man/clamscan.1.in

- ClamAV signatures and CVD format: https://docs.clamav.net/manual/Signatures.html
- ClamAV CVD verification and update FAQ: https://docs.clamav.net/faq/faq-cvd.html
- ClamAV signature update management: https://docs.clamav.net/manual/Usage/SignatureManagement.html
- ClamAV terminology (CVD/CDIFF): https://docs.clamav.net/appendix/Terminology.html
- ClamAV end-of-life and signature database access policy: https://docs.clamav.net/faq/faq-eol.html
- The Update Framework: https://theupdateframework.github.io/specification/latest/
- Google Safe Browsing API terms: https://developers.google.com/safe-browsing/reference/rest


### Local ClamAV 1.5.5 detached-signature verification — successful (2026-12-11)

A local, isolated ClamAV 1.5.5 build was compiled and installed under the operator's analysis directory; it did not replace Fedora's installed ClamAV 1.4.7 packages or system binaries. The build used the upstream `CVD_CERTS_DIRECTORY` setting pointing to a dedicated directory containing the upstream `clamav.crt` trust anchor.

FreshClam 1.5.5 was configured with a separate database directory and `FIPSCryptoHashLimits yes`. It downloaded the three official CVD databases and their version-matched detached signature files:

| Database | CVD version | Detached signature | FreshClam database load |
|---|---:|---|---|
| daily | 28208 | `daily-28208.cvd.sign` | Passed |
| main | 63 | `main-63.cvd.sign` | Passed |
| bytecode | 339 | `bytecode-339.cvd.sign` | Passed |

Each artifact was then independently passed to the ClamAV 1.5.5 `sigtool --verify FILE --cvdcertsdir DIRECTORY` command, explicitly using the dedicated Talos certificate directory. All three invocations returned exit status 0 and reported:

- `daily.cvd`: successfully verified with `daily-28208.cvd.sign`.
- `main.cvd`: successfully verified with `main-63.cvd.sign`.
- `bytecode.cvd`: successfully verified with `bytecode-339.cvd.sign`.

All three signatures identified the signer as `ClamAV_datafiles_release`.

This is direct verification evidence for these exact downloaded artifacts against the configured ClamAV trust store. It does not yet establish the detailed PKCS#7 signer/intermediate certificate chain, the content-signature digest algorithm, Talos's root-rotation/revocation procedure, or long-term production update behavior. Those remain explicit investigation and implementation gates.

The local installation is an engineering validation only. It is not yet an AureaOS RPM, KIWI package, system service, or production update pipeline. Fedora's host packages remain at `1.4.7-1.fc45`; no host package was replaced.
