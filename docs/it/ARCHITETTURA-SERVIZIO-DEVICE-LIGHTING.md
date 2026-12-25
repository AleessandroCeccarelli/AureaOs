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


## Confine del provider Linux

Il contratto pubblico `aurea-device-lighting` resta indipendente da Linux e
senza dipendenze hardware. Rilevamento, accesso ai dispositivi e traduzione
dei protocolli appartengono a un adapter Linux separato.

Device Lighting non dipende da Input e non usa il suo registro dei dispositivi.
I due servizi possono osservare la stessa periferica, ma mantengono identità
runtime, capacità, stato e ciclo di vita indipendenti. La rimozione della
periferica deve essere gestita da ciascun servizio attraverso il proprio
percorso.

### Confini delle interfacce

- **LED Class (`/sys/class/leds`):** può esporre luminosità, accensione e
  trigger per singoli LED. Non garantisce RGB, illuminazione per tasto o zone.
- **Backlight Class (`/sys/class/backlight`):** riguarda la luminosità del
  display. Rimane di competenza Display e non costituisce un'API universale
  per la retroilluminazione delle tastiere.
- **HIDRAW (`/dev/hidraw*`):** fornisce report HID grezzi, non un protocollo
  universale RGB. Ogni provider deve conoscere e verificare il protocollo
  esatto, i modelli/revisioni supportati e i limiti dei report.
- **udev/sysfs:** consentono rilevamento e osservazione del ciclo di vita;
  non sono protocolli di comando per l'illuminazione.

Gli ID vendor/product possono selezionare un'implementazione di protocollo
già documentata, ma non dimostrano da soli che una funzione sia disponibile.

### Permessi e sessione

Aurea Session gestisce l'accesso ai nodi dispositivo attraverso libseat.
Questo percorso può essere utilizzato per HIDRAW quando il nodo è soggetto
alla politica della sessione.

Gli attributi sysfs non sono nodi dispositivo a caratteri: non devono essere
aperti tramite `AureaSession::open_device`. La loro autorizzazione richiede
un meccanismo distinto, esplicito e circoscritto. Non sono ammessi processi
desktop eseguiti come root, permessi di scrittura generalizzati su `/sys` o
accessi indiscriminati a `/dev/hidraw*`.

### Decisione architetturale

La direzione dipendenze è:

```text
Settings / Shell
       |
       v
Contratto pubblico Device Lighting
       |
       v
Servizio Device Lighting
       |
       v
Interfaccia provider circoscritta
       |
       v
Adapter Linux
       +-- provider LED Class
       +-- provider backlight di piattaforma verificato
       +-- provider HID specifici e isolati

Input e relativo adapter Linux: dominio indipendente
```

Non creare ora crate vuoti per provider ipotetici, un registro hardware
universale o dipendenze Linux nel contratto pubblico. Prima vanno definiti
generazioni degli endpoint, hotplug, riconciliazione degli snapshot,
sospensione/ripresa della sessione e comportamento dei comandi in caso di
rimozione della periferica.

La specifica completa del confine Linux è in
[ AURORA Device Lighting — Linux Provider Boundary
](../architecture/AURORA/13-DEVICE-LIGHTING-LINUX-PROVIDER-BOUNDARY.md).

Questa fase è architetturale: non autorizza build, test, CI, ISO o prove
hardware.
