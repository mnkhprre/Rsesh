//! Localization bundle loader for `jseshLabels` (`.properties` files).
//!
//! Mirrors Java's `ResourceBundle` fallback resolution for
//! `resources/jsesh/labels/labels*.properties` without runtime filesystem
//! dependencies.

use std::collections::BTreeMap;

const LABELS_EN: &str = include_str!("../resources/jsesh/labels/labels.properties");
const LABELS_AR: &str = include_str!("../resources/jsesh/labels/labels_ar.properties");
const LABELS_ES: &str = include_str!("../resources/jsesh/labels/labels_es.properties");
const LABELS_FR: &str = include_str!("../resources/jsesh/labels/labels_fr.properties");
const LABELS_IT: &str = include_str!("../resources/jsesh/labels/labels_it.properties");
const LABELS_PT: &str = include_str!("../resources/jsesh/labels/labels_pt.properties");
const LABELS_SV: &str = include_str!("../resources/jsesh/labels/labels_sv.properties");

const SUPPORTED_LOCALES: &[&str] = &["en", "fr", "it", "ar", "es", "pt", "sv"];

/// Resolved localization dictionary for a requested locale, backed by English defaults.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LabelsBundle {
    requested_locale: String,
    resolved_locale: String,
    entries: BTreeMap<String, String>,
}

impl LabelsBundle {
    /// Returns all bundled locale codes (`en`, `fr`, `it`, `ar`, `es`, `pt`, `sv`).
    pub fn supported_locales() -> &'static [&'static str] {
        SUPPORTED_LOCALES
    }

    /// Loads the default English labels bundle (`labels.properties`).
    pub fn default_english() -> Self {
        Self::for_locale("en")
    }

    /// Loads labels for `locale`, resolving BCP-47 / POSIX tags (`fr-FR`, `fr_FR.UTF-8`, `ar`)
    /// with fallback to English (`labels.properties`) for missing keys or unsupported locales.
    pub fn for_locale(locale: &str) -> Self {
        let mut entries = BTreeMap::new();
        for (k, v) in chrome_defaults("en") {
            entries.insert((*k).to_string(), (*v).to_string());
        }
        for (k, v) in parse_properties(LABELS_EN) {
            entries.insert(k, v);
        }
        let mut resolved = "en".to_string();

        for candidate in locale_candidates(locale) {
            if candidate == "en" {
                break;
            }
            if let Some(raw) = bundled_properties(&candidate) {
                for (k, v) in chrome_defaults(&candidate) {
                    entries.insert((*k).to_string(), (*v).to_string());
                }
                for (k, v) in parse_properties(raw) {
                    entries.insert(k, v);
                }
                resolved = candidate;
                break;
            }
        }

        Self {
            requested_locale: locale.trim().to_string(),
            resolved_locale: resolved,
            entries,
        }
    }

    pub fn requested_locale(&self) -> &str {
        &self.requested_locale
    }

    pub fn resolved_locale(&self) -> &str {
        &self.resolved_locale
    }

    pub fn get(&self, key: &str) -> Option<&str> {
        self.entries.get(key).map(String::as_str)
    }

    pub fn get_or<'a>(&'a self, key: &str, fallback: &'a str) -> &'a str {
        self.get(key).unwrap_or(fallback)
    }

    pub fn format(&self, key: &str, args: &[&str]) -> Option<String> {
        self.get(key)
            .map(|pattern| format_message(pattern, args))
    }

    pub fn format_or(&self, key: &str, fallback: &str, args: &[&str]) -> String {
        let pattern = self.get_or(key, fallback);
        format_message(pattern, args)
    }

    pub fn entries(&self) -> &BTreeMap<String, String> {
        &self.entries
    }

    pub fn into_entries(self) -> BTreeMap<String, String> {
        self.entries
    }
}

