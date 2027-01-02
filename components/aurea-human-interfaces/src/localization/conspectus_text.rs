// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Human Interfaces
// Copyright (C) 2026 Alessandro Ceccarelli

//! Localized labels of Conspectus.
//!
//! Applications store these stable identifiers and resolve them at
//! presentation time; the wording lives only in this catalog. Templates use
//! `{page}` and `{count}` placeholders filled by the caller.

use super::Locale;

/// Stable message identifiers of Conspectus.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ConspectusText {
    /// The name shown in the title bar when no file is open.
    AppName,
    /// Shown in the empty window.
    OpenHint,
    /// Position in the document, for example "3 / 12".
    PageOf,
    PasswordRequired,
    PasswordLabel,
    WrongPassword,
    Open,
    Cancel,
    UnsupportedFile,
    EmptyFile,
    FileTooLarge,
    DamagedFile,
    UnsupportedEncryption,
    /// A file kind the reader exists for but the window cannot show yet.
    NotShownYet,
    /// Written on a page where a picture of a document cannot be drawn.
    LabelImage,
    /// Written on a page where a chart cannot be drawn.
    LabelChart,
    /// Written on a page where a drawing cannot be drawn.
    LabelDrawing,
    /// A file that is password-protected Word or Excel: not readable yet.
    OfficeEncrypted,
    /// Title of the print card and its button.
    PrintTitle,
    /// Label of the printer list.
    PrintPrinter,
    /// Label of the copies stepper.
    PrintCopies,
    /// Label of the page-range field; an empty field prints every page.
    PrintRange,
    /// Option: print on both sides of the paper.
    PrintTwoSided,
    /// Option: print sideways.
    PrintLandscape,
    /// No printer is set up.
    PrintNoPrinters,
    /// The print service is not running.
    PrintUnavailable,
    /// The service refused the job.
    PrintFailed,
    /// The page range cannot be read.
    PrintBadRange,
    /// No printer is chosen.
    PrintChoosePrinter,
    /// The job was handed to the printer.
    PrintSent,
    /// Shown while a file is dragged over the window.
    DropToOpen,
    /// The file chooser's title.
    OpenTitle,
    /// The chooser's filter for what Conspectus can open.
    OpenDocuments,
    /// The chooser's filter that shows every file.
    OpenAllFiles,
    /// Opening a file is not possible (no file chooser).
    OpenUnavailable,
    /// The paper size field.
    PrintPaper,
    /// The paper choice that leaves the size to the printer.
    PrintPaperAuto,
    /// Marks a printer reached over the network.
    PrintNetwork,
    /// Marks a printer that cannot be reached right now.
    PrintOffline,
    /// A file kind that has no PDF form yet.
    CannotPrintThis,
}

impl ConspectusText {
    /// Every identifier, for catalog completeness checks.
    pub const ALL: [Self; 40] = [
        Self::AppName,
        Self::OpenHint,
        Self::PageOf,
        Self::PasswordRequired,
        Self::PasswordLabel,
        Self::WrongPassword,
        Self::Open,
        Self::Cancel,
        Self::UnsupportedFile,
        Self::EmptyFile,
        Self::FileTooLarge,
        Self::DamagedFile,
        Self::UnsupportedEncryption,
        Self::NotShownYet,
        Self::LabelImage,
        Self::LabelChart,
        Self::LabelDrawing,
        Self::OfficeEncrypted,
        Self::PrintTitle,
        Self::PrintPrinter,
        Self::PrintCopies,
        Self::PrintRange,
        Self::PrintTwoSided,
        Self::PrintLandscape,
        Self::PrintNoPrinters,
        Self::PrintUnavailable,
        Self::PrintFailed,
        Self::PrintBadRange,
        Self::PrintChoosePrinter,
        Self::PrintSent,
        Self::DropToOpen,
        Self::OpenTitle,
        Self::OpenDocuments,
        Self::OpenAllFiles,
        Self::OpenUnavailable,
        Self::PrintPaper,
        Self::PrintPaperAuto,
        Self::PrintNetwork,
        Self::PrintOffline,
        Self::CannotPrintThis,
    ];

