<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# Servizio AureaOS Device Lighting

## Stato

**Stato:** contratto Rust pubblico e indipendente dall'hardware creato. Questa
modifica non implementa provider Linux, rilevamento dei dispositivi,
registrazione nel runtime, impostazioni grafiche, OSD o supporto hardware.
Non sono state eseguite build o prove.

## Proprietà

Device Lighting è l'unica autorità AureaOS per l'illuminazione delle
periferiche: retroilluminazione delle tastiere, RGB per singolo tasto o zona,
mouse, cuffie, controller, mousepad e strisce LED compatibili.

Input rimane responsabile dell'identità della tastiera, degli eventi, dei
layout e delle politiche di input. Può comunicare metadati verificati, ma non
invia comandi di illuminazione. Compositor, Shell e Impostazioni sono
consumatori: non possiedono lo stato dell'illuminazione e non comunicano
direttamente con i protocolli delle periferiche.

Il crate Rust senza dipendenze aurea-device-lighting definisce:
- identità opaca dell'endpoint e categoria generale del dispositivo;
- capacità rilevate positivamente e zone logiche;
- comandi tipizzati per attivazione, luminosità, colore, effetti e ripristino;
- snapshot dello stato ed errori indipendenti dal provider;
- confine per i provider di piattaforma.

## Regole per i provider

1. Dichiarare solo capacità confermate da descrittori o interrogazioni
   riuscite dell'interfaccia del dispositivo.
2. ID vendor/product e nomi commerciali possono aiutare l'identificazione,
   ma non autorizzano capacità o comandi.
3. Preferire interfacce standard quando espongono davvero i controlli
   necessari. I protocolli proprietari restano in provider isolati, con
   identificazione esplicita e controlli dei permessi.
4. I controlli sconosciuti restano indisponibili: mai inviare comandi
   proprietari indovinati.
5. Il provider valida ogni comando rispetto al profilo e allo stato correnti.
   La rimozione del dispositivo invalida l'endpoint e le operazioni pendenti.
6. Non presentare uno stato software simulato come stato hardware reale.
7. Il servizio non dipende da Input, Shell, compositor o da una specifica
   libreria Linux per dispositivi.

## Obiettivi di compatibilità

- Retroilluminazione delle tastiere integrate nei notebook, anche quando
  controllata da firmware o interfacce della piattaforma.
- Tastiere USB e Bluetooth quando espongono un'interfaccia controllabile.
- Ricevitori wireless solo per le funzionalità realmente osservabili.
- Tastiere gaming con RGB globale, a zone o per singolo tasto quando il
  provider può indirizzare quei controlli.
- Altre periferiche compatibili tramite lo stesso contratto.

Una tastiera può inviare eventi di input senza esporre alcun controllo per
l'illuminazione: è una condizione normale e non un errore del servizio Input.

## Dispositivi della famiglia Logitech MX Keys

Il nome del modello non garantisce la presenza di un'interfaccia controllabile.
Luminosità, sensori di prossimità/luce ambientale, batteria e cambio host
saranno esposti soltanto se il dispositivo collegato e il provider possono
verificarli e gestirli. Questa API non dichiara il supporto di protocolli
proprietari Logitech.

## Integrazione futura

1. Inventariare le interfacce Linux e i confini esistenti di device e sessione.
2. Implementare provider circoscritti per interfacce standard o di piattaforma
   verificate; mantenere isolati i protocolli proprietari.
3. Registrare provider e ciclo di vita degli endpoint nel runtime AURORA.
4. Aggiungere i controlli in Impostazioni e l'OSD Shell come client dell'API.
5. Gestire rimozione, permessi, capacità ed errori.
6. Solo dopo la ricostruzione architetturale, autorizzare verifiche e prove
   hardware.

Questo documento non autorizza build, test, CI, ISO o campagne hardware.