fn bundled_properties(lang: &str) -> Option<&'static str> {
    match lang {
        "ar" => Some(LABELS_AR),
        "es" => Some(LABELS_ES),
        "fr" => Some(LABELS_FR),
        "it" => Some(LABELS_IT),
        "pt" => Some(LABELS_PT),
        "sv" => Some(LABELS_SV),
        _ => None,
    }
}

fn chrome_defaults(lang: &str) -> &'static [(&'static str, &'static str)] {
    match lang {
        "fr" => &[
            ("chrome.menu.file", "Fichier"),
            ("chrome.menu.edit", "Édition"),
            ("chrome.menu.view", "Affichage"),
            ("chrome.menu.window", "Fenêtre"),
            ("chrome.menu.help", "Aide"),
            ("chrome.file.new", "Nouveau"),
            ("chrome.file.open", "Ouvrir…"),
            ("chrome.file.openRecent", "Ouvrir récent"),
            ("chrome.file.noRecentFiles", "Aucun fichier récent"),
            ("chrome.file.clearRecentFiles", "Effacer les fichiers récents"),
            ("chrome.file.importPdfRtf", "Importer PDF / RTF…"),
            ("chrome.file.close", "Fermer"),
            ("chrome.file.save", "Enregistrer"),
            ("chrome.file.saveAs", "Enregistrer sous…"),
            ("chrome.file.exit", "Quitter"),
            ("chrome.edit.paste", "Coller"),
            ("chrome.edit.pastePlainText", "Coller en texte brut"),
            ("chrome.edit.delete", "Supprimer"),
            ("chrome.edit.selectCurrentLine", "Sélectionner la ligne courante"),
            ("chrome.edit.selectCurrentPage", "Sélectionner la page courante"),
            ("chrome.edit.deselectAll", "Tout désélectionner"),
            ("chrome.view.mdcPanels", "Panneaux MdC / Modèle"),
            ("chrome.view.wrapLines", "Adapter à la largeur de la fenêtre"),
            ("chrome.view.arrowsVisual", "Direction visuelle"),
            ("chrome.view.arrowsLtr", "Logique gauche à droite"),
            ("chrome.view.arrowsRtl", "Logique droite à gauche"),
            ("chrome.insert.choosePossibility", "Choisir une possibilité…"),
            ("chrome.insert.points", "Points"),
            ("chrome.format.justify", "Justifier"),
            ("chrome.window.new", "Nouvelle fenêtre"),
            ("chrome.window.signInfoEditor", "Éditeur d'informations des signes…"),
            ("chrome.help.about", "À propos de JSesh"),
            ("chrome.banner.menusReorganized", "Les menus ont été réorganisés — Aide ▸ Où est passé mon menu ?"),
        ],
        "it" => &[
            ("chrome.menu.file", "File"),
            ("chrome.menu.edit", "Modifica"),
            ("chrome.menu.view", "Visualizza"),
            ("chrome.menu.window", "Finestra"),
            ("chrome.menu.help", "Aiuto"),
            ("chrome.file.new", "Nuovo"),
            ("chrome.file.open", "Apri…"),
            ("chrome.file.openRecent", "Apri recenti"),
            ("chrome.file.noRecentFiles", "Nessun file recente"),
            ("chrome.file.clearRecentFiles", "Cancella file recenti"),
            ("chrome.file.close", "Chiudi"),
            ("chrome.file.save", "Salva"),
            ("chrome.file.saveAs", "Salva con nome…"),
            ("chrome.file.exit", "Esci"),
            ("chrome.edit.paste", "Incolla"),
            ("chrome.edit.delete", "Elimina"),
            ("chrome.insert.points", "Punti"),
            ("chrome.window.new", "Nuova finestra"),
            ("chrome.help.about", "Informazioni su JSesh"),
        ],
        "es" => &[
            ("chrome.menu.file", "Archivo"),
            ("chrome.menu.edit", "Edición"),
            ("chrome.menu.view", "Ver"),
            ("chrome.menu.window", "Ventana"),
            ("chrome.menu.help", "Ayuda"),
            ("chrome.file.new", "Nuevo"),
            ("chrome.file.open", "Abrir…"),
            ("chrome.file.openRecent", "Abrir reciente"),
            ("chrome.file.noRecentFiles", "No hay archivos recientes"),
            ("chrome.file.clearRecentFiles", "Limpiar archivos recientes"),
            ("chrome.file.close", "Cerrar"),
            ("chrome.file.save", "Guardar"),
            ("chrome.file.saveAs", "Guardar como…"),
            ("chrome.file.exit", "Salir"),
            ("chrome.edit.paste", "Pegar"),
            ("chrome.edit.delete", "Eliminar"),
            ("chrome.insert.points", "Puntos"),
            ("chrome.window.new", "Nueva ventana"),
            ("chrome.help.about", "Acerca de JSesh"),
        ],
        "pt" => &[
            ("chrome.menu.file", "Arquivo"),
            ("chrome.menu.edit", "Editar"),
            ("chrome.menu.view", "Exibir"),
            ("chrome.menu.window", "Janela"),
            ("chrome.menu.help", "Ajuda"),
            ("chrome.file.new", "Novo"),
            ("chrome.file.open", "Abrir…"),
            ("chrome.file.openRecent", "Abrir recente"),
            ("chrome.file.noRecentFiles", "Nenhum arquivo recente"),
            ("chrome.file.clearRecentFiles", "Limpar arquivos recentes"),
            ("chrome.file.close", "Fechar"),
            ("chrome.file.save", "Salvar"),
            ("chrome.file.saveAs", "Salvar como…"),
            ("chrome.file.exit", "Sair"),
            ("chrome.edit.paste", "Colar"),
            ("chrome.edit.delete", "Excluir"),
            ("chrome.insert.points", "Pontos"),
            ("chrome.window.new", "Nova janela"),
            ("chrome.help.about", "Sobre o JSesh"),
        ],
        "sv" => &[
            ("chrome.menu.file", "Arkiv"),
            ("chrome.menu.edit", "Redigera"),
            ("chrome.menu.view", "Visa"),
            ("chrome.menu.window", "Fönster"),
            ("chrome.menu.help", "Hjälp"),
            ("chrome.file.new", "Ny"),
            ("chrome.file.open", "Öppna…"),
            ("chrome.file.openRecent", "Öppna senaste"),
            ("chrome.file.noRecentFiles", "Inga senaste filer"),
            ("chrome.file.clearRecentFiles", "Rensa senaste filer"),
            ("chrome.file.close", "Stäng"),
            ("chrome.file.save", "Spara"),
            ("chrome.file.saveAs", "Spara som…"),
            ("chrome.file.exit", "Avsluta"),
            ("chrome.edit.paste", "Klistra in"),
            ("chrome.edit.delete", "Ta bort"),
            ("chrome.insert.points", "Punkter"),
            ("chrome.window.new", "Nytt fönster"),
            ("chrome.help.about", "Om JSesh"),
        ],
        "ar" => &[
            ("chrome.menu.file", "ملف"),
            ("chrome.menu.edit", "تحرير"),
            ("chrome.menu.view", "عرض"),
            ("chrome.menu.window", "نافذة"),
            ("chrome.menu.help", "مساعدة"),
            ("chrome.file.new", "جديد"),
            ("chrome.file.open", "فتح…"),
            ("chrome.file.openRecent", "المفتوحة مؤخرًا"),
            ("chrome.file.noRecentFiles", "لا توجد ملفات حديثة"),
            ("chrome.file.clearRecentFiles", "مسح الملفات الحديثة"),
            ("chrome.file.close", "إغلاق"),
            ("chrome.file.save", "حفظ"),
            ("chrome.file.saveAs", "حفظ باسم…"),
            ("chrome.file.exit", "خروج"),
            ("chrome.edit.paste", "لصق"),
            ("chrome.edit.delete", "حذف"),
            ("chrome.insert.points", "نقاط"),
            ("chrome.window.new", "نافذة جديدة"),
            ("chrome.help.about", "حول JSesh"),
        ],
        _ => &[
            ("chrome.menu.file", "File"),
            ("chrome.menu.edit", "Edit"),
            ("chrome.menu.view", "View"),
            ("chrome.menu.window", "Window"),
            ("chrome.menu.help", "Help"),
            ("chrome.file.new", "New"),
            ("chrome.file.open", "Open…"),
            ("chrome.file.openRecent", "Open Recent"),
            ("chrome.file.noRecentFiles", "No Recent Files"),
            ("chrome.file.clearRecentFiles", "Clear Recent Files"),
            ("chrome.file.importPdfRtf", "Import PDF / RTF…"),
            ("chrome.file.close", "Close"),
            ("chrome.file.save", "Save"),
            ("chrome.file.saveAs", "Save As…"),
            ("chrome.file.exit", "Exit"),
            ("chrome.edit.paste", "Paste"),
            ("chrome.edit.pastePlainText", "Paste as Plain Text"),
            ("chrome.edit.delete", "Delete"),
            ("chrome.edit.selectCurrentLine", "Select Current Line"),
            ("chrome.edit.selectCurrentPage", "Select Current Page"),
            ("chrome.edit.deselectAll", "Deselect All"),
            ("chrome.view.mdcPanels", "MdC / Model Panels"),
            ("chrome.view.wrapLines", "Wrap to Window Width"),
            ("chrome.view.arrowsVisual", "Visual Direction"),
            ("chrome.view.arrowsLtr", "Logical Left-to-Right"),
            ("chrome.view.arrowsRtl", "Logical Right-to-Left"),
            ("chrome.insert.choosePossibility", "Choose Possibility…"),
            ("chrome.insert.points", "Points"),
            ("chrome.format.justify", "Justify"),
            ("chrome.window.new", "New Window"),
            ("chrome.window.signInfoEditor", "Sign Information Editor…"),
            ("chrome.help.about", "About JSesh"),
            ("chrome.banner.menusReorganized", "Menus have been reorganised — Help ▸ Where did my menu go?"),
        ],
    }
}

