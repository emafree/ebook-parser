use crate::books::ContentItem;
use crate::pages_item::MAX_LEN_FIRST_ROWS;
use fnv::FnvHashSet;
use once_cell::sync::Lazy;
use regex::RegexSet;
use std::collections::{HashMap, HashSet};
use std::hash::Hash;
use std::sync::Arc;

/// Categoria di pattern regex per filtraggio testo
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum FilterCategory {
    EmptyLine,
    PageNumber,
    ChapterIndicator,
    SpecialSection,
    SpecialSection2,
    SpecialSection3,
    NonAlphanumeric,
    Abbreviation,
    Ordinals,
}

/// Struttura per configurare le opzioni di filtro
#[derive(Debug, Clone, Default)]
pub struct FilterOptions {
    pub max_length: Option<usize>,
    pub enabled_categories: HashSet<FilterCategory>,
    pub custom_patterns: Vec<String>,
    pub allow_dup: bool,
}

impl FilterOptions {
    /// Restituisce le opzioni di filtro per i titoli
    #[inline]
    pub fn titles_filter() -> Self {
        // Utilizzo di un array e into_iter per la creazione più veloce del HashSet
        let categories = [
            FilterCategory::EmptyLine,
            FilterCategory::PageNumber,
            FilterCategory::ChapterIndicator,
            FilterCategory::SpecialSection,
            FilterCategory::SpecialSection2,
            FilterCategory::SpecialSection3,
            FilterCategory::NonAlphanumeric,
            FilterCategory::Abbreviation,
            FilterCategory::Ordinals,
        ]
        .into_iter()
        .collect();

        Self {
            max_length: None,
            enabled_categories: categories,
            custom_patterns: Vec::new(),
            allow_dup: false,
        }
    }

    /// Restituisce le opzioni di filtro per le prime righe
    #[inline]
    pub fn clean_for_first_rows() -> Self {
        // Utilizzo di un array e into_iter per la creazione più veloce del HashSet
        let categories = [
            FilterCategory::EmptyLine,
            FilterCategory::PageNumber,
            FilterCategory::ChapterIndicator,
            FilterCategory::NonAlphanumeric,
            FilterCategory::Abbreviation,
            FilterCategory::Ordinals,
        ]
        .into_iter()
        .collect();

        Self {
            max_length: Some(MAX_LEN_FIRST_ROWS),
            enabled_categories: categories,
            custom_patterns: Vec::new(),
            allow_dup: true,
        }
    }
}

/// Struttura che contiene pattern regex organizzati per categoria
pub struct FilterPatterns {
    categories: HashMap<FilterCategory, Vec<&'static str>>,
}

impl Default for FilterPatterns {
    fn default() -> Self {
        let mut categories = HashMap::with_capacity(9); // Pre-allocazione esatta

        categories.insert(FilterCategory::EmptyLine, vec![r"^\s*$"]);

        categories.insert(FilterCategory::PageNumber, vec![r"^\s*[0-9]+\s*$"]);

        categories.insert(
            FilterCategory::ChapterIndicator,
            vec![
                r"^\s*[0-9]+[\.: \t].*$",
                r"^\s*([IVXLCDM]+)\s*([\.\:\-].*)*\s*$",
            ],
        );

        categories.insert(FilterCategory::SpecialSection, vec![
            r"(?i)^\s*(parte|collana|colophon|frontespizio|cover|copertina|indice|not[ae]|editoriale|glossario|risvolto|dedica|avvertenza).*$",
            r"(?i)^\s*(editor[ie]|cronologia|prefazione|postfazione|introduzione|ringraziament[oi]|epigrafe|presentazione|prologo|epilogo)[ \t\.]*.*$",
            r"(?i)^\s*(appendic[ie]|premessa|riferiment[io]|conclusione)\s*$",
        ]);

        categories.insert(
            FilterCategory::SpecialSection2,
            vec![
                r"(?i)^\s*il libro\s*$",
                r"(?i)^\s*l.autore\s*$",
                r"(?i)^\s*seguici su\W*$",
            ],
        );

        categories.insert(
            FilterCategory::SpecialSection3,
            vec![
                r"(?i)\b(scena|atto|capitolo|figur[ae]|trama)\b",
                r"(?i)\b(dedica|personaggi|bibliografia|titolo|post scriptum)\b",
                r"(?i)\b(spa|srl|start|avvio)\b",
                r"(?i)\b(copyright|ebook|epub|e-book|edizion[ei]|sommario|outline)\b",
                r"(?i)^\b(appendic[ei]|fine|filmografia|bibliografia|biografia|opere|trama)\b",
                // questo è tipico dei vecchi urania
                r"(?i)\bvariet[Àa]\b",
                r"(?i)\bprofilo\b",
                r"^\s*\(.*\)\s*$",
            ],
        );

        categories.insert(FilterCategory::NonAlphanumeric, vec![r"(?i)^[^a-z0-9]*$"]);

        categories.insert(
            FilterCategory::Abbreviation,
            vec![r"(?i)^\s*(cap|chap)\s*[\.:]"],
        );

        categories.insert(FilterCategory::Ordinals, vec![
            r"(?i)^\s*(prim|second|terz|quart|quint)",
            r"(?i)^\s*(sest|settim|ottav|non|decim)",
            r"(?i)^\s*(undicesim|dodicesim|tredicesim|quattordicesim|quindicesim)",
            r"(?i)^\s*(sedicesim|diciassettesim|diciottesim|diciannovesim|ventesim)",
            r"(?i)^\s*(ventunesim|ventiduesim|ventitreesim|ventiquattresim|venticinquesim)",
            r"(?i)^\s*(ventiseiesim|ventisettesim|ventottesim|ventinovesim|trentesim)",
            r"(?i)^\s*(trentunesim|trentaduesim|trentatreesim|trentaquattresim|trentacinquesim)",
            r"(?i)^\s*(trentaseiesim|trentasettesim|trentottesim|trentanovesim|quarantesim)",
            r"(?i)^\s*(quarantunesim|quarantaduesim|quarantatreesim|quarantaquattresim|quarantacinquesim)",
            r"(?i)^\s*(quarantaseiesim|quarantasettesim|quarantottesim|quarantanovesim|cinquantesim)",
            r"^\s*[IVXLCDM]+\s*\n",
        ]);

        Self { categories }
    }
}

