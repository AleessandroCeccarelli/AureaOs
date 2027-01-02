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
}

impl ConspectusText {
    /// Every identifier, for catalog completeness checks.
    pub const ALL: [Self; 18] = [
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
                "Apri un file per leggerlo",
                "Open a file to read it",
                "Öffnen Sie eine Datei, um sie zu lesen",
                "Ouvrez un fichier pour le lire",
                "Abre un archivo para leerlo",
                "Abra um ficheiro para o ler",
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
        }
    }
}