/// Normalizes a locale tag (`fr-CA`, `fr_FR.UTF-8`, `ar@latin`) into fallback candidates.
pub fn locale_candidates(locale: &str) -> Vec<String> {
    let trimmed = locale.trim();
    if trimmed.is_empty() {
        return Vec::new();
    }
    let without_encoding = trimmed.split('.').next().unwrap_or(trimmed);
    let without_modifier = without_encoding.split('@').next().unwrap_or(without_encoding);
    let parts: Vec<String> = without_modifier
        .split(['-', '_'])
        .map(|part| part.trim().to_ascii_lowercase())
        .filter(|part| !part.is_empty())
        .collect();
    if parts.is_empty() {
        return Vec::new();
    }
    let mut out = Vec::new();
    if parts.len() >= 2 {
        out.push(format!("{}_{}", parts[0], parts[1]));
    }
    out.push(parts[0].clone());
    out
}

/// Formats a `MessageFormat`-style template (`{0}`, `{1}`, `''` -> `'`).
pub fn format_message(pattern: &str, args: &[&str]) -> String {
    let unescaped = pattern.replace("''", "'");
    let mut out = String::with_capacity(unescaped.len());
    let chars: Vec<char> = unescaped.chars().collect();
    let mut i = 0;
    while i < chars.len() {
        if chars[i] == '{' {
            let mut j = i + 1;
            while j < chars.len() && chars[j].is_ascii_digit() {
                j += 1;
            }
            if j > i + 1 && j < chars.len() && chars[j] == '}' {
                let idx_str: String = chars[i + 1..j].iter().collect();
                if let Ok(idx) = idx_str.parse::<usize>() {
                    if let Some(arg) = args.get(idx) {
                        out.push_str(arg);
                        i = j + 1;
                        continue;
                    }
                }
            }
        }
        out.push(chars[i]);
        i += 1;
    }
    out
}

