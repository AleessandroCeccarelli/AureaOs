// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Human Interfaces
// Copyright (C) 2026 Alessandro Ceccarelli

//! Canonical localized labels for shared menu commands.
//!
//! Command identity stays in aurea-desktop-api; this catalog owns presentation
//! text so applications never invent competing labels for the same action.

use aurea_desktop_api::menus::MenuCommand;

use super::Locale;

/// Resolves the canonical label for a shared menu command.
///
/// Catalog order: Italian, US English, UK English, German, French, Spanish,
/// Portuguese. UK English intentionally shares the US English wording.
pub const fn menu_command_label(command: MenuCommand, locale: Locale) -> &'static str {
    let labels: [&'static str; 7] = match command {
        MenuCommand::New => ["Nuovo", "New", "New", "Neu", "Nouveau", "Nuevo", "Novo"],
        MenuCommand::Open => ["Apri", "Open", "Open", "Öffnen", "Ouvrir", "Abrir", "Abrir"],
        MenuCommand::Save => ["Salva", "Save", "Save", "Speichern", "Enregistrer", "Guardar", "Guardar"],
        MenuCommand::SaveAs => ["Salva con nome", "Save as", "Save as", "Speichern unter", "Enregistrer sous", "Guardar como", "Guardar como"],
        MenuCommand::Close => ["Chiudi", "Close", "Close", "Schließen", "Fermer", "Cerrar", "Fechar"],
        MenuCommand::Undo => ["Annulla", "Undo", "Undo", "Rückgängig", "Annuler", "Deshacer", "Desfazer"],
        MenuCommand::Redo => ["Ripeti", "Redo", "Redo", "Wiederholen", "Rétablir", "Rehacer", "Refazer"],
        MenuCommand::Cut => ["Taglia", "Cut", "Cut", "Ausschneiden", "Couper", "Cortar", "Cortar"],
        MenuCommand::Copy => ["Copia", "Copy", "Copy", "Kopieren", "Copier", "Copiar", "Copiar"],
        MenuCommand::Paste => ["Incolla", "Paste", "Paste", "Einfügen", "Coller", "Pegar", "Colar"],
        MenuCommand::SelectAll => ["Seleziona tutto", "Select all", "Select all", "Alles auswählen", "Tout sélectionner", "Seleccionar todo", "Selecionar tudo"],
        MenuCommand::Find => ["Trova", "Find", "Find", "Suchen", "Rechercher", "Buscar", "Localizar"],
        MenuCommand::Refresh => ["Aggiorna", "Refresh", "Refresh", "Aktualisieren", "Actualiser", "Actualizar", "Atualizar"],
        MenuCommand::ZoomIn => ["Aumenta zoom", "Zoom in", "Zoom in", "Vergrößern", "Zoom avant", "Ampliar", "Aumentar zoom"],
        MenuCommand::ZoomOut => ["Riduci zoom", "Zoom out", "Zoom out", "Verkleinern", "Zoom arrière", "Reducir zoom", "Diminuir zoom"],
        MenuCommand::ResetZoom => ["Reimposta zoom", "Reset zoom", "Reset zoom", "Zoom zurücksetzen", "Réinitialiser le zoom", "Restablecer zoom", "Redefinir zoom"],
        MenuCommand::Back => ["Indietro", "Back", "Back", "Zurück", "Précédent", "Atrás", "Voltar"],
        MenuCommand::Forward => ["Avanti", "Forward", "Forward", "Weiter", "Suivant", "Adelante", "Avançar"],
        MenuCommand::Up => ["Su", "Up", "Up", "Nach oben", "Monter", "Subir", "Subir"],
        MenuCommand::NewWindow => ["Nuova finestra", "New window", "New window", "Neues Fenster", "Nouvelle fenêtre", "Nueva ventana", "Nova janela"],
        MenuCommand::Minimize => ["Riduci a icona", "Minimize", "Minimize", "Minimieren", "Réduire", "Minimizar", "Minimizar"],
        MenuCommand::MaximizeRestore => ["Ingrandisci o ripristina", "Maximize or restore", "Maximize or restore", "Maximieren oder wiederherstellen", "Agrandir ou restaurer", "Maximizar o restaurar", "Maximizar ou restaurar"],
        MenuCommand::ArrangeWindows => ["Disponi finestre", "Arrange windows", "Arrange windows", "Fenster anordnen", "Organiser les fenêtres", "Organizar ventanas", "Organizar janelas"],
        MenuCommand::KeyboardShortcuts => ["Scorciatoie da tastiera", "Keyboard shortcuts", "Keyboard shortcuts", "Tastenkombinationen", "Raccourcis clavier", "Atajos de teclado", "Atalhos de teclado"],
        MenuCommand::HelpContents => ["Guida", "Help contents", "Help contents", "Hilfeinhalte", "Contenu de l’aide", "Contenido de ayuda", "Conteúdo da ajuda"],
        MenuCommand::About => ["Informazioni su AureaOS", "About AureaOS", "About AureaOS", "Über AureaOS", "À propos d’AureaOS", "Acerca de AureaOS", "Sobre o AureaOS"],
        MenuCommand::Rename => ["Rinomina", "Rename", "Rename", "Umbenennen", "Renommer", "Renombrar", "Renomear"],
        MenuCommand::DeleteToTrash => ["Sposta nel cestino", "Move to trash", "Move to trash", "In den Papierkorb verschieben", "Déplacer vers la corbeille", "Mover a la papelera", "Mover para o lixo"],
        MenuCommand::Properties => ["Proprietà", "Properties", "Properties", "Eigenschaften", "Propriétés", "Propiedades", "Propriedades"],
        MenuCommand::CreateFolder => ["Crea cartella", "Create folder", "Create folder", "Ordner erstellen", "Créer un dossier", "Crear carpeta", "Criar pasta"],
        MenuCommand::OpenTerminalHere => ["Apri terminale qui", "Open terminal here", "Open terminal here", "Terminal hier öffnen", "Ouvrir le terminal ici", "Abrir terminal aquí", "Abrir terminal aqui"],
        MenuCommand::ExtractHere => ["Estrai qui", "Extract here", "Extract here", "Hier entpacken", "Extraire ici", "Extraer aquí", "Extrair aqui"],
        MenuCommand::ExtractTo => ["Estrai in…", "Extract to…", "Extract to…", "Entpacken nach…", "Extraire vers…", "Extraer en…", "Extrair para…"],
        MenuCommand::CompressTo => ["Comprimi in…", "Compress to…", "Compress to…", "Komprimieren nach…", "Compresser vers…", "Comprimir en…", "Comprimir para…"],
        MenuCommand::FormatVolume => ["Formatta volume", "Format volume", "Format volume", "Volume formatieren", "Formater le volume", "Formatear volumen", "Formatar volume"],
        MenuCommand::EjectVolume => ["Espelli volume", "Eject volume", "Eject volume", "Medium auswerfen", "Éjecter le volume", "Expulsar volumen", "Ejetar volume"],
        MenuCommand::Share => ["Condividi", "Share", "Share", "Teilen", "Partager", "Compartir", "Partilhar"],
        MenuCommand::OpenWith => ["Apri con", "Open with", "Open with", "Öffnen mit", "Ouvrir avec", "Abrir con", "Abrir com"],
        MenuCommand::CopyPath => ["Copia percorso", "Copy path", "Copy path", "Pfad kopieren", "Copier le chemin", "Copiar ruta", "Copiar caminho"],
        MenuCommand::PinToQuickAccess => ["Aggiungi ad Accesso rapido", "Pin to Quick access", "Pin to Quick access", "An Schnellzugriff anheften", "Épingler à Accès rapide", "Anclar a Acceso rápido", "Afixar ao Acesso rápido"],
        MenuCommand::CreateShortcut => ["Crea collegamento", "Create shortcut", "Create shortcut", "Verknüpfung erstellen", "Créer un raccourci", "Crear acceso directo", "Criar atalho"],
        MenuCommand::Print => ["Stampa", "Print", "Print", "Drucken", "Imprimer", "Imprimir", "Imprimir"],
        MenuCommand::SetAsWallpaper => ["Imposta come sfondo", "Set as wallpaper", "Set as wallpaper", "Als Hintergrund festlegen", "Définir comme fond d’écran", "Usar como fondo de pantalla", "Definir como fundo"],
        MenuCommand::OpenDisplaySettings => ["Impostazioni schermo", "Display settings", "Display settings", "Anzeigeeinstellungen", "Paramètres d’affichage", "Configuración de pantalla", "Definições do ecrã"],
        MenuCommand::OpenPersonalization => ["Personalizzazione", "Personalization", "Personalization", "Personalisierung", "Personnalisation", "Personalización", "Personalização"],
    };
    let index = match locale {
        Locale::Italian => 0,
        Locale::EnglishUnitedStates | Locale::EnglishUnitedKingdom => 1,
        Locale::German => 3,
        Locale::French => 4,
        Locale::Spanish => 5,
        Locale::Portuguese => 6,
        _ => 1,
    };
    labels[index]
}
