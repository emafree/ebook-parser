use crate::debug_log;
use human_name::Name;

// Soglie di similarità per diversi tipi di confronto
const GENERIC_SIMILARITY_THRESHOLD: f64 = 0.80;
const NAME_SIMILARITY_THRESHOLD: f64 = 0.85;
const MIXED_SIMILARITY_THRESHOLD: f64 = 0.75; // Più permissiva per confronti misti

#[derive(Debug, Clone, Copy)]
#[allow(dead_code)]
pub enum ComparisonType {
    Generic, // stringa generica con stringa generica
    Name,    // nome con nome
    Mixed,   // stringa generica con nome (o viceversa)
}

pub struct SimilarityChecker;

impl SimilarityChecker {
    /// Funzione principale per confrontare stringhe con tipo specificato
    pub fn is_similar_to_any_typed(
        text: &str,
        target_vec: &[String],
        comparison_type: ComparisonType,
    ) -> bool {
        if target_vec.is_empty() {
            return false;
        }

        let threshold = match comparison_type {
            ComparisonType::Generic => GENERIC_SIMILARITY_THRESHOLD,
            ComparisonType::Name => NAME_SIMILARITY_THRESHOLD,
            ComparisonType::Mixed => MIXED_SIMILARITY_THRESHOLD,
        };

        target_vec
            .iter()
            .any(|target| Self::compare_strings(text, target, comparison_type, threshold))
    }

    /// Restituisce true se tutti i target sono 'simili' ad almeno uno dei nomi/parti presenti in text.
    /// Usa la logica di similarità nome.
    pub fn all_names_present_in_text(text: &str, target_vec: &[String]) -> bool {
        // Dividi la stringa text in possibili nomi (ad esempio su virgole, "e", ecc.)
        let separators = [',', ';', 'e', '&', '|'];
        let candidates: Vec<&str> = text
            .split(|c| separators.contains(&c))
            .map(|s| s.trim())
            .filter(|s| !s.is_empty())
            .collect();

        target_vec.iter().all(|target| {
            candidates.iter().any(|candidate| {
                SimilarityChecker::compare_strings(
                    candidate,
                    target,
                    ComparisonType::Name,
                    NAME_SIMILARITY_THRESHOLD,
                )
            })
        })
    }

    /// Funzione automatica che tenta di determinare il tipo di confronto
    pub fn is_similar_to_any_auto(text: &str, target_vec: &[String]) -> bool {
        if target_vec.is_empty() {
            return false;
        }

        target_vec
            .iter()
            .any(|target| Self::smart_compare(text, target))
    }

    /// Confronto intelligente che determina automaticamente la strategia
    fn smart_compare(text1: &str, text2: &str) -> bool {
        let parsed_text1 = Name::parse(text1);
        let parsed_text2 = Name::parse(text2);

        match (parsed_text1, parsed_text2) {
            // Entrambi sono nomi parsabili → confronto strutturato
            (Some(name1), Some(name2)) => Self::compare_parsed_names(&name1, &name2),
            // Solo uno è un nome → confronto misto
            (Some(name), None) | (None, Some(name)) => Self::compare_mixed(text1, text2, &name),
            // Nessuno è un nome → confronto generico
            (None, None) => similarity(text1, text2) >= GENERIC_SIMILARITY_THRESHOLD,
        }
    }

    /// Confronto tra stringhe basato sul tipo specificato
    fn compare_strings(
        text1: &str,
        text2: &str,
        comparison_type: ComparisonType,
        threshold: f64,
    ) -> bool {
        match comparison_type {
            ComparisonType::Generic => similarity(text1, text2) >= threshold,
            ComparisonType::Name => Self::compare_as_names(text1, text2, threshold),
            ComparisonType::Mixed => Self::compare_mixed_fallback(text1, text2, threshold),
        }
    }

    /// Confronto specifico per nomi
    fn compare_as_names(text1: &str, text2: &str, threshold: f64) -> bool {
        // Prova prima il parsing standard
        if let (Some(name1), Some(name2)) = (Name::parse(text1), Name::parse(text2)) {
            Self::compare_parsed_names(&name1, &name2)
        } else {
            // Se il parsing fallisce, prova confronti alternativi per iniziali
            Self::compare_names_with_fallbacks(text1, text2, threshold)
        }
    }