/// Parses Java `.properties` content (comments, line continuations, `=`/`:`/space separators, `\uXXXX`).
pub fn parse_properties(input: &str) -> BTreeMap<String, String> {
    let mut map = BTreeMap::new();
    let logical_lines = collect_logical_lines(input);
    for line in logical_lines {
        if let Some((key, value)) = split_property_line(&line) {
            if !key.is_empty() {
                map.insert(key, value);
            }
        }
    }
    map
}

fn collect_logical_lines(input: &str) -> Vec<String> {
    let mut result = Vec::new();
    let mut current = String::new();
    let mut continuing = false;

    for raw_line in input.lines() {
        let line = raw_line.strip_suffix('\r').unwrap_or(raw_line);
        if continuing {
            let trimmed = line.trim_start_matches([' ', '\t', '\x0c']);
            current.push_str(trimmed);
            if ends_with_continuation(trimmed) {
                current.pop();
            } else {
                continuing = false;
                result.push(std::mem::take(&mut current));
            }
            continue;
        }

        let trimmed = line.trim_start_matches([' ', '\t', '\x0c']);
        if trimmed.is_empty() || trimmed.starts_with('#') || trimmed.starts_with('!') {
            continue;
        }
        if ends_with_continuation(trimmed) {
            current.push_str(&trimmed[..trimmed.len() - 1]);
            continuing = true;
        } else {
            result.push(trimmed.to_string());
        }
    }

    if continuing && !current.is_empty() {
        result.push(current);
    }
    result
}

