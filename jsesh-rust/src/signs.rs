use crate::model::*;

/// SignDatabase trait
pub trait SignDatabase: Send + Sync {
    /// Get sign information by Gardiner code (e.g., "A1", "G17")
    fn get_sign_by_code(&self, code: &ManuelDeCodage) -> ModelResult<SignInfo>;

    /// Get sign information by name (e.g., "vulture", "owl")
    fn get_sign_by_name(&self, name: &str) -> ModelResult<SignInfo>;

    /// List all available signs (limited set for performance)
    fn list_signs(&self) -> ModelResult<Vec<SignInfo>>;

    /// Search signs by pattern in code or name
    fn search_signs(&self, pattern: &str) -> ModelResult<Vec<SignInfo>>;

    /// Filter signs by category (Phase 5).
    fn search_by_category(&self, category: SignCategory) -> ModelResult<Vec<SignInfo>> {
        self.list_signs()
            .map(|v| v.into_iter().filter(|s| s.category == category).collect())
    }
}

/// In-memory sign database implementation
#[derive(Debug)]
pub struct InMemorySignDatabase {
    /// Signs indexed by MDC code
    sign_by_code: std::collections::HashMap<ManuelDeCodage, SignInfo>,
    /// Signs indexed by lowercase name
    sign_by_name: std::collections::HashMap<String, SignInfo>,
    /// All known signs
    all_signs: Vec<SignInfo>,
}

impl InMemorySignDatabase {
    /// Create a new empty sign database
    pub fn new() -> Self {
        InMemorySignDatabase {
            sign_by_code: std::collections::HashMap::new(),
            sign_by_name: std::collections::HashMap::new(),
            all_signs: Vec::new(),
        }
    }