    /// Resolves the text for `locale`. UK English shares US English wording;
    /// locales without a catalog yet fall back to US English.
    pub const fn resolve(self, locale: Locale) -> &'static str {
        let row = self.row();
        let index = match locale {
            Locale::Italian => 0,
            Locale::German => 2,
            Locale::French => 3,
            Locale::Spanish => 4,
            Locale::Portuguese => 5,
            _ => 1,
        };
        row[index]
    }

    /// Order: Italian, English, German, French, Spanish, Portuguese.
    const fn row(self) -> [&'static str; 6] {
        match self {
            Self::AppName => [
                "Conspectus",
                "Conspectus",
                "Conspectus",
                "Conspectus",
                "Conspectus",
                "Conspectus",
            ],
            Self::OpenHint => [
                "Trascina qui un file o premi Ctrl+O",
                "Drop a file here or press Ctrl+O",
                "Datei hierher ziehen oder Strg+O drücken",
                "Déposez un fichier ici ou appuyez sur Ctrl+O",
                "Suelta un archivo aquí o pulsa Ctrl+O",
                "Largue um ficheiro aqui ou prima Ctrl+O",
            ],
            Self::PageOf => [
                "{page} / {count}",
                "{page} / {count}",
                "{page} / {count}",
                "{page} / {count}",
                "{page} / {count}",
                "{page} / {count}",
            ],
            Self::PasswordRequired => [
                "Questo file è protetto da una password",
                "This file is protected by a password",
                "Diese Datei ist durch ein Passwort geschützt",
                "Ce fichier est protégé par un mot de passe",
                "Este archivo está protegido con una contraseña",
                "Este ficheiro está protegido por uma palavra-passe",
            ],
            Self::PasswordLabel => [
                "Password",
                "Password",
                "Passwort",
                "Mot de passe",
                "Contraseña",
                "Palavra-passe",
            ],
            Self::WrongPassword => [
                "La password non è corretta",
                "The password is not correct",
                "Das Passwort ist nicht korrekt",
                "Le mot de passe n’est pas correct",
                "La contraseña no es correcta",
                "A palavra-passe não está correta",
            ],
            Self::Open => ["Apri", "Open", "Öffnen", "Ouvrir", "Abrir", "Abrir"],
            Self::Cancel => [
                "Annulla",
                "Cancel",
                "Abbrechen",
                "Annuler",
                "Cancelar",
                "Cancelar",
            ],
            Self::UnsupportedFile => [
                "Questo tipo di file non si può ancora aprire",
                "This kind of file cannot be opened yet",
                "Diese Dateiart kann noch nicht geöffnet werden",
                "Ce type de fichier ne peut pas encore être ouvert",
                "Este tipo de archivo todavía no se puede abrir",
                "Este tipo de ficheiro ainda não pode ser aberto",
            ],
            Self::EmptyFile => [
                "Il file è vuoto",
                "The file is empty",
                "Die Datei ist leer",
                "Le fichier est vide",
                "El archivo está vacío",
                "O ficheiro está vazio",
            ],
            Self::FileTooLarge => [
                "Il file è troppo grande per essere aperto",
                "The file is too large to open",
                "Die Datei ist zu groß zum Öffnen",
                "Le fichier est trop volumineux pour être ouvert",
                "El archivo es demasiado grande para abrirlo",
                "O ficheiro é demasiado grande para ser aberto",
            ],
            Self::DamagedFile => [
                "Il file è danneggiato e non si può leggere",
                "The file is damaged and cannot be read",
                "Die Datei ist beschädigt und kann nicht gelesen werden",
                "Le fichier est endommagé et ne peut pas être lu",
                "El archivo está dañado y no se puede leer",
                "O ficheiro está danificado e não pode ser lido",
            ],
            Self::UnsupportedEncryption => [
                "Questo file usa una protezione che Conspectus non sa leggere",
                "This file uses a protection Conspectus cannot read",
                "Diese Datei verwendet einen Schutz, den Conspectus nicht lesen kann",
                "Ce fichier utilise une protection que Conspectus ne sait pas lire",
                "Este archivo usa una protección que Conspectus no puede leer",
                "Este ficheiro usa uma proteção que o Conspectus não consegue ler",
            ],
            Self::NotShownYet => [
                "Questo file si può leggere, ma la finestra non lo mostra ancora",
                "This file can be read, but the window cannot show it yet",
                "Diese Datei lässt sich lesen, das Fenster zeigt sie aber noch nicht an",
                "Ce fichier peut être lu, mais la fenêtre ne peut pas encore l’afficher",
                "Este archivo se puede leer, pero la ventana todavía no lo muestra",
                "Este ficheiro pode ser lido, mas a janela ainda não o mostra",
            ],
            Self::LabelImage => ["immagine", "image", "Bild", "image", "imagen", "imagem"],
            Self::LabelChart => [
                "grafico",
                "chart",
                "Diagramm",
                "graphique",
                "gráfico",
                "gráfico",
            ],
            Self::LabelDrawing => [
                "disegno",
                "drawing",
                "Zeichnung",
                "dessin",
                "dibujo",
                "desenho",
            ],
            Self::OfficeEncrypted => [
                "Questo documento Office è protetto da password: la lettura dei file Office cifrati non è ancora disponibile",
                "This Office document is password-protected: reading encrypted Office files is not available yet",
                "Dieses Office-Dokument ist passwortgeschützt: verschlüsselte Office-Dateien lassen sich noch nicht lesen",
                "Ce document Office est protégé par mot de passe : la lecture des fichiers Office chiffrés n’est pas encore disponible",
                "Este documento de Office está protegido con contraseña: todavía no se pueden leer archivos de Office cifrados",
                "Este documento do Office está protegido por palavra-passe: a leitura de ficheiros Office cifrados ainda não está disponível",
            ],
            Self::PrintTitle => [
                "Stampa", "Print", "Drucken", "Imprimer", "Imprimir", "Imprimir",
            ],
            Self::PrintPrinter => [
                "Stampante",
                "Printer",
                "Drucker",
                "Imprimante",
                "Impresora",
                "Impressora",
            ],
            Self::PrintCopies => ["Copie", "Copies", "Kopien", "Copies", "Copias", "Cópias"],
            Self::PrintRange => [
                "Pagine (vuoto = tutte)",
                "Pages (empty = all)",
                "Seiten (leer = alle)",
                "Pages (vide = toutes)",
                "Páginas (vacío = todas)",
                "Páginas (vazio = todas)",
            ],
            Self::PrintTwoSided => [
                "Fronte e retro",
                "Two-sided",
                "Beidseitig",
                "Recto verso",
                "Doble cara",
                "Frente e verso",
            ],
            Self::PrintLandscape => [
                "Orizzontale",
                "Landscape",
                "Querformat",
                "Paysage",
                "Horizontal",
                "Horizontal",
            ],
            Self::PrintNoPrinters => [
                "Nessuna stampante configurata: aggiungila in Impostazioni di Sistema",
                "No printer is set up: add one in System Settings",
                "Kein Drucker eingerichtet: in den Systemeinstellungen hinzufügen",
                "Aucune imprimante configurée : ajoutez-en une dans Réglages Système",
                "No hay ninguna impresora configurada: añade una en Ajustes del Sistema",
                "Nenhuma impressora configurada: adicione uma nas Definições do Sistema",
            ],
            Self::DropToOpen => [
                "Rilascia per aprire",
                "Drop to open",
                "Zum Öffnen loslassen",
                "Relâchez pour ouvrir",
                "Suelta para abrir",
                "Largue para abrir",
            ],
            Self::OpenTitle => [
                "Apri un documento",
                "Open a document",
                "Dokument öffnen",
                "Ouvrir un document",
                "Abrir un documento",
                "Abrir um documento",
            ],
            Self::OpenDocuments => [
                "Documenti e immagini",
                "Documents and images",
                "Dokumente und Bilder",
                "Documents et images",
                "Documentos e imágenes",
                "Documentos e imagens",
            ],
            Self::OpenAllFiles => [
                "Tutti i file",
                "All files",
                "Alle Dateien",
                "Tous les fichiers",
                "Todos los archivos",
                "Todos os ficheiros",
            ],
            Self::OpenUnavailable => [
                "La scelta del file non è disponibile",
                "Choosing a file is not available",
                "Die Dateiauswahl ist nicht verfügbar",
                "Le choix du fichier n’est pas disponible",
                "La selección de archivos no está disponible",
                "A escolha de ficheiros não está disponível",
            ],
            Self::PrintPaper => ["Carta", "Paper", "Papier", "Papier", "Papel", "Papel"],
            Self::PrintPaperAuto => [
                "Automatica",
                "Automatic",
                "Automatisch",
                "Automatique",
                "Automático",
                "Automático",
            ],
            Self::PrintNetwork => [
                "in rete", "network", "Netzwerk", "réseau", "en red", "em rede",
            ],
            Self::PrintOffline => [
                "non raggiungibile",
                "not reachable",
                "nicht erreichbar",
                "injoignable",
                "no disponible",
                "inacessível",
            ],
            Self::PrintUnavailable => [
                "Il servizio di stampa non è disponibile",
                "The print service is not available",
                "Der Druckdienst ist nicht verfügbar",
                "Le service d’impression n’est pas disponible",
                "El servicio de impresión no está disponible",
                "O serviço de impressão não está disponível",
            ],
            Self::PrintFailed => [
                "Stampa non riuscita",
                "Printing failed",
                "Drucken fehlgeschlagen",
                "Échec de l’impression",
                "No se pudo imprimir",
                "Falha ao imprimir",
            ],
            Self::PrintBadRange => [
                "L’intervallo di pagine non è valido",
                "The page range is not valid",
                "Der Seitenbereich ist ungültig",
                "La plage de pages n’est pas valide",
                "El intervalo de páginas no es válido",
                "O intervalo de páginas não é válido",
            ],
            Self::PrintChoosePrinter => [
                "Scegli una stampante",
                "Choose a printer",
                "Wählen Sie einen Drucker",
                "Choisissez une imprimante",
                "Elige una impresora",
                "Escolha uma impressora",
            ],
            Self::PrintSent => [
                "Inviato alla stampante",
                "Sent to the printer",
                "An den Drucker gesendet",
                "Envoyé à l’imprimante",
                "Enviado a la impresora",
                "Enviado para a impressora",
            ],
            Self::CannotPrintThis => [
                "Questo file non si può ancora stampare",
                "This file cannot be printed yet",
                "Diese Datei kann noch nicht gedruckt werden",
                "Ce fichier ne peut pas encore être imprimé",
                "Este archivo todavía no se puede imprimir",
                "Este ficheiro ainda não pode ser impresso",
            ],
        }
    }
}