fn ends_with_continuation(line: &str) -> bool {
    let trailing_backslashes = line.chars().rev().take_while(|&c| c == '\\').count();
    trailing_backslashes % 2 == 1
}

fn split_property_line(line: &str) -> Option<(String, String)> {
    let chars: Vec<char> = line.chars().collect();
    let len = chars.len();
    let mut i = 0;

    while i < len {
        let ch = chars[i];
        if ch == '\\' {
            i += 2;
            continue;
        }
        if ch == '=' || ch == ':' || ch == ' ' || ch == '\t' || ch == '\x0c' {
            break;
        }
        i += 1;
    }

    let raw_key: String = chars[..i.min(len)].iter().collect();
    let key = unescape_property_text(&raw_key);

    while i < len && matches!(chars[i], ' ' | '\t' | '\x0c') {
        i += 1;
    }
    if i < len && (chars[i] == '=' || chars[i] == ':') {
        i += 1;
        while i < len && matches!(chars[i], ' ' | '\t' | '\x0c') {
            i += 1;
        }
    }

    let raw_val: String = chars[i.min(len)..].iter().collect();
    let value = unescape_property_text(&raw_val);
    Some((key, value))
}

fn unescape_property_text(input: &str) -> String {
    let chars: Vec<char> = input.chars().collect();
    let mut out = String::with_capacity(input.len());
    let mut i = 0;
    while i < chars.len() {
        if chars[i] != '\\' {
            out.push(chars[i]);
            i += 1;
            continue;
        }
        if i + 1 >= chars.len() {
            break;
        }
        match chars[i + 1] {
            't' => {
                out.push('\t');
                i += 2;
            }
            'n' => {
                out.push('\n');
                i += 2;
            }
            'r' => {
                out.push('\r');
                i += 2;
            }
            'f' => {
                out.push('\x0c');
                i += 2;
            }
            'u' => {
                if i + 6 <= chars.len() {
                    let hex: String = chars[i + 2..i + 6].iter().collect();
                    if let Ok(code) = u16::from_str_radix(&hex, 16) {
                        if (0xD800..=0xDBFF).contains(&code)
                            && i + 12 <= chars.len()
                            && chars[i + 6] == '\\'
                            && chars[i + 7] == 'u'
                        {
                            let low_hex: String = chars[i + 8..i + 12].iter().collect();
                            if let Ok(low) = u16::from_str_radix(&low_hex, 16) {
                                if (0xDC00..=0xDFFF).contains(&low) {
                                    let combined = 0x10000
                                        + (((code as u32 - 0xD800) << 10)
                                            | (low as u32 - 0xDC00));
                                    if let Some(ch) = char::from_u32(combined) {
                                        out.push(ch);
                                        i += 12;
                                        continue;
                                    }
                                }
                            }
                        }
                        if let Some(ch) = char::from_u32(code as u32) {
                            out.push(ch);
                            i += 6;
                            continue;
                        }
                    }
                }
                out.push('u');
                i += 2;
            }
            other => {
                out.push(other);
                i += 2;
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_java_properties_escapes_and_continuations() {
        let sample = r#"
# comment line
! another comment
plain.key=Hello World
colon.key : Value\: with colon
escaped.unicode=Pr\u00e9f\u00e9rences
escaped.bang=Error\!\!\!
continued.key=First line \
    second line
"#;
        let parsed = parse_properties(sample);
        assert_eq!(parsed.get("plain.key").map(String::as_str), Some("Hello World"));
        assert_eq!(
            parsed.get("colon.key").map(String::as_str),
            Some("Value: with colon")
        );
        assert_eq!(
            parsed.get("escaped.unicode").map(String::as_str),
            Some("Préférences")
        );
        assert_eq!(parsed.get("escaped.bang").map(String::as_str), Some("Error!!!"));
        assert_eq!(
            parsed.get("continued.key").map(String::as_str),
            Some("First line second line")
        );
    }

    #[test]
    fn resolves_locales_with_english_fallback() {
        let en = LabelsBundle::default_english();
        assert_eq!(en.resolved_locale(), "en");
        assert_eq!(en.get("appPreferencesDialog.text"), Some("Preferences"));
        assert_eq!(en.get("ErrorMessageDisplayer.error"), Some("Error!!!"));

        let fr = LabelsBundle::for_locale("fr-CA");
        assert_eq!(fr.resolved_locale(), "fr");
        assert_eq!(fr.get("appPreferencesDialog.text"), Some("Préférences"));
        assert_eq!(fr.get("generic.cancel.text"), Some("Annuler"));
        // Keys missing from a locale bundle cleanly inherit from default English.
        assert_eq!(
            fr.get("clipboardFormat.plaintext.unicode17"),
            Some("Hiéroglyphes Unicode 17, avec caractères de contrôle de format")
        );

        let ar = LabelsBundle::for_locale("ar_EG.UTF-8");
        assert_eq!(ar.resolved_locale(), "ar");
        assert_eq!(ar.get("generic.cancel.text"), Some("إلغاء"));
        assert_eq!(
            ar.get("documentSettings.title"),
            en.get("documentSettings.title")
        );

        let fallback = LabelsBundle::for_locale("de");
        assert_eq!(fallback.resolved_locale(), "en");
        assert_eq!(
            fallback.get("appPreferencesDialog.text"),
            Some("Preferences")
        );
    }

    #[test]
    fn formats_message_placeholders_and_doubled_apostrophes() {
        let en = LabelsBundle::default_english();
        assert_eq!(
            en.format("embeddedSigns.remove.unused", &["US1"]).as_deref(),
            Some("Remove US1? The text doesn't use it.")
        );

        let fr = LabelsBundle::for_locale("fr");
        assert_eq!(
            fr.format("exportAsPdf.error", &["boom"]).as_deref(),
            Some("Erreur lors de l'exportation en pdf boom")
        );
    }
}