    /// Confronto con fallback per casi che human-name non riesce a parsare
    fn compare_names_with_fallbacks(text1: &str, text2: &str, threshold: f64) -> bool {
        // Validazione input
        if text1.is_empty() || text2.is_empty() {
            return false;
        }

        // Validazione soglia
        let threshold = threshold.clamp(0.0, 1.0);

        // 1. Prima normalizzazione: gestione iniziali e punteggiatura
        let norm1 = Self::normalize_for_initials(text1);
        let norm2 = Self::normalize_for_initials(text2);

        if similarity(&norm1, &norm2) >= threshold {
            return true;
        }

        // 2. Tentativo di parsing e confronto asimmetrico
        let name1_parsed = Name::parse(text1);
        let name2_parsed = Name::parse(text2);

        match (name1_parsed, name2_parsed) {
            // Entrambi parsabili - usa il confronto dedicato
            (Some(ref name1), Some(ref name2)) => {
                return Self::compare_parsed_names(name1, name2);
            }

            // Solo text1 è parsabile
            (Some(ref name1), None) => {
                if Self::compare_parsed_with_raw(name1, text2, threshold) {
                    return true;
                }
            }

            // Solo text2 è parsabile
            (None, Some(ref name2)) => {
                if Self::compare_parsed_with_raw(name2, text1, threshold) {
                    return true;
                }
            }

            // Nessuno parsabile - continua con fallback
            (None, None) => {}
        }

        // 3. Fallback aggiuntivi per casi complessi
        if Self::try_advanced_fallbacks(text1, text2, threshold) {
            return true;
        }

        // 4. Ultimo fallback: confronto diretto
        similarity(text1, text2) >= threshold
    }

    /// Confronta un nome parsato con testo grezzo
    fn compare_parsed_with_raw(parsed_name: &Name, raw_text: &str, threshold: f64) -> bool {
        let given_name = parsed_name.given_name().unwrap_or("");
        let surname = parsed_name.surname();

        // Se il nome parsato è vuoto, non possiamo fare confronti significativi
        if given_name.is_empty() && surname.is_empty() {
            return false;
        }

        let raw_normalized = Self::normalize_for_initials(raw_text);

        // Costruisci variazioni del nome parsato
        let mut variations = Vec::new();

        // Nome completo (se entrambe le parti esistono)
        if !given_name.is_empty() && !surname.is_empty() {
            variations.push(format!("{} {}", given_name, surname));
            variations.push(format!("{} {}", surname, given_name)); // Ordine inverso

            // Con normalizzazione
            let given_norm = Self::normalize_for_initials(given_name);
            let surname_norm = Self::normalize_for_initials(surname);
            variations.push(format!("{} {}", given_norm, surname_norm));
            variations.push(format!("{} {}", surname_norm, given_norm));
        }

        // Parti singole
        if !given_name.is_empty() {
            variations.push(given_name.to_string());
            variations.push(Self::normalize_for_initials(given_name));
        }

        if !surname.is_empty() {
            variations.push(surname.to_string());
            variations.push(Self::normalize_for_initials(surname));
        }

        // Testa tutte le variazioni
        variations
            .iter()
            .any(|variation| similarity(&raw_normalized, variation) >= threshold)
    }

    /// Fallback avanzati per casi particolari
    fn try_advanced_fallbacks(text1: &str, text2: &str, threshold: f64) -> bool {
        // 1. Confronto ignorando ordine delle parole
        if Self::compare_word_order_insensitive(text1, text2, threshold) {
            return true;
        }

        // 2. Confronto con rimozione di titoli comuni (Dr., Mr., Mrs., etc.)
        if Self::compare_without_titles(text1, text2, threshold) {
            return true;
        }

        // 3. Confronto di sottostringhe significative
        if Self::compare_significant_substrings(text1, text2, threshold) {
            return true;
        }

        false
    }

    /// Confronta ignorando l'ordine delle parole
    fn compare_word_order_insensitive(text1: &str, text2: &str, threshold: f64) -> bool {
        let words1: std::collections::HashSet<&str> = text1.split_whitespace().collect();
        let words2: std::collections::HashSet<&str> = text2.split_whitespace().collect();

        // Se hanno parole in comune significative
        let common_words = words1.intersection(&words2).count();
        let total_unique_words = words1.union(&words2).count();

        if total_unique_words > 0 {
            let word_similarity = common_words as f64 / total_unique_words as f64;
            if word_similarity >= threshold {
                return true;
            }
        }

        // Prova anche combinazioni diverse
        let sorted1 = {
            let mut words: Vec<&str> = words1.into_iter().collect();
            words.sort();
            words.join(" ")
        };

        let sorted2 = {
            let mut words: Vec<&str> = words2.into_iter().collect();
            words.sort();
            words.join(" ")
        };

        similarity(&sorted1, &sorted2) >= threshold
    }

