// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Human Interfaces
// Copyright (C) 2026 Alessandro Ceccarelli

//! Localized labels of the Launcher clipboard-history flyout.

use super::Locale;

/// Stable message identifiers of the clipboard-history flyout.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ClipboardHistoryText {
    Title,
    Empty,
    TurnedOff,
    TurnOn,
    /// Title of the Privacy settings row.
    SettingTitle,
    /// Description of the Privacy settings row.
    SettingDescription,
}

impl ClipboardHistoryText {
    /// Resolves the label for `locale`; UK English shares US English wording.
    pub const fn resolve(self, locale: Locale) -> &'static str {
        let t: [&'static str; 6] = match locale {
            Locale::Italian => [
                "Cronologia appunti",
                "Nulla da mostrare. Copia del testo e comparirà qui.",
                "La cronologia è disattivata. Resta solo in memoria e non viene salvata su disco.",
                "Attiva la cronologia",
                "Cronologia degli appunti",
                "Conserva il testo copiato solo in memoria, mai su disco. Win+V la mostra.",
            ],
            Locale::EnglishUnitedStates | Locale::EnglishUnitedKingdom => [
                "Clipboard history",
                "Nothing to show. Copy some text and it will appear here.",
                "History is off. It stays in memory only and is never written to disk.",
                "Turn on history",
                "Clipboard history",
                "Keeps copied text in memory only, never on disk. Win+V shows it.",
            ],
            Locale::German => [
                "Zwischenablageverlauf",
                "Nichts anzuzeigen. Kopiere Text, dann erscheint er hier.",
                "Der Verlauf ist ausgeschaltet. Er bleibt nur im Speicher und wird nie auf die Festplatte geschrieben.",
                "Verlauf aktivieren",
                "Zwischenablageverlauf",
                "Behält kopierten Text nur im Speicher, nie auf der Festplatte. Win+V zeigt ihn an.",
            ],
            Locale::French => [
                "Historique du presse-papiers",
                "Rien à afficher. Copiez du texte et il apparaîtra ici.",
                "L’historique est désactivé. Il reste en mémoire et n’est jamais écrit sur le disque.",
                "Activer l’historique",
                "Historique du presse-papiers",
                "Garde le texte copié en mémoire uniquement, jamais sur le disque. Win+V l’affiche.",
            ],
            Locale::Spanish => [
                "Historial del portapapeles",
                "Nada que mostrar. Copia texto y aparecerá aquí.",
                "El historial está desactivado. Se queda solo en memoria y nunca se escribe en disco.",
                "Activar el historial",
                "Historial del portapapeles",
                "Guarda el texto copiado solo en memoria, nunca en disco. Win+V lo muestra.",
            ],
            Locale::Portuguese => [
                "Histórico da área de transferência",
                "Nada para mostrar. Copie texto e ele aparecerá aqui.",
                "O histórico está desativado. Fica apenas na memória e nunca é gravado em disco.",
                "Ativar o histórico",
                "Histórico da área de transferência",
                "Guarda o texto copiado apenas na memória, nunca em disco. Win+V mostra-o.",
            ],
            Locale::Dutch => [
                "Klembordgeschiedenis",
                "Niets om te tonen. Kopieer tekst en die verschijnt hier.",
                "De geschiedenis staat uit. Ze blijft alleen in het geheugen en wordt nooit op schijf opgeslagen.",
                "Geschiedenis inschakelen",
                "Klembordgeschiedenis",
                "Bewaart gekopieerde tekst alleen in het geheugen, nooit op schijf. Win+V toont de geschiedenis.",
            ],
            Locale::Polish => [
                "Historia schowka",
                "Brak elementów. Skopiuj tekst, a pojawi się tutaj.",
                "Historia jest wyłączona. Pozostaje tylko w pamięci i nigdy nie jest zapisywana na dysku.",
                "Włącz historię",
                "Historia schowka",
                "Przechowuje skopiowany tekst tylko w pamięci, nigdy na dysku. Win+V ją pokazuje.",
            ],
            Locale::Russian => [
                "Журнал буфера обмена",
                "Пока пусто. Скопируйте текст, и он появится здесь.",
                "Журнал выключен. Он хранится только в памяти и никогда не записывается на диск.",
                "Включить журнал",
                "Журнал буфера обмена",
                "Хранит скопированный текст только в памяти, никогда на диске. Win+V показывает его.",
            ],
            Locale::Japanese => [
                "クリップボードの履歴",
                "表示する項目がありません。テキストをコピーするとここに表示されます。",
                "履歴はオフです。メモリ内にのみ保持され、ディスクには書き込まれません。",
                "履歴をオンにする",
                "クリップボードの履歴",
                "コピーしたテキストはメモリ内にのみ保持し、ディスクには保存しません。Win+V で表示します。",
            ],
            Locale::ChineseSimplified => [
                "剪贴板历史记录",
                "没有可显示的内容。复制文本后会出现在这里。",
                "历史记录已关闭。它仅保留在内存中，绝不会写入磁盘。",
                "开启历史记录",
                "剪贴板历史记录",
                "复制的文本仅保留在内存中，绝不写入磁盘。按 Win+V 查看。",
            ],
        };
        t[self as usize]
    }
}