    /// Load sample sign data
    pub fn load_sample_data(&mut self) {
        // Extended Egyptian hieroglyph sign base (step 4)
        let signs: Vec<(String, String, String, String, String, String)> = vec![
            // code, name_en, name_fr, unicode, category, sign_type
            // Category A: Man and his occupations
            ("A1".to_string(), "vulture".to_string(), "hieracitherium".to_string(), "U+13000".to_string(), "Determinative".to_string(), "Determinative".to_string()),
            ("A2".to_string(), "ibis".to_string(), "ibis".to_string(), "U+13021".to_string(), "Determinative".to_string(), "Determinative".to_string()),
            ("A3".to_string(), "man".to_string(), "homme".to_string(), "U+13022".to_string(), "Determinative".to_string(), "Determinative".to_string()),
            ("A4".to_string(), "crouching man".to_string(), "homme accroupi".to_string(), "U+13024".to_string(), "Determinative".to_string(), "Determinative".to_string()),
            ("A5".to_string(), "man hiding".to_string(), "homme cache".to_string(), "U+13025".to_string(), "Determinative".to_string(), "Determinative".to_string()),
            ("A7".to_string(), "fatigued man".to_string(), "homme fatigue".to_string(), "U+13027".to_string(), "Determinative".to_string(), "Determinative".to_string()),
            ("A10".to_string(), "seated man".to_string(), "homme assis".to_string(), "U+1302A".to_string(), "Determinative".to_string(), "Determinative".to_string()),
            ("A11".to_string(), "man carrying".to_string(), "porteur".to_string(), "U+1302B".to_string(), "Determinative".to_string(), "Determinative".to_string()),
            ("A19".to_string(), "overseer".to_string(), "inspecteur".to_string(), "U+13033".to_string(), "Determinative".to_string(), "Determinative".to_string()),
            ("A24".to_string(), "dwarf".to_string(), "nain".to_string(), "U+13038".to_string(), "Determinative".to_string(), "Determinative".to_string()),
            ("A30".to_string(), "pregnant woman".to_string(), "femme enceinte".to_string(), "U+1303E".to_string(), "Determinative".to_string(), "Determinative".to_string()),
            ("A32".to_string(), "woman".to_string(), "femme".to_string(), "U+13040".to_string(), "Determinative".to_string(), "Determinative".to_string()),
            ("A40".to_string(), "child".to_string(), "enfant".to_string(), "U+13048".to_string(), "Determinative".to_string(), "Determinative".to_string()),
            // Category B: Woman and her occupations
            ("B1".to_string(), "seated woman".to_string(), "femme assise".to_string(), "U+13050".to_string(), "Determinative".to_string(), "Determinative".to_string()),
            ("B2".to_string(), "pregnant woman".to_string(), "femme enceinte".to_string(), "U+13051".to_string(), "Determinative".to_string(), "Determinative".to_string()),
            // Category C: Anthropomorphic deities
            ("C1".to_string(), "Ra".to_string(), "Ra".to_string(), "U+13059".to_string(), "Determinative".to_string(), "Determinative".to_string()),
            ("C2".to_string(), "Seth animal".to_string(), "animal de Seth".to_string(), "U+1305A".to_string(), "Determinative".to_string(), "Determinative".to_string()),
            ("C3".to_string(), "god".to_string(), "dieu".to_string(), "U+1305B".to_string(), "Determinative".to_string(), "Determinative".to_string()),
            // Category D: Parts of the human body
            ("D1".to_string(), "head".to_string(), "tete".to_string(), "U+13078".to_string(), "Determinative".to_string(), "Determinative".to_string()),
            ("D2".to_string(), "face".to_string(), "visage".to_string(), "U+13079".to_string(), "Determinative".to_string(), "Determinative".to_string()),
            ("D4".to_string(), "eye".to_string(), "oeil".to_string(), "U+1307B".to_string(), "Determinative".to_string(), "Determinative".to_string()),
            ("D10".to_string(), "heart".to_string(), "coeur".to_string(), "U+13085".to_string(), "Determinative".to_string(), "Determinative".to_string()),
            ("D19".to_string(), "ear".to_string(), "oreille".to_string(), "U+1308E".to_string(), "Determinative".to_string(), "Determinative".to_string()),
            ("D21".to_string(), "jar".to_string(), "jar".to_string(), "U+13341".to_string(), "Number".to_string(), "Number".to_string()),
            ("D28".to_string(), "hand".to_string(), "main".to_string(), "U+13099".to_string(), "Determinative".to_string(), "Determinative".to_string()),
            ("D29".to_string(), "fist".to_string(), "poing".to_string(), "U+1309A".to_string(), "Determinative".to_string(), "Determinative".to_string()),
            ("D33".to_string(), "arm".to_string(), "bras".to_string(), "U+1309E".to_string(), "Determinative".to_string(), "Determinative".to_string()),
            ("D34".to_string(), "shoulder".to_string(), "epaule".to_string(), "U+1309F".to_string(), "Determinative".to_string(), "Determinative".to_string()),
            ("D36".to_string(), "hand".to_string(), "main".to_string(), "U+130A1".to_string(), "Determinative".to_string(), "Determinative".to_string()),
            ("D45".to_string(), "kneeling".to_string(), "accroupi".to_string(), "U+130AA".to_string(), "Determinative".to_string(), "Determinative".to_string()),
            ("D46".to_string(), "leg".to_string(), "jambe".to_string(), "U+130AB".to_string(), "Determinative".to_string(), "Determinative".to_string()),
            ("D49".to_string(), "foot".to_string(), "pied".to_string(), "U+130AE".to_string(), "Determinative".to_string(), "Determinative".to_string()),
            ("D50".to_string(), "toe".to_string(), "orteil".to_string(), "U+130AF".to_string(), "Determinative".to_string(), "Determinative".to_string()),
            // Category E: Mammals
            ("E1".to_string(), "bull".to_string(), "taureau".to_string(), "U+130B7".to_string(), "Determinative".to_string(), "Determinative".to_string()),
            ("E6".to_string(), "horse".to_string(), "cheval".to_string(), "U+130BC".to_string(), "Determinative".to_string(), "Determinative".to_string()),
            ("E10".to_string(), "donkey".to_string(), "ane".to_string(), "U+130C0".to_string(), "Determinative".to_string(), "Determinative".to_string()),
            ("E14".to_string(), "goat".to_string(), "chevre".to_string(), "U+130C4".to_string(), "Determinative".to_string(), "Determinative".to_string()),
            ("E19".to_string(), "lion".to_string(), "lion".to_string(), "U+130C9".to_string(), "Determinative".to_string(), "Determinative".to_string()),
            ("E20".to_string(), "panther".to_string(), "panthere".to_string(), "U+130CA".to_string(), "Determinative".to_string(), "Determinative".to_string()),
            ("E21".to_string(), "jaguar".to_string(), "jaguar".to_string(), "U+130CB".to_string(), "Determinative".to_string(), "Determinative".to_string()),
            ("E23".to_string(), "cat".to_string(), "chat".to_string(), "U+130CD".to_string(), "Determinative".to_string(), "Determinative".to_string()),
            ("E24".to_string(), "wild cat".to_string(), "chat sauvage".to_string(), "U+130CE".to_string(), "Determinative".to_string(), "Determinative".to_string()),
            // Category F: Parts of mammals
            ("F1".to_string(), "head".to_string(), "tete".to_string(), "U+130E1".to_string(), "Determinative".to_string(), "Determinative".to_string()),
            ("F4".to_string(), "forepart".to_string(), "avant".to_string(), "U+130E4".to_string(), "Determinative".to_string(), "Determinative".to_string()),
            ("F12".to_string(), "horn".to_string(), "corne".to_string(), "U+130EC".to_string(), "Determinative".to_string(), "Determinative".to_string()),
            ("F18".to_string(), "tusk".to_string(), "dent".to_string(), "U+130F2".to_string(), "Determinative".to_string(), "Determinative".to_string()),
            ("F23".to_string(), "foreleg".to_string(), "patte".to_string(), "U+130F7".to_string(), "Determinative".to_string(), "Determinative".to_string()),
            ("F31".to_string(), "paw".to_string(), "patte".to_string(), "U+130FF".to_string(), "Determinative".to_string(), "Determinative".to_string()),
            ("F35".to_string(), "bee".to_string(), "bee".to_string(), "U+132F5".to_string(), "Phonetic".to_string(), "Uniliteral".to_string()),
            // Category G: Birds
            ("G1".to_string(), "Egyptian vulture".to_string(), "vautour".to_string(), "U+13140".to_string(), "Determinative".to_string(), "Determinative".to_string()),
            ("G4".to_string(), "vulture".to_string(), "vautour".to_string(), "U+13143".to_string(), "Determinative".to_string(), "Determinative".to_string()),
            ("G5".to_string(), "falcon".to_string(), "falcon".to_string(), "U+13144".to_string(), "Determinative".to_string(), "Determinative".to_string()),
            ("G7".to_string(), "falcon".to_string(), "falcon".to_string(), "U+13146".to_string(), "Determinative".to_string(), "Determinative".to_string()),
            ("G17".to_string(), "window-bolt".to_string(), "window-bolt".to_string(), "U+132E0".to_string(), "Phonetic".to_string(), "Biliteral".to_string()),
            ("G19".to_string(), "owl".to_string(), "hibou".to_string(), "U+13152".to_string(), "Determinative".to_string(), "Determinative".to_string()),
            ("G25".to_string(), "dove".to_string(), "colombe".to_string(), "U+13158".to_string(), "Determinative".to_string(), "Determinative".to_string()),
            ("G28".to_string(), "goose".to_string(), "oie".to_string(), "U+1315B".to_string(), "Determinative".to_string(), "Determinative".to_string()),
            ("G29".to_string(), "duck".to_string(), "canard".to_string(), "U+1315C".to_string(), "Determinative".to_string(), "Determinative".to_string()),
            ("G40".to_string(), "nest".to_string(), "nid".to_string(), "U+1316A".to_string(), "Determinative".to_string(), "Determinative".to_string()),
            // Category M: Trees and plants
            ("M1".to_string(), "tree".to_string(), "arbre".to_string(), "U+131B3".to_string(), "Determinative".to_string(), "Determinative".to_string()),
            ("M12".to_string(), "papyrus".to_string(), "papyrus".to_string(), "U+131C0".to_string(), "Determinative".to_string(), "Determinative".to_string()),
            ("M23".to_string(), "sedge".to_string(), "mot".to_string(), "U+131C9".to_string(), "Determinative".to_string(), "Determinative".to_string()),
            // Category N: Sky, earth, water
            ("N1".to_string(), "sky".to_string(), "ciel".to_string(), "U+1320B".to_string(), "Determinative".to_string(), "Determinative".to_string()),
            ("N5".to_string(), "sun".to_string(), "soleil".to_string(), "U+1320F".to_string(), "Determinative".to_string(), "Determinative".to_string()),
            ("N14".to_string(), "moon".to_string(), "lune".to_string(), "U+13218".to_string(), "Determinative".to_string(), "Determinative".to_string()),
            ("N17".to_string(), "earth".to_string(), "terre".to_string(), "U+1321B".to_string(), "Determinative".to_string(), "Determinative".to_string()),
            ("N18".to_string(), "island".to_string(), "ile".to_string(), "U+1321C".to_string(), "Determinative".to_string(), "Determinative".to_string()),
            ("N23".to_string(), "water".to_string(), "eau".to_string(), "U+13221".to_string(), "Determinative".to_string(), "Determinative".to_string()),
            ("N35".to_string(), "water ripple".to_string(), "ondulation".to_string(), "U+13229".to_string(), "Determinative".to_string(), "Determinative".to_string()),
            ("N36".to_string(), "river".to_string(), "riviere".to_string(), "U+1322A".to_string(), "Determinative".to_string(), "Determinative".to_string()),
            // Category R: Temple furniture and sacred emblems
            ("R1".to_string(), "flag".to_string(), "drapeau".to_string(), "U+1326C".to_string(), "Determinative".to_string(), "Determinative".to_string()),
            ("R4".to_string(), "censor".to_string(), "encensoir".to_string(), "U+1326F".to_string(), "Determinative".to_string(), "Determinative".to_string()),
            ("R8".to_string(), "altar".to_string(), "autel".to_string(), "U+13273".to_string(), "Determinative".to_string(), "Determinative".to_string()),
            ("R11".to_string(), "throne".to_string(), "trone".to_string(), "U+13276".to_string(), "Determinative".to_string(), "Determinative".to_string()),
            ("R14".to_string(), "cartouche".to_string(), "cartouche".to_string(), "U+13278".to_string(), "Determinative".to_string(), "Determinative".to_string()),
            // Category S: Crowns, dress, staves
            ("S1".to_string(), "crown".to_string(), "couronne".to_string(), "U+1328D".to_string(), "Determinative".to_string(), "Determinative".to_string()),
            ("S2".to_string(), "crown".to_string(), "couronne".to_string(), "U+1328E".to_string(), "Determinative".to_string(), "Determinative".to_string()),
            ("S3".to_string(), "sceptre".to_string(), "sceptre".to_string(), "U+1328F".to_string(), "Determinative".to_string(), "Determinative".to_string()),
            ("S24".to_string(), "necklace".to_string(), "collier".to_string(), "U+132A4".to_string(), "Determinative".to_string(), "Determinative".to_string()),
            ("S29".to_string(), "linen".to_string(), "lin".to_string(), "U+132A9".to_string(), "Determinative".to_string(), "Determinative".to_string()),
            ("S32".to_string(), "box".to_string(), "boite".to_string(), "U+132AC".to_string(), "Determinative".to_string(), "Determinative".to_string()),
            // Category T: Warfare, hunting, butchery
            ("T1".to_string(), "mace".to_string(), "masse".to_string(), "U+132B2".to_string(), "Determinative".to_string(), "Determinative".to_string()),
            ("T3".to_string(), "knife".to_string(), "couteau".to_string(), "U+132B4".to_string(), "Determinative".to_string(), "Determinative".to_string()),
            ("T9".to_string(), "shield".to_string(), "bouclier".to_string(), "U+132BA".to_string(), "Determinative".to_string(), "Determinative".to_string()),
            ("T14".to_string(), "spear".to_string(), "lance".to_string(), "U+132C3".to_string(), "Determinative".to_string(), "Determinative".to_string()),
            ("T19".to_string(), "arc".to_string(), "arc".to_string(), "U+132C8".to_string(), "Determinative".to_string(), "Determinative".to_string()),
            ("T21".to_string(), "harpoon".to_string(), "harpon".to_string(), "U+132CA".to_string(), "Determinative".to_string(), "Determinative".to_string()),
            // Category V: Rope, baskets, sacks
            ("V1".to_string(), "cord".to_string(), "corde".to_string(), "U+1336F".to_string(), "Determinative".to_string(), "Determinative".to_string()),
            ("V2".to_string(), "rope".to_string(), "corde".to_string(), "U+13370".to_string(), "Determinative".to_string(), "Determinative".to_string()),
            ("V5".to_string(), "net".to_string(), "filet".to_string(), "U+13373".to_string(), "Determinative".to_string(), "Determinative".to_string()),
            ("V7".to_string(), "basket".to_string(), "corbeille".to_string(), "U+13375".to_string(), "Determinative".to_string(), "Determinative".to_string()),
            ("V11".to_string(), "sandal".to_string(), "sandale".to_string(), "U+13379".to_string(), "Determinative".to_string(), "Determinative".to_string()),
            // Category W: Vessels of stone and earthenware
            ("W1".to_string(), "wine jug".to_string(), "cruche".to_string(), "U+133C4".to_string(), "Determinative".to_string(), "Determinative".to_string()),
            ("W11".to_string(), "jar".to_string(), "jar".to_string(), "U+133D3".to_string(), "Determinative".to_string(), "Determinative".to_string()),
            ("W14".to_string(), "cup".to_string(), "coupe".to_string(), "U+133D6".to_string(), "Determinative".to_string(), "Determinative".to_string()),
            ("W18".to_string(), "milk jug".to_string(), "pot".to_string(), "U+133DA".to_string(), "Determinative".to_string(), "Determinative".to_string()),
            // Category X: Food and drink
            ("X1".to_string(), "bread".to_string(), "pain".to_string(), "U+133E0".to_string(), "Determinative".to_string(), "Determinative".to_string()),
            ("X8".to_string(), "bread".to_string(), "pain".to_string(), "U+133E7".to_string(), "Determinative".to_string(), "Determinative".to_string()),
            // Category Y: Writing, games, music
            ("Y1".to_string(), "scroll".to_string(), "rouleau".to_string(), "U+133FC".to_string(), "Determinative".to_string(), "Determinative".to_string()),
            ("Y3".to_string(), "tablet".to_string(), "tablette".to_string(), "U+133FE".to_string(), "Determinative".to_string(), "Determinative".to_string()),
            // Category Z: Strokes and geometric shapes
            ("Z1".to_string(), "stroke".to_string(), "trait".to_string(), "U+13400".to_string(), "Determinative".to_string(), "Determinative".to_string()),
            ("Z3".to_string(), "two strokes".to_string(), "deux traits".to_string(), "U+13402".to_string(), "Determinative".to_string(), "Determinative".to_string()),
            ("Z4".to_string(), "three strokes".to_string(), "trois traits".to_string(), "U+13403".to_string(), "Determinative".to_string(), "Determinative".to_string()),
        ];

        for (code, name_en, name_fr, unicode, category, sign_type) in signs {
            let mdc_code = ManuelDeCodage::parse(&code).unwrap();
            let sign_info = SignInfo {
                code: mdc_code,
                name_en: name_en.clone(),
                name_fr: Some(name_fr),
                unicode: Some(unicode),
                category: match category.as_str() {
                    "Determinative" => SignCategory::Determinative,
                    "Phonetic" => SignCategory::Phonetic,
                    "Number" => SignCategory::Number,
                    _ => SignCategory::Other,
                },
                sign_type: match sign_type.as_str() {
                    "Determinative" => SignType::Determinative,
                    "Biliteral" => SignType::Biliteral,
                    "Uniliteral" => SignType::Uniliteral,
                    _ => SignType::Determinative,
                },
            };

            self.sign_by_code.insert(sign_info.code.clone(), sign_info.clone());
            self.sign_by_name.insert(name_en.clone().to_lowercase(), sign_info.clone());
            self.all_signs.push(sign_info);
        }
    }
}

