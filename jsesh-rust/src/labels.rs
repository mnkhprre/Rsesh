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
            ("chrome.insert.choosePossibility", "Choisir une possibilité…"),
            ("chrome.insert.points", "Points"),
            ("chrome.cartouche.startStart", "Début / Début (<1-…-1>)"),
            ("chrome.cartouche.endStart", "Fin / Début (<2-…-1>)"),
            ("chrome.cartouche.openStart", "Ouvert / Début (<0-…-1>)"),
            ("chrome.cartouche.startOpen", "Début / Ouvert (<1-…-0>)"),
            ("chrome.cartouche.endOpen", "Fin / Ouvert (<2-…-0>)"),
            ("chrome.cartouche.openEnd", "Ouvert / Fin (<0-…-2>)"),
            ("chrome.cartouche.reversedSerekh", "Serekh inversé (<s2-…-s1>)"),
            ("chrome.philology.arrowRight", "Flèche droite (PF1)"),
            ("chrome.philology.arrowLeft", "Flèche gauche (PF2)"),
            ("chrome.philology.arrowUp", "Flèche haut (PF3)"),
            ("chrome.philology.arrowDown", "Flèche bas (PF4)"),
            ("chrome.philology.arrowBidirectional", "Flèche bidirectionnelle (PF5)"),
            ("chrome.format.justify", "Justifier"),
            ("chrome.window.new", "Nouvelle fenêtre"),
            ("chrome.window.signInfoEditor", "Éditeur d'informations des signes…"),
            ("chrome.help.about", "À propos de Rsesh"),
            ("chrome.banner.menusReorganized", "Les menus ont été réorganisés — Aide ▸ Où est passé mon menu ?"),
            ("chrome.about.version", "Version {0} · Rust + Tauri"),
            ("chrome.about.description", "Un éditeur de textes hiéroglyphiques utilisant l'encodage Manuel de Codage."),
            ("chrome.about.subtitle", "Portage non officiel de JSesh en Rust"),
            ("chrome.about.unofficial", "Rsesh n'est ni développé, ni approuvé, ni soutenu par les auteurs de JSesh. Signalez ses problèmes sur sa page GitHub, et non au projet JSesh."),
            ("chrome.about.credits", "Rsesh est fondé sur JSesh, principalement développé par Serge Rosmorduc. La plupart des polices de hiéroglyphes ont été dessinées par Serge J.-P. Thomas."),
            ("chrome.about.license", "Le code source de JSesh est distribué sous licence CeCILL-C."),
            ("chrome.about.website", "Site web de JSesh"),
            ("chrome.about.repository", "Rsesh sur GitHub"),
            ("chrome.glossary.key", "Clé"),
            ("chrome.glossary.mdc", "MdC"),
            ("chrome.glossary.empty", "Le glossaire est vide."),
            ("chrome.glossary.validationError", "Saisissez une clé contenant des lettres ou chiffres et un texte MdC."),
            ("chrome.glossary.addError", "Impossible d'ajouter l'entrée au glossaire : {0}"),
            ("chrome.glossary.removeError", "Impossible de supprimer l'entrée du glossaire : {0}"),
            ("chrome.export.pngImage", "Image PNG"),
            ("chrome.export.jpegImage", "Image JPEG"),
            ("chrome.export.unicodeText", "Texte Unicode"),
            ("chrome.export.selectionOnly", "Exporter uniquement la sélection WYSIWYG courante"),
            ("chrome.export.title", "Titre"),
            ("chrome.export.author", "Auteur"),
            ("chrome.export.keywords", "Mots-clés"),
            ("chrome.export.pageFormat", "Format de page"),
            ("chrome.export.quadratHeightPt", "Hauteur de cadrat (pt)"),
            ("chrome.export.quadratHeightPx", "Hauteur de cadrat (px)"),
            ("chrome.export.scale", "Échelle"),
            ("chrome.export.paginatedPdf", "PDF paginé"),
            ("chrome.export.showPageNumbers", "Afficher les numéros de page"),
            ("chrome.export.encapsulatedPdf", "PDF encapsulé (page unique, bornes du contenu)"),
            ("chrome.export.paginatedNote", "Les documents paginés utilisent leurs propres dimensions de page."),
            ("chrome.export.rtfGrouping", "Groupement des images RTF"),
            ("chrome.export.rtfOneLarge", "Une grande image"),
            ("chrome.export.rtfGrouped", "Cadrats groupés"),
            ("chrome.export.rtfPerCadrat", "Une image par cadrat"),
            ("chrome.export.rtfRespectLayout", "Respecter la disposition du texte (image unique pour droite-à-gauche / colonnes)"),
            ("chrome.export.whiteBackground", "Inclure un fond blanc"),
            ("chrome.export.transparentBackground", "Fond transparent"),
            ("chrome.export.unicodeControls", "Inclure les contrôles de format Unicode 17 (UAX #57)"),
            ("chrome.export.unicodeApproximations", "Équivalents Unicode approximatifs"),
            ("chrome.export.unicodeRtl", "Ordre de droite à gauche"),
            ("chrome.export.nativeNote", "L'exportateur natif Rust génère directement PDF, RTF, SVG, EPS, EMF, WMF, MacPict, PNG, HTML et Unicode 17."),
            ("chrome.export.copyUnicode", "Copier Unicode"),
            ("chrome.export.exporting", "Exportation…"),
            ("chrome.export.errMissingModifier", "nom de modificateur manquant dans « {0} »"),
            ("chrome.export.errInvalidAttr", "nom d'attribut invalide « {0} » (lettres minuscules, chiffres et « - » uniquement ; utilisez nom=attribut)"),
            ("chrome.export.errReservedAttr", "nom d'attribut réservé « {0} »"),
            ("chrome.export.errDuplicateModifier", "le modificateur « {0} » est indiqué deux fois"),
            ("chrome.export.errAttrCollision", "les modificateurs « {0} » et « {1} » donnent tous deux l'attribut « {2} »"),
            ("chrome.export.errModifierList", "Liste de modificateurs SVG invalide : {0}"),
            ("chrome.prefs.exportNote", "Valeurs par défaut utilisées par Fichier ▸ Exporter… (PDF, RTF, SVG, PNG, JPEG, Unicode)."),
            ("chrome.prefs.graphicDefault", "Par défaut du système"),
            ("chrome.prefs.rtfPngOnlyNote", "L'export RTF intègre actuellement uniquement des images PNG."),
            ("chrome.prefs.rtfLayoutNote", "Lorsque cette option est activée, les documents droite-à-gauche et en colonnes s'exportent comme une image unique en RTF."),
            ("chrome.prefs.quickPdfPlaceholder", "Demander lors de la première exportation rapide en PDF"),
            ("chrome.prefs.clipboardNote", "Choisissez le format texte brut par défaut pour Copier et Exporter."),
            ("chrome.prefs.notSupportedYet", "(pas encore pris en charge)"),
            ("chrome.prefs.glyphFolderPlaceholder", "Utiliser les glyphes intégrés"),
            ("chrome.prefs.baseFontSizePt", "Taille de police alphabétique (pt)"),
            ("chrome.prefs.translitFontSizePt", "Taille de police de translittération (pt)"),
            ("chrome.prefs.yodLabel", "Yod égyptologique"),
            ("chrome.prefs.localeNote", "S'applique immédiatement avec les traductions intégrées de JSesh ; l'allemand (de) et les chaînes non traduites retombent sur l'anglais."),
            ("chrome.prefs.initialDirection", "Direction logique initiale"),
            ("chrome.prefs.initialOrientation", "Orientation logique initiale"),
            ("chrome.prefs.errGlyphFolderWeb", "Choisissez un dossier de glyphes depuis l'application de bureau."),
            ("chrome.prefs.errGlyphFolderPick", "Impossible de sélectionner le dossier des glyphes."),
            ("chrome.prefs.errQuickPdfWeb", "Choisissez un dossier PDF rapide depuis l'application de bureau."),
            ("chrome.prefs.errQuickPdfPick", "Impossible de sélectionner le dossier PDF rapide."),
            ("chrome.prefs.errPositiveSizes", "Les tailles de police et hauteurs d'export doivent être des nombres positifs."),
            ("chrome.prefs.errUiScale", "Choisissez une taille d'interface prise en charge."),
            ("chrome.choice.insertionTitle", "Choix de placement d'insertion"),
            ("chrome.choice.possibilitiesTitle", "Possibilités de signes"),
            ("chrome.choice.compassAndEnlarge", "Direction et agrandissement d'insertion"),
            ("chrome.choice.compassDir", "Direction d'insertion"),
            ("chrome.choice.dir.ts", "Haut-Début (7)"),
            ("chrome.choice.dir.t", "Haut (8)"),
            ("chrome.choice.dir.te", "Haut-Fin (9)"),
            ("chrome.choice.dir.s", "Début (4)"),
            ("chrome.choice.dir.c", "Centre (5)"),
            ("chrome.choice.dir.e", "Fin (6)"),
            ("chrome.choice.dir.bs", "Bas-Début (1)"),
            ("chrome.choice.dir.b", "Bas (2)"),
            ("chrome.choice.dir.be", "Bas-Fin (3)"),
            ("chrome.choice.enlargeWidthTitle", "Agrandissement horizontal (Alt+Gauche / Alt+Droite)"),
            ("chrome.choice.enlargeHeightTitle", "Agrandissement vertical (Alt+Bas / Alt+Haut)"),
            ("chrome.choice.decWidth", "Réduire l'agrandissement en largeur"),
            ("chrome.choice.incWidth", "Augmenter l'agrandissement en largeur"),
            ("chrome.choice.decHeight", "Réduire l'agrandissement en hauteur"),
            ("chrome.choice.incHeight", "Augmenter l'agrandissement en hauteur"),
            ("chrome.groupEditor.add", "+ Ajouter"),
            ("chrome.groupEditor.prev", "Préc."),
            ("chrome.groupEditor.next", "Suiv."),
            ("chrome.groupEditor.reset", "Réinitialiser"),
            ("chrome.groupEditor.sync", "Synchro"),
            ("chrome.groupEditor.toolGroupLabel", "Mode d'outil de l'éditeur de groupe"),
            ("chrome.groupEditor.move", "Déplacer"),
            ("chrome.groupEditor.resize", "Redimensionner"),
            ("chrome.groupEditor.rotate", "Pivoter"),
            ("chrome.groupEditor.hintMove", "Faites glisser les signes sur la grille 0–1000"),
            ("chrome.groupEditor.hintResize", "Faites glisser les poignées carrées pour redimensionner"),
            ("chrome.groupEditor.hintRotate", "Faites glisser le signe ou les cercles pour pivoter"),
            ("chrome.groupEditor.signProperties", "Propriétés du signe n°{0}"),
            ("chrome.groupEditor.code", "Code"),
            ("chrome.groupEditor.scalePercent", "Échelle (%)"),
            ("chrome.groupEditor.redFlag", "Rouge (\\red)"),
            ("chrome.groupEditor.grayFlag", "Gris (\\i)"),
            ("chrome.groupEditor.sendBack", "Arrière"),
            ("chrome.groupEditor.bringForward", "Avant"),
            ("chrome.groupEditor.emptySelection", "Cliquez sur un signe du canevas ou ajoutez-en un pour ajuster ses coordonnées."),
            ("chrome.groupEditor.groupMdc", "MdC du groupe"),
            ("chrome.groupEditor.previewPending", "L'aperçu se met à jour lors de la saisie…"),
            ("chrome.groupEditor.errEmptyMdc", "Saisissez un texte MdC pour le groupe."),
            ("chrome.signEditor.title", "Éditeur d'informations des signes"),
            ("chrome.signEditor.expertMode", "Mode expert"),
            ("chrome.signEditor.userMode", "Mode utilisateur"),
            ("chrome.signEditor.unsaved", "Modifications non enregistrées"),
            ("chrome.signEditor.saved", "Enregistré"),
            ("chrome.signEditor.copySign", "Copier le signe"),
            ("chrome.signEditor.pasteSign", "Coller le signe"),
            ("chrome.signEditor.openExpertFile", "Ouvrir le fichier expert…"),
            ("chrome.signEditor.importXml", "Importer XML…"),
            ("chrome.signEditor.saveExpertFile", "Enregistrer le fichier expert"),
            ("chrome.signEditor.exportXml", "Exporter XML…"),
            ("chrome.signEditor.saveAs", "Enregistrer sous…"),
            ("chrome.signEditor.closeAria", "Fermer l'éditeur d'informations des signes"),
            ("chrome.signEditor.signPalette", "Palette de signes"),
            ("chrome.signEditor.filterPlaceholder", "Filtrer par code ou nom"),
            ("chrome.signEditor.noMatchingSigns", "Aucun signe correspondant"),
            ("chrome.signEditor.code", "Code"),
            ("chrome.signEditor.previousSign", "Signe précédent"),
            ("chrome.signEditor.previous", "Précédent"),
            ("chrome.signEditor.nextSign", "Signe suivant"),
            ("chrome.signEditor.next", "Suivant"),
            ("chrome.signEditor.basicSign", "Signe de base"),
            ("chrome.signEditor.transliteration", "Translittération"),
            ("chrome.signEditor.valuePlaceholder", "Valeur"),
            ("chrome.signEditor.type", "Type"),
            ("chrome.signEditor.use", "Usage"),
            ("chrome.signEditor.noTransliterations", "Aucune translittération"),
            ("chrome.signEditor.sectionsAria", "Sections d'informations du signe"),
            ("chrome.signEditor.tabRelationships", "Relations"),
            ("chrome.signEditor.tabDescription", "Description"),
            ("chrome.signEditor.tabTags", "Étiquettes"),
            ("chrome.signEditor.parts", "Parties"),
            ("chrome.signEditor.signCodePlaceholder", "Code du signe"),
            ("chrome.signEditor.noParts", "Aucune partie"),
            ("chrome.signEditor.variants", "Variantes"),
            ("chrome.signEditor.baseSignPlaceholder", "Signe de base"),
            ("chrome.signEditor.base", "Base"),
            ("chrome.signEditor.similar", "Similaire"),
            ("chrome.signEditor.degree", "Degré"),
            ("chrome.signEditor.noVariants", "Aucune variante"),
            ("chrome.signEditor.language", "Langue"),
            ("chrome.signEditor.noDescriptions", "Aucune description"),
            ("chrome.signEditor.descriptionLabel", "Description du signe (MdC)"),
            ("chrome.signEditor.descriptionPlaceholder", "Description, valeurs du signe, bibliographie…"),
            ("chrome.signEditor.availableTags", "Étiquettes disponibles"),
            ("chrome.signEditor.manageTags", "Gérer les étiquettes…"),
            ("chrome.signEditor.noAvailableTags", "Aucune étiquette disponible"),
            ("chrome.signEditor.thisSignTags", "Étiquettes de ce signe"),
            ("chrome.signEditor.noAssignedTags", "Aucune étiquette attribuée"),
            ("chrome.signEditor.copyPrevTags", "Copier les étiquettes du signe précédent"),
            ("chrome.signEditor.noSignsLoaded", "Aucun signe chargé"),
            ("chrome.signEditor.resetData", "Réinitialiser les données"),
            ("chrome.signEditor.tagEditor", "Éditeur d'étiquettes"),
            ("chrome.signEditor.closeTagEditorAria", "Fermer l'éditeur d'étiquettes"),
            ("chrome.signEditor.tags", "Étiquettes"),
            ("chrome.signEditor.newTagPlaceholder", "Nouveau nom d'étiquette"),
            ("chrome.signEditor.addTag", "Ajouter une étiquette"),
            ("chrome.signEditor.systemTagTooltip", "Les catégories d'étiquettes système ne peuvent pas être supprimées"),
            ("chrome.signEditor.usedTagTooltip", "Retirez cette étiquette des signes avant de la supprimer"),
            ("chrome.signEditor.removeTagTooltip", "Supprimer l'étiquette"),
            ("chrome.signEditor.labels", "Libellés"),
            ("chrome.signEditor.labelPlaceholder", "Libellé"),
            ("chrome.signEditor.addLabel", "Ajouter un libellé"),
            ("chrome.signEditor.noLabels", "Aucun libellé"),
            ("chrome.signEditor.confirmRemoveDesc", "Voulez-vous vraiment supprimer cette description ?"),
            ("chrome.signEditor.confirmDiscardOpen", "Abandonner les modifications non enregistrées et ouvrir ce fichier ?"),
            ("chrome.signEditor.confirmSwitchMode", "Abandonner les modifications non enregistrées et changer de mode ?"),
            ("chrome.signEditor.confirmReset", "Effacer les données locales de l'éditeur de signes ?"),
            ("chrome.signEditor.confirmCloseUnsaved", "Fermer l'éditeur avec des modifications non enregistrées dans XML ?"),
            ("chrome.signEditor.errUnknownCode", "Code de signe inconnu : {0}"),
            ("chrome.signEditor.errPersist", "Impossible d'enregistrer les modifications dans le stockage de l'application."),
            ("chrome.signEditor.errSyncRust", "Impossible de mettre à jour le modèle Rust d'informations des signes : {0}"),
            ("chrome.signEditor.errPreview", "Aperçu du glyphe indisponible : {0}"),
            ("chrome.signEditor.errOpenXml", "Impossible d'ouvrir le XML de description des signes : {0}"),
            ("chrome.signEditor.errSaveXml", "Impossible d'enregistrer le XML de description des signes : {0}"),
            ("chrome.signEditor.errSwitchMode", "Impossible de changer de mode : {0}"),
            ("chrome.signEditor.errLoadData", "Impossible de charger les données de l'éditeur de signes : {0}"),
            ("chrome.find.placeholder", "Chercher dans le document (ex. Htp, A1*B1)"),
            ("chrome.find.modeLabel", "Mode de recherche"),
            ("chrome.find.modeAuto", "Intelligent (Auto)"),
            ("chrome.find.modeSigns", "Suite de signes"),
            ("chrome.find.modePlainText", "Texte brut"),
            ("chrome.find.modeRawMdc", "MdC brut"),
            ("chrome.panels.mdcTitle", "MDC / Manuel de Codage"),
            ("chrome.panels.mdcPlaceholder", "A1-A2-G17"),
            ("chrome.panels.applyToEditor", "Appliquer à l'éditeur"),
            ("chrome.panels.rendering", "Rendu en cours…"),
            ("chrome.panels.rustSvgPreview", "Aperçu SVG natif Rust"),
            ("chrome.panels.copyMdc", "Copier MdC"),
            ("chrome.panels.previewHint", "Cliquez sur « Aperçu SVG natif Rust » pour inspecter la sortie SVG native."),
            ("chrome.panels.rustModel", "Modèle Rust / AST"),
            ("chrome.panels.parseModel", "Analyser le modèle"),
            ("chrome.panels.exportJson", "Exporter JSON"),
            ("chrome.panels.copyJson", "Copier JSON"),
            ("chrome.panels.result", "Résultat"),
            ("chrome.panels.modelJson", "Modèle (JSON)"),
            ("chrome.status.lineMdcTooltip", "Manuel de Codage de la ligne courante (appuyez sur Entrée pour appliquer)"),
            ("chrome.status.lineMdcPlaceholder", "MdC de la ligne courante (ex. A1-A2:G17)"),
            ("chrome.status.lineMdcApplyTitle", "Appliquer le MdC de la ligne courante (Entrée)"),
            ("chrome.status.ready", "Prêt"),
            ("chrome.status.coordinatesTitle", "Coordonnées d'origine (dernier numéro de ligne avant le curseur)"),
            ("chrome.status.inner", "Interne"),
            ("chrome.status.zone", "Zone"),
            ("chrome.status.cartouche", "Cartouche"),
            ("chrome.status.selectedCount", "{0} sélectionné(s)"),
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
            ("chrome.help.about", "Informazioni su Rsesh"),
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
            ("chrome.help.about", "Acerca de Rsesh"),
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
            ("chrome.help.about", "Sobre o Rsesh"),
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
            ("chrome.help.about", "Om Rsesh"),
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
            ("chrome.help.about", "حول Rsesh"),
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
            ("chrome.insert.choosePossibility", "Choose Possibility…"),
            ("chrome.insert.points", "Points"),
            ("chrome.cartouche.startStart", "Start / Start (<1-…-1>)"),
            ("chrome.cartouche.endStart", "End / Start (<2-…-1>)"),
            ("chrome.cartouche.openStart", "Open / Start (<0-…-1>)"),
            ("chrome.cartouche.startOpen", "Start / Open (<1-…-0>)"),
            ("chrome.cartouche.endOpen", "End / Open (<2-…-0>)"),
            ("chrome.cartouche.openEnd", "Open / End (<0-…-2>)"),
            ("chrome.cartouche.reversedSerekh", "Reversed Serekh (<s2-…-s1>)"),
            ("chrome.philology.arrowRight", "Right Arrow (PF1)"),
            ("chrome.philology.arrowLeft", "Left Arrow (PF2)"),
            ("chrome.philology.arrowUp", "Up Arrow (PF3)"),
            ("chrome.philology.arrowDown", "Down Arrow (PF4)"),
            ("chrome.philology.arrowBidirectional", "Bidirectional Arrow (PF5)"),
            ("chrome.format.justify", "Justify"),
            ("chrome.window.new", "New Window"),
            ("chrome.window.signInfoEditor", "Sign Information Editor…"),
            ("chrome.help.about", "About Rsesh"),
            ("chrome.banner.menusReorganized", "Menus have been reorganised — Help ▸ Where did my menu go?"),
            ("chrome.about.version", "Version {0} · Rust + Tauri"),
            ("chrome.about.description", "A hieroglyphic text editor using the Manuel de Codage encoding."),
            ("chrome.about.subtitle", "Unofficial Rust port of JSesh"),
            ("chrome.about.unofficial", "Rsesh is not developed, endorsed or supported by the authors of JSesh. Please report its problems on its GitHub page, not to the JSesh project."),
            ("chrome.about.credits", "Rsesh is based on JSesh, primarily developed by Serge Rosmorduc. Most hieroglyph fonts were drawn by Serge J.-P. Thomas."),
            ("chrome.about.license", "JSesh source code is distributed under the CeCILL-C license."),
            ("chrome.about.website", "JSesh website"),
            ("chrome.about.repository", "Rsesh on GitHub"),
            ("chrome.glossary.key", "Key"),
            ("chrome.glossary.mdc", "MdC"),
            ("chrome.glossary.empty", "The glossary is empty."),
            ("chrome.glossary.validationError", "Enter a key containing letters or digits and an MdC text."),
            ("chrome.glossary.addError", "The glossary entry could not be added: {0}"),
            ("chrome.glossary.removeError", "The glossary entry could not be removed: {0}"),
            ("chrome.export.pngImage", "PNG Image"),
            ("chrome.export.jpegImage", "JPEG Image"),
            ("chrome.export.unicodeText", "Unicode Text"),
            ("chrome.export.selectionOnly", "Export current WYSIWYG selection only"),
            ("chrome.export.title", "Title"),
            ("chrome.export.author", "Author"),
            ("chrome.export.keywords", "Keywords"),
            ("chrome.export.pageFormat", "Page format"),
            ("chrome.export.quadratHeightPt", "Quadrat height (pt)"),
            ("chrome.export.quadratHeightPx", "Quadrat height (px)"),
            ("chrome.export.scale", "Scale"),
            ("chrome.export.paginatedPdf", "Paginated PDF"),
            ("chrome.export.showPageNumbers", "Show page numbers"),
            ("chrome.export.encapsulatedPdf", "Encapsulated PDF (single page, content bounds)"),
            ("chrome.export.paginatedNote", "Paginated source documents use their own page dimensions."),
            ("chrome.export.rtfGrouping", "RTF picture grouping"),
            ("chrome.export.rtfOneLarge", "One large picture"),
            ("chrome.export.rtfGrouped", "Grouped quadrats"),
            ("chrome.export.rtfPerCadrat", "One picture per quadrat"),
            ("chrome.export.rtfRespectLayout", "Respect text layout (single picture for RTL / columns)"),
            ("chrome.export.whiteBackground", "Include white background"),
            ("chrome.export.transparentBackground", "Transparent background"),
            ("chrome.export.unicodeControls", "Include Unicode 17 (UAX #57) format controls"),
            ("chrome.export.unicodeApproximations", "Approximate Unicode equivalents"),
            ("chrome.export.unicodeRtl", "Right-to-left order"),
            ("chrome.export.nativeNote", "Rust native exporter generates PDF, RTF, SVG, EPS, EMF, WMF, MacPict, PNG, HTML, and Unicode 17 directly."),
            ("chrome.export.copyUnicode", "Copy Unicode"),
            ("chrome.export.exporting", "Exporting…"),
            ("chrome.export.errMissingModifier", "missing modifier name in \"{0}\""),
            ("chrome.export.errInvalidAttr", "invalid attribute name \"{0}\" (lower-case letters, digits and '-' only; use name=attribute)"),
            ("chrome.export.errReservedAttr", "reserved attribute name \"{0}\""),
            ("chrome.export.errDuplicateModifier", "modifier \"{0}\" listed twice"),
            ("chrome.export.errAttrCollision", "modifiers \"{0}\" and \"{1}\" both give attribute \"{2}\""),
            ("chrome.export.errModifierList", "Invalid SVG modifier list: {0}"),
            ("chrome.prefs.exportNote", "Defaults used by File ▸ Export… (PDF, RTF, SVG, PNG, JPEG, Unicode)."),
            ("chrome.prefs.graphicDefault", "Platform default"),
            ("chrome.prefs.rtfPngOnlyNote", "RTF export currently embeds PNG images only."),
            ("chrome.prefs.rtfLayoutNote", "When enabled, right-to-left and vertical documents export as a single picture in RTF."),
            ("chrome.prefs.quickPdfPlaceholder", "Ask on first Quick PDF Export"),
            ("chrome.prefs.clipboardNote", "Choose default plain-text format for Copy and Export."),
            ("chrome.prefs.notSupportedYet", "(not supported yet)"),
            ("chrome.prefs.glyphFolderPlaceholder", "Use the bundled glyphs"),
            ("chrome.prefs.baseFontSizePt", "Alphabetic font size (pt)"),
            ("chrome.prefs.translitFontSizePt", "Transliteration font size (pt)"),
            ("chrome.prefs.yodLabel", "Egyptological yod"),
            ("chrome.prefs.localeNote", "Applies immediately using bundled JSesh translations; German (de) and untranslated strings fall back to English."),
            ("chrome.prefs.initialDirection", "Initial logical direction"),
            ("chrome.prefs.initialOrientation", "Initial logical orientation"),
            ("chrome.prefs.errGlyphFolderWeb", "Choose a glyph folder from the desktop app."),
            ("chrome.prefs.errGlyphFolderPick", "The glyph folder could not be selected."),
            ("chrome.prefs.errQuickPdfWeb", "Choose a Quick PDF folder from the desktop app."),
            ("chrome.prefs.errQuickPdfPick", "The Quick PDF folder could not be selected."),
            ("chrome.prefs.errPositiveSizes", "Font sizes and export heights must be positive numbers."),
            ("chrome.prefs.errUiScale", "Choose a supported interface scale."),
            ("chrome.choice.insertionTitle", "Insertion placement choices"),
            ("chrome.choice.possibilitiesTitle", "Sign possibilities"),
            ("chrome.choice.compassAndEnlarge", "Insertion direction and enlargement"),
            ("chrome.choice.compassDir", "Insertion direction"),
            ("chrome.choice.dir.ts", "Top-Start (7)"),
            ("chrome.choice.dir.t", "Top (8)"),
            ("chrome.choice.dir.te", "Top-End (9)"),
            ("chrome.choice.dir.s", "Start (4)"),
            ("chrome.choice.dir.c", "Center (5)"),
            ("chrome.choice.dir.e", "End (6)"),
            ("chrome.choice.dir.bs", "Bottom-Start (1)"),
            ("chrome.choice.dir.b", "Bottom (2)"),
            ("chrome.choice.dir.be", "Bottom-End (3)"),
            ("chrome.choice.enlargeWidthTitle", "Horizontal enlargement (Alt+Left / Alt+Right)"),
            ("chrome.choice.enlargeHeightTitle", "Vertical enlargement (Alt+Down / Alt+Up)"),
            ("chrome.choice.decWidth", "Decrease width enlargement"),
            ("chrome.choice.incWidth", "Increase width enlargement"),
            ("chrome.choice.decHeight", "Decrease height enlargement"),
            ("chrome.choice.incHeight", "Increase height enlargement"),
            ("chrome.groupEditor.add", "+ Add"),
            ("chrome.groupEditor.prev", "Prev"),
            ("chrome.groupEditor.next", "Next"),
            ("chrome.groupEditor.reset", "Reset"),
            ("chrome.groupEditor.sync", "Sync"),
            ("chrome.groupEditor.toolGroupLabel", "Group editor tool mode"),
            ("chrome.groupEditor.move", "Move"),
            ("chrome.groupEditor.resize", "Resize"),
            ("chrome.groupEditor.rotate", "Rotate"),
            ("chrome.groupEditor.hintMove", "Drag signs on the 0–1000 grid"),
            ("chrome.groupEditor.hintResize", "Drag square handles to resize"),
            ("chrome.groupEditor.hintRotate", "Drag sign or circle handles to rotate"),
            ("chrome.groupEditor.signProperties", "Sign #{0} Properties"),
            ("chrome.groupEditor.code", "Code"),
            ("chrome.groupEditor.scalePercent", "Scale (%)"),
            ("chrome.groupEditor.redFlag", "Red (\\red)"),
            ("chrome.groupEditor.grayFlag", "Gray (\\i)"),
            ("chrome.groupEditor.sendBack", "Send Back"),
            ("chrome.groupEditor.bringForward", "Bring Forward"),
            ("chrome.groupEditor.emptySelection", "Click a sign on the canvas or add a sign to adjust coordinates."),
            ("chrome.groupEditor.groupMdc", "Group MdC"),
            ("chrome.groupEditor.previewPending", "Preview updates as you type…"),
            ("chrome.groupEditor.errEmptyMdc", "Enter MdC text for the group."),
            ("chrome.signEditor.title", "Sign information editor"),
            ("chrome.signEditor.expertMode", "Expert mode"),
            ("chrome.signEditor.userMode", "User mode"),
            ("chrome.signEditor.unsaved", "Unsaved changes"),
            ("chrome.signEditor.saved", "Saved"),
            ("chrome.signEditor.copySign", "Copy sign"),
            ("chrome.signEditor.pasteSign", "Paste sign"),
            ("chrome.signEditor.openExpertFile", "Open expert file..."),
            ("chrome.signEditor.importXml", "Import XML..."),
            ("chrome.signEditor.saveExpertFile", "Save expert file"),
            ("chrome.signEditor.exportXml", "Export XML..."),
            ("chrome.signEditor.saveAs", "Save As..."),
            ("chrome.signEditor.closeAria", "Close sign information editor"),
            ("chrome.signEditor.signPalette", "Sign palette"),
            ("chrome.signEditor.filterPlaceholder", "Filter by code or name"),
            ("chrome.signEditor.noMatchingSigns", "No matching signs"),
            ("chrome.signEditor.code", "Code"),
            ("chrome.signEditor.previousSign", "Previous sign"),
            ("chrome.signEditor.previous", "Previous"),
            ("chrome.signEditor.nextSign", "Next sign"),
            ("chrome.signEditor.next", "Next"),
            ("chrome.signEditor.basicSign", "Basic sign"),
            ("chrome.signEditor.transliteration", "Transliteration"),
            ("chrome.signEditor.valuePlaceholder", "Value"),
            ("chrome.signEditor.type", "Type"),
            ("chrome.signEditor.use", "Use"),
            ("chrome.signEditor.noTransliterations", "No transliterations"),
            ("chrome.signEditor.sectionsAria", "Sign information sections"),
            ("chrome.signEditor.tabRelationships", "Relationships"),
            ("chrome.signEditor.tabDescription", "Description"),
            ("chrome.signEditor.tabTags", "Tags"),
            ("chrome.signEditor.parts", "Parts"),
            ("chrome.signEditor.signCodePlaceholder", "Sign code"),
            ("chrome.signEditor.noParts", "No parts"),
            ("chrome.signEditor.variants", "Variants"),
            ("chrome.signEditor.baseSignPlaceholder", "Base sign"),
            ("chrome.signEditor.base", "Base"),
            ("chrome.signEditor.similar", "Similar"),
            ("chrome.signEditor.degree", "Degree"),
            ("chrome.signEditor.noVariants", "No variants"),
            ("chrome.signEditor.language", "Language"),
            ("chrome.signEditor.noDescriptions", "No descriptions"),
            ("chrome.signEditor.descriptionLabel", "Sign description (MdC)"),
            ("chrome.signEditor.descriptionPlaceholder", "Description, sign values, bibliography..."),
            ("chrome.signEditor.availableTags", "Available tags"),
            ("chrome.signEditor.manageTags", "Manage tags..."),
            ("chrome.signEditor.noAvailableTags", "No available tags"),
            ("chrome.signEditor.thisSignTags", "This sign's tags"),
            ("chrome.signEditor.noAssignedTags", "No tags assigned"),
            ("chrome.signEditor.copyPrevTags", "Copy Previous Sign Tags"),
            ("chrome.signEditor.noSignsLoaded", "No known signs loaded"),
            ("chrome.signEditor.resetData", "Reset editor data"),
            ("chrome.signEditor.tagEditor", "Tag editor"),
            ("chrome.signEditor.closeTagEditorAria", "Close tag editor"),
            ("chrome.signEditor.tags", "Tags"),
            ("chrome.signEditor.newTagPlaceholder", "New tag name"),
            ("chrome.signEditor.addTag", "Add tag"),
            ("chrome.signEditor.systemTagTooltip", "System tag categories cannot be removed"),
            ("chrome.signEditor.usedTagTooltip", "Remove this tag from signs before deleting it"),
            ("chrome.signEditor.removeTagTooltip", "Remove tag"),
            ("chrome.signEditor.labels", "Labels"),
            ("chrome.signEditor.labelPlaceholder", "Label"),
            ("chrome.signEditor.addLabel", "Add label"),
            ("chrome.signEditor.noLabels", "No labels"),
            ("chrome.signEditor.confirmRemoveDesc", "Really remove this description?"),
            ("chrome.signEditor.confirmDiscardOpen", "Discard the current unsaved changes and open this file?"),
            ("chrome.signEditor.confirmSwitchMode", "Discard the current unsaved changes and switch editor modes?"),
            ("chrome.signEditor.confirmReset", "Clear the locally stored sign editor data?"),
            ("chrome.signEditor.confirmCloseUnsaved", "Close the editor with changes not saved to XML?"),
            ("chrome.signEditor.errUnknownCode", "Unknown sign code: {0}"),
            ("chrome.signEditor.errPersist", "Sign editor changes could not be saved to application storage."),
            ("chrome.signEditor.errSyncRust", "Rust sign-info model could not be updated: {0}"),
            ("chrome.signEditor.errPreview", "Glyph preview unavailable: {0}"),
            ("chrome.signEditor.errOpenXml", "Could not open sign description XML: {0}"),
            ("chrome.signEditor.errSaveXml", "Could not save sign description XML: {0}"),
            ("chrome.signEditor.errSwitchMode", "Could not switch editor mode: {0}"),
            ("chrome.signEditor.errLoadData", "Sign editor data could not be loaded: {0}"),
            ("chrome.find.placeholder", "Search in document (e.g. Htp, A1*B1)"),
            ("chrome.find.modeLabel", "Search mode"),
            ("chrome.find.modeAuto", "Smart (Auto)"),
            ("chrome.find.modeSigns", "Sign Sequence"),
            ("chrome.find.modePlainText", "Plain Text"),
            ("chrome.find.modeRawMdc", "Raw MdC"),
            ("chrome.panels.mdcTitle", "MDC / Manuel de Codage"),
            ("chrome.panels.mdcPlaceholder", "A1-A2-G17"),
            ("chrome.panels.applyToEditor", "Apply to Editor"),
            ("chrome.panels.rendering", "Rendering…"),
            ("chrome.panels.rustSvgPreview", "Rust Native SVG Preview"),
            ("chrome.panels.copyMdc", "Copy MDC"),
            ("chrome.panels.previewHint", "Click “Rust SVG Preview” to inspect native Rust SVG output."),
            ("chrome.panels.rustModel", "Rust Model / AST"),
            ("chrome.panels.parseModel", "Parse Model"),
            ("chrome.panels.exportJson", "Export JSON"),
            ("chrome.panels.copyJson", "Copy JSON"),
            ("chrome.panels.result", "Result"),
            ("chrome.panels.modelJson", "Model (JSON)"),
            ("chrome.status.lineMdcTooltip", "Current line Manuel de Codage (press Enter to apply)"),
            ("chrome.status.lineMdcPlaceholder", "Current line MdC (e.g. A1-A2:G17)"),
            ("chrome.status.lineMdcApplyTitle", "Apply current line MdC (Enter)"),
            ("chrome.status.ready", "Ready"),
            ("chrome.status.coordinatesTitle", "Original document coordinates (last line number before caret)"),
            ("chrome.status.inner", "Inner"),
            ("chrome.status.zone", "Zone"),
            ("chrome.status.cartouche", "Cartouche"),
            ("chrome.status.selectedCount", "{0} selected"),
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

    #[test]
    fn chrome_defaults_for_en_and_fr_share_the_exact_same_keys() {
        use std::collections::BTreeSet;

        let en_keys: BTreeSet<&str> = chrome_defaults("en").iter().map(|(k, _)| *k).collect();
        let fr_keys: BTreeSet<&str> = chrome_defaults("fr").iter().map(|(k, _)| *k).collect();
        assert_eq!(en_keys, fr_keys);

        let en = LabelsBundle::for_locale("en");
        let fr = LabelsBundle::for_locale("fr");
        assert_eq!(
            en.format("chrome.about.version", &["1.0.0"]).as_deref(),
            Some("Version 1.0.0 · Rust + Tauri")
        );
        assert_eq!(
            fr.format("chrome.groupEditor.signProperties", &["2"]).as_deref(),
            Some("Propriétés du signe n°2")
        );
    }
}