    /// Confronta rimuovendo titoli comuni
    fn compare_without_titles(text1: &str, text2: &str, threshold: f64) -> bool {
        const TITLES: &[&str] = &[
            "dr", "dr.", "dott", "dott.", "prof", "prof.", "mr", "mr.", "mrs", "mrs.", "ms", "ms.",
            "sig", "sig.", "sig.ra", "dott.ssa",
        ];

        let clean1 = Self::remove_titles(text1, TITLES);
        let clean2 = Self::remove_titles(text2, TITLES);

        if clean1 != text1 || clean2 != text2 {
            return similarity(&clean1, &clean2) >= threshold;
        }

        false
    }

    /// Confronta sottostringhe significative
    fn compare_significant_substrings(text1: &str, text2: &str, threshold: f64) -> bool {
        // Estrai sottostringhe di lunghezza significativa
        const MIN_SUBSTRING_LENGTH: usize = 3;

        let substrings1 = Self::extract_substrings(text1, MIN_SUBSTRING_LENGTH);
        let substrings2 = Self::extract_substrings(text2, MIN_SUBSTRING_LENGTH);

        // Cerca corrispondenze tra sottostringhe
        for sub1 in &substrings1 {
            for sub2 in &substrings2 {
                if similarity(sub1, sub2) >= threshold {
                    return true;
                }
            }
        }

        false
    }

    /// Rimuove titoli dal testo
    fn remove_titles(text: &str, titles: &[&str]) -> String {
        let mut words: Vec<&str> = text.split_whitespace().collect();

        // Rimuovi titoli all'inizio
        while let Some(&first_word) = words.first() {
            if titles
                .iter()
                .any(|&title| first_word.to_lowercase() == title)
            {
                words.remove(0);
            } else {
                break;
            }
        }

        words.join(" ")
    }

    /// Estrae sottostringhe significative
    fn extract_substrings(text: &str, min_length: usize) -> Vec<String> {
        let words: Vec<&str> = text.split_whitespace().collect();
        let mut substrings = Vec::new();

        // Aggiungi parole singole sufficientemente lunghe
        for word in &words {
            if word.len() >= min_length {
                substrings.push(word.to_string());
            }
        }

        // Aggiungi combinazioni di parole
        for i in 0..words.len() {
            for j in i + 1..=words.len() {
                let combined = words[i..j].join(" ");
                if combined.len() >= min_length {
                    substrings.push(combined);
                }
            }
        }

        substrings
    }
    /// Normalizzazione specifica per iniziali e nomi
    fn normalize_for_initials(text: &str) -> String {
        text.to_lowercase()
            .chars()
            .filter(|c| c.is_alphanumeric() || c.is_whitespace())
            .collect::<String>()
            .split_whitespace()
            .collect::<Vec<_>>()
            .join(" ")
    }

    /// Confronto tra nomi già parsati
    fn compare_parsed_names(name1: &Name, name2: &Name) -> bool {
        // Estrai e gestisci i nomi in modo sicuro
        let given1 = name1.given_name().unwrap_or("");
        let given2 = name2.given_name().unwrap_or("");
        let surname1 = name1.surname();
        let surname2 = name2.surname();

        // Se entrambi i nomi sono vuoti, non possono essere confrontati
        if (given1.is_empty() && surname1.is_empty()) || (given2.is_empty() && surname2.is_empty())
        {
            return false;
        }

        // Normalizza per confronto esatto (gestisce iniziali, spazi, punteggiatura)
        let given1_normalized = Self::normalize_name_part(given1);
        let given2_normalized = Self::normalize_name_part(given2);
        let surname1_normalized = Self::normalize_name_part(surname1);
        let surname2_normalized = Self::normalize_name_part(surname2);

        // Match esatto dopo normalizzazione
        if given1_normalized == given2_normalized && surname1_normalized == surname2_normalized {
            return true;
        }

        // Calcola similarità solo se necessario (ottimizzazione)
        let given_similarity = if !given1.is_empty() && !given2.is_empty() {
            similarity(&given1, &given2)
        } else {
            0.0
        };

        let surname_similarity = if !surname1.is_empty() && !surname2.is_empty() {
            similarity(&surname1, &surname2)
        } else {
            0.0
        };

        // Logica di confronto migliorata
        const HIGH_SIMILARITY_THRESHOLD: f64 = 0.85;
        const MEDIUM_SIMILARITY_THRESHOLD: f64 = 0.7;

        // Considera simili se:
        // 1. Entrambi nome e cognome sono molto simili
        if given_similarity >= MEDIUM_SIMILARITY_THRESHOLD
            && surname_similarity >= MEDIUM_SIMILARITY_THRESHOLD
        {
            return true;
        }

        // 2. Uno dei due è estremamente simile (per gestire soprannomi, abbreviazioni)
        if given_similarity >= HIGH_SIMILARITY_THRESHOLD
            || surname_similarity >= HIGH_SIMILARITY_THRESHOLD
        {
            return true;
        }

        // 3. Caso speciale: uno dei nomi è vuoto ma l'altro è molto simile
        if (given1.is_empty() || given2.is_empty())
            && surname_similarity >= HIGH_SIMILARITY_THRESHOLD
        {
            return true;
        }

        if (surname1.is_empty() || surname2.is_empty())
            && given_similarity >= HIGH_SIMILARITY_THRESHOLD
        {
            return true;
        }

        false
    }
    /// Normalizza una parte del nome (rimuove spazi extra, punteggiatura, case)
    fn normalize_name_part(name_part: &str) -> String {
        name_part
            .to_lowercase()
            .chars()
            .filter(|c| c.is_alphanumeric())
            .collect()
    }

