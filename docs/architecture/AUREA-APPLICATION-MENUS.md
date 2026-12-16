# Menu condivisi delle applicazioni AureaOS

## Obiettivo

Le applicazioni AureaOS condividono un unico contratto semantico per menu,
comandi, etichette, icone Fluent e scorciatoie. Le applicazioni non ridefiniscono
le voci standard: dichiarano le capacità del controllo attivo e aggiungono
soltanto comandi specifici del proprio dominio.

Il riferimento di interazione è Windows 11: menu compatti, gerarchia chiara,
gruppi separati da divisori, stato hover/focus evidente, voci non disponibili
disabilitate e scorciatoie allineate a destra. La resa grafica resta coerente
con Fluent e con il tema AureaOS.

## Barra menu standard

Tutte le applicazioni che espongono una barra menu usano lo stesso ordine:

1. **File**
2. **Modifica**
3. **Visualizza**
4. **Vai**
5. **Finestra**
6. **Aiuto**

Il menu **Vai** raccoglie la navigazione contestuale dell'applicazione (indietro,
avanti, livello superiore e apertura delle destinazioni disponibili). Le
applicazioni possono ometterlo solo quando non esistono comandi di navigazione
significativi.

I menu contestuali e le applicazioni che non hanno una barra menu tradizionale
possono esporre gli stessi comandi attraverso superfici equivalenti, senza
cambiare identità, etichette o scorciatoie. Le etichette delle scorciatoie sono
mostrate nei menu principali a discesa, allineate nella colonna destra; non sono
ripetute nei menu contestuali.

## Voci canoniche

### File

- Nuovo
- Apri
- Salva
- Salva con nome
- Stampa
- Chiudi

I gruppi sono: creazione/apertura, salvataggio, stampa/chiusura.

### Modifica

- Annulla — Ctrl+Z
- Ripeti — Ctrl+Y
- Taglia — Ctrl+X
- Copia — Ctrl+C
- Incolla — Ctrl+V
- Elimina
- Seleziona tutto — Ctrl+A
- Trova — Ctrl+F

I gruppi sono: cronologia delle modifiche, operazioni sugli appunti e
selezione/ricerca. **Elimina** rimuove il contenuto selezionato nel controllo
attivo; non equivale a spostare un file nel Cestino.

### Visualizza

- Aggiorna
- Aumenta zoom
- Riduci zoom
- Reimposta zoom

Le applicazioni dichiarano quali operazioni sono applicabili alla propria
superficie.

### Finestra

- Nuova finestra
- Riduci a icona
- Ingrandisci o ripristina
- Disponi finestre

Le operazioni di finestra sono abilitate solo quando supportate dal tipo di
applicazione e dallo stato della finestra.

### Aiuto

- Scorciatoie da tastiera
- Guida
- Informazioni su AureaOS

## Stato e comportamento

- L'ordine delle voci condivise è stabile in tutte le applicazioni.
- Una voce non supportata resta visibile ma disabilitata; non viene sostituita
  da un comando dal significato diverso.
- Lo stato è calcolato sul controllo e sul documento attualmente attivi, non
  soltanto sulla finestra in primo piano.
- Taglia pubblica prima la selezione sul Clipboard di sistema e cancella il
  testo solo dopo l'accettazione dell'operazione.
- Copia, Taglia, Incolla e Seleziona tutto usano le stesse identità di comando
  nella barra menu, nel menu contestuale e nelle scorciatoie.
- I menu contestuali Windows 11-inspired mantengono una fascia primaria per
  le azioni più comuni e gruppi secondari contestuali.
- Le applicazioni possono aggiungere comandi propri dopo i gruppi standard;
  non possono cambiare etichette, scorciatoie o semantica dei comandi comuni.
- La colonna delle scorciatoie deriva esclusivamente da
  `MenuCommand::shortcut()` tramite `MenuCommandPresentation`; non sono
  ammesse tabelle duplicate nei renderer o nelle singole applicazioni.
- Una scorciatoia viene mostrata solo se il comando ha un binding canonico
  effettivamente supportato. Non si inventano combinazioni per riempire la
  colonna.

## Proprietà del contratto

- Identità e ordine: `aurea-desktop-api::menus`.
- Identificatori di trasporto: `aurea-desktop-api::menu_wire`.
- Etichette localizzate e simboli Fluent: `aurea-human-interfaces`.
- Abilitazione e dispatch: applicazione proprietaria del controllo o della
  finestra. Il Compositor non modifica direttamente il contenuto delle app.