impl SignDatabase for InMemorySignDatabase {
    fn get_sign_by_code(&self, code: &ManuelDeCodage) -> ModelResult<SignInfo> {
        self.sign_by_code.get(code)
            .cloned()
            .ok_or_else(|| ModelError::ParserError(format!("Sign code not found: {}", code.as_str())))
    }

    fn get_sign_by_name(&self, name: &str) -> ModelResult<SignInfo> {
        self.sign_by_name.get(&name.to_lowercase())
            .cloned()
            .ok_or_else(|| ModelError::ParserError(format!("Sign name not found: {}", name)))
    }

    fn list_signs(&self) -> ModelResult<Vec<SignInfo>> {
        Ok(self.all_signs.clone())
    }

    fn search_signs(&self, pattern: &str) -> ModelResult<Vec<SignInfo>> {
        let pattern_lower = pattern.to_lowercase();
        let results: Vec<SignInfo> = self.all_signs.iter()
            .filter(|sig| {
                let category_str = match &sig.category {
                    SignCategory::Determinative => "determinative",
                    SignCategory::Phonetic => "phonetic",
                    SignCategory::Number => "number",
                    SignCategory::Other => "other",
                };
                sig.name_en.to_lowercase().contains(&pattern_lower)
                    || sig.code.as_str().contains(&pattern_lower)
                    || category_str.contains(&pattern_lower)
            })
            .cloned()
            .collect();
        Ok(results)
    }
}

/// Convenience function to create a sign database instance
pub fn create_sign_database() -> ModelResult<Box<dyn SignDatabase>> {
    let mut db = InMemorySignDatabase::new();
    db.load_sample_data();
    Ok(Box::new(db))
}