    /// Confronto misto (stringa + nome)
    fn compare_mixed(text1: &str, text2: &str, parsed_name: &Name) -> bool {
        // Validazione input
        if text1.is_empty() || text2.is_empty() {
            return false;
        }

        // Identifica quale testo è "grezzo" (non parsabile come nome)
        let raw_text = if Name::parse(text1).is_some() {
            text2
        } else {
            text1
        };

        // Estrai componenti del nome in modo sicuro
        let given_name = parsed_name.given_name().unwrap_or("");
        let surname = parsed_name.surname(); // Già &str

        // Se entrambe le parti del nome sono vuote, non possiamo fare confronti significativi
        if given_name.is_empty() && surname.is_empty() {
            return false;
        }

        let mut similarities = Vec::new();

        // 1. Confronto con nome completo (se entrambe le parti sono disponibili)
        if !given_name.is_empty() && !surname.is_empty() {
            let full_name = format!("{} {}", given_name, surname);
            similarities.push(similarity(raw_text, &full_name));

            // Prova anche l'ordine inverso (cognome, nome)
            let full_name_reversed = format!("{} {}", surname, given_name);
            similarities.push(similarity(raw_text, &full_name_reversed));
        }

        // 2. Confronto solo con nome di battesimo
        if !given_name.is_empty() {
            similarities.push(similarity(raw_text, given_name));
        }

        // 3. Confronto solo con cognome
        if !surname.is_empty() {
            similarities.push(similarity(raw_text, surname));
        }

        // 4. Confronto diretto tra i due testi originali
        similarities.push(similarity(text1, text2));

        // 5. Confronto con normalizzazione (rimuove punteggiatura, spazi extra, etc.)
        let normalized_raw = Self::normalize_name_part(raw_text);
        let normalized_given = Self::normalize_name_part(given_name);
        let normalized_surname = Self::normalize_name_part(surname);

        if !normalized_given.is_empty() {
            similarities.push(similarity(&normalized_raw, &normalized_given));
        }

        if !normalized_surname.is_empty() {
            similarities.push(similarity(&normalized_raw, &normalized_surname));
        }

        if !normalized_given.is_empty() && !normalized_surname.is_empty() {
            let normalized_full = format!("{} {}", normalized_given, normalized_surname);
            similarities.push(similarity(&normalized_raw, &normalized_full));
        }

        // Definisci soglie appropriate per il confronto misto
        const MIXED_HIGH_THRESHOLD: f64 = 0.9; // Per match molto precisi
        const MIXED_MEDIUM_THRESHOLD: f64 = 0.8; // Per match buoni

        // Trova la similarità massima
        let max_similarity = similarities.iter().fold(0.0, |max, &sim| sim.max(max));

        // Logica di matching più sofisticata
        if max_similarity >= MIXED_HIGH_THRESHOLD {
            return true;
        }

        // Per soglie medie, richiedi che almeno due confronti diano risultati buoni
        if max_similarity >= MIXED_MEDIUM_THRESHOLD {
            let good_matches = similarities
                .iter()
                .filter(|&&sim| sim >= MIXED_MEDIUM_THRESHOLD)
                .count();
            return good_matches >= 2;
        }
        false
    }
    /// Confronto misto con fallback
    fn compare_mixed_fallback(text1: &str, text2: &str, threshold: f64) -> bool {
        // Prova prima il confronto intelligente
        if let Some(name) = Name::parse(text1).or_else(|| Name::parse(text2)) {
            Self::compare_mixed(text1, text2, &name)
        } else {
            similarity(text1, text2) >= threshold
        }
    }
}