// Uso di Lazy per compilare le regex una sola volta
static FILTER_PATTERNS: Lazy<FilterPatterns> = Lazy::new(FilterPatterns::default);

// Cache per i RegexSet compilati in base alle opzioni di filtro
// Utilizziamo un Arc<RegexSet> per condividere i RegexSet compilati
type FilterCacheKey = (Vec<FilterCategory>, Vec<String>);
static REGEX_SET_CACHE: Lazy<dashmap::DashMap<FilterCacheKey, Arc<RegexSet>>> =
    Lazy::new(|| dashmap::DashMap::with_capacity(16));

/// Funzione per filtrare un vettore di ContentItem
pub fn vec_filter_by_text(vec_to_clean: &Vec<ContentItem>, options: &FilterOptions) -> Vec<usize> {
    // Otteniamo un RegexSet dalla cache o ne creiamo uno nuovo
    let regex_set = get_or_build_regex_set(options);
    let max_length = options.max_length;
    let allow_dup = options.allow_dup;

    // Se allow_dup è true, non serve il HashSet per tenere traccia degli elementi già visti
    if allow_dup {
        // Pre-allocazione del vettore risultato per evitare riallocazioni
        let mut result_indices = Vec::new();
        for (index, item) in vec_to_clean.iter().enumerate() {
            if max_length.map_or(true, |n| item.text.len() < n) && !regex_set.is_match(&item.text) {
                result_indices.push(index); // Aggiungiamo l'indice
            }
        }
        result_indices
    } else {
        // Calcolo della capacità stimata
        let estimated_capacity = (vec_to_clean.len() * 2 / 3).max(1);

        let mut seen_texts =
            FnvHashSet::with_capacity_and_hasher(estimated_capacity, Default::default());
        let mut unique_item_indices = Vec::with_capacity(estimated_capacity);

        for (index, item) in vec_to_clean.iter().enumerate() {
            if max_length.map_or(true, |n| item.text.len() < n) && !regex_set.is_match(&item.text) {
                // Lavoriamo con String intere nel HashSet
                if seen_texts.insert(item.text.clone()) {
                    unique_item_indices.push(index); // Aggiungiamo l'indice
                }
            }
        }
        unique_item_indices
    }
}

/// Restituisce un RegexSet dalla cache o ne costruisce uno nuovo
pub fn get_or_build_regex_set(options: &FilterOptions) -> Arc<RegexSet> {
    // Creiamo una chiave di cache a partire dalle opzioni
    let mut categories: Vec<FilterCategory> = options.enabled_categories.iter().cloned().collect();
    categories.sort_by_key(|&c| c as u8); // Ordiniamo per avere una chiave coerente

    let cache_key = (categories, options.custom_patterns.clone());

    // Proviamo a ottenere un RegexSet dalla cache
    if let Some(cached_set) = REGEX_SET_CACHE.get(&cache_key) {
        return cached_set.clone();
    }

    // Se non è in cache, costruiamo un nuovo RegexSet
    let new_set = Arc::new(build_regex_set(options));
    REGEX_SET_CACHE.insert(cache_key, new_set.clone());

    new_set
}

/// Costruisce un RegexSet in base alle opzioni di filtro
pub fn build_regex_set(options: &FilterOptions) -> RegexSet {
    let mut patterns = Vec::new();

    // Aggiungi pattern dalle categorie abilitate
    for category in &options.enabled_categories {
        if let Some(category_patterns) = FILTER_PATTERNS.categories.get(category) {
            patterns.extend(category_patterns.iter().copied());
        }
    }

    // Aggiungi pattern personalizzati
    patterns.extend(options.custom_patterns.iter().map(|s| s.as_str()));

    RegexSet::new(&patterns).expect("Compilazione RegexSet fallita")
}