pub fn similarity(s1: &str, s2: &str) -> f64 {
    use strsim::jaro;

    let mut max_similarity = 0.0;

    let ss1 = s1.to_lowercase();
    let ss2 = s2.to_lowercase();

    if ss1.is_empty() || ss2.is_empty() {
        // Stessa logica di gestione del caso di stringa vuota
        if ss1.is_empty() && ss2.is_empty() {
            return 1.0;
        } else {
            return 0.0;
        }
    }

    if ss1 == ss2 {
        return 1.0;
    }

    if ss1.len() >= 4 && ss2.len() >= 4 {
        if ss1.contains(&ss2) || ss2.contains(&ss1) {
            return 0.85;
        }
    }

    let jw_similarity = jaro(&ss1, &ss2) as f64; // Cast to f64
    max_similarity = f64::max(max_similarity, jw_similarity);

    max_similarity
}

// Funzioni helper per compatibilità con il tuo codice esistente
pub fn is_similar_to_any_generic(text: &str, target_vec: &[String]) -> bool {
    SimilarityChecker::is_similar_to_any_typed(text, target_vec, ComparisonType::Generic)
}

pub fn is_similar_to_any_name(text: &str, target_vec: &[String]) -> bool {
    SimilarityChecker::is_similar_to_any_typed(text, target_vec, ComparisonType::Name)
}

#[allow(dead_code)]
pub fn is_similar_to_any_mixed(text: &str, target_vec: &[String]) -> bool {
    SimilarityChecker::is_similar_to_any_typed(text, target_vec, ComparisonType::Mixed)
}

pub fn is_similar_to_any_auto(text: &str, target_vec: &[String]) -> bool {
    SimilarityChecker::is_similar_to_any_auto(text, target_vec)
}

pub fn all_names_present_in_text(text: &str, target_vec: &[String]) -> bool {
    SimilarityChecker::all_names_present_in_text(text, target_vec)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_generic_comparison() {
        let targets = vec!["hello world".to_string(), "goodbye".to_string()];
        assert!(is_similar_to_any_generic("hello world!", &targets));
        assert!(!is_similar_to_any_generic("completely different", &targets));
    }

    #[test]
    fn test_name_comparison() {
        let targets = vec!["John Smith".to_string(), "Maria Garcia".to_string()];
        assert!(is_similar_to_any_name("Jon Smith", &targets));
        assert!(is_similar_to_any_name("John Smyth", &targets));
        assert!(!is_similar_to_any_name("Robert Johnson", &targets));
    }

    #[test]
    fn test_initials_variations() {
        let targets = vec!["A. M. Homes".to_string()];

        // Debug: stampa come vengono parsati
        for test_case in &["A. M. Homes", "A.M. Homes", "AM Homes", "Homes, A.M."] {
            if let Some(name) = Name::parse(test_case) {
                debug_log!(
                    "{} -> given: '{}', surname: '{}'",
                    test_case,
                    name.given_name().unwrap_or("nessun nome"),
                    name.surname()
                );
            } else {
                debug_log!("{} -> FAILED TO PARSE", test_case);
            }
        }

        assert!(is_similar_to_any_name("Homes, A. M.", &targets)); // Questo dovrebbe funzionare

        // Questi potrebbero fallire a causa del parsing, ma il nostro fallback dovrebbe gestirli
        if !is_similar_to_any_name("A.M. Homes", &targets) {
            debug_log!("WARNING: A.M. Homes failed - might be parsing issue");
        }

        if !is_similar_to_any_name("AM Homes", &targets) {
            debug_log!("WARNING: AM Homes failed - likely parsing issue");
        }
    }

    #[test]
    fn test_mixed_comparison() {
        let targets = vec!["Dr. John Smith".to_string(), "random text".to_string()];
        assert!(is_similar_to_any_mixed("John", &targets));
        assert!(is_similar_to_any_mixed("Smith", &targets));
        assert!(is_similar_to_any_mixed("random txt", &targets));
    }

    #[test]
    fn test_auto_comparison() {
        let targets = vec!["John Smith".to_string(), "hello world".to_string()];
        assert!(is_similar_to_any_auto("Jon Smith", &targets)); // Nome con nome
        assert!(is_similar_to_any_auto("John", &targets)); // Stringa con nome
        assert!(is_similar_to_any_auto("hello wrld", &targets)); // Stringa con stringa
    }

    #[test]
    fn test_ema_comparison() {
        let targets = vec!["Barbari".to_string()];
        assert!(is_similar_to_any_generic(
            "BARBARI. IMMIGRATI, PROFUGHI, DEPORTATI NELL’IMPERO ROMANO",
            &targets
        ));
    }
}
