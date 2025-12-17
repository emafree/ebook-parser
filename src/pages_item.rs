use crate::books::ContentItem;
use crate::debug_log;
use crate::similarity_system::is_similar_to_any_auto;
use crate::similarity_system::is_similar_to_any_generic;
use crate::similarity_system::is_similar_to_any_name;
use scraper::ElementRef;

pub const MAX_LEN_FIRST_ROWS: usize = 60;

// BookType enum for determining row limits
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BookType {
    Novel,
    Anthology,
    Collection,
    Unknown,
}

impl Default for BookType {
    fn default() -> Self {
        BookType::Unknown
    }
}

/// Get dynamic row limit based on book type
pub fn get_row_limit(book_type: &BookType) -> Option<usize> {
    match book_type {
        BookType::Novel => Some(100),      // Novels need fewer rows
        BookType::Anthology => None,       // No limit for anthologies
        BookType::Collection => Some(200), // Reasonable limit for collections
        BookType::Unknown => Some(150),    // Conservative default for unknown types
    }
}

//// Verifica se titolo e autore soddisfano i criteri iniziali
//pub fn check_title_and_author(titolo: &str, autore: &str) -> bool {
//    true
//}

// Crea un ContentItem dai dati estratti
pub fn create_content_item<'a>(
    _elem: scraper::ElementRef<'a>,
    text: String,
    position: usize,
) -> Option<ContentItem> {
    // Crea ContentItem
    Some(ContentItem {
        text,
        position,
        ..ContentItem::default()
    })
}

/// Trova gli indici di autore e titolo in una lista di ContentItem
pub fn find_author_title_indices(
    items: &[ContentItem],
    titolo: &[String],
    autori: &[String],
) -> Option<(usize, usize)> {
    // Validazione input base
    if items.len() < 2 {
        debug_log!("FAIL: Meno di 2 elementi nella lista");
        return None;
    }

    // Validazione titolo singolo
    if titolo.len() != 1 {
        debug_log!("FAIL: titolo.len() = {} (deve essere 1)", titolo.len());
        return None;
    }

    // Validazione autori non vuoti
    if autori.is_empty() {
        debug_log!("FAIL: Lista autori vuota");
        return None;
    }

    // Debug output
    debug_log!("=== RICERCA AUTORE-TITOLO ===");
    debug_log!("Target titolo: \"{:?}\"", titolo);
    debug_log!("Target autori: {:?}", autori);
    debug_log!("Items da analizzare:");
    for (i, item) in items.iter().enumerate() {
        debug_log!("  [{}]: \"{}\"", i, item.text);
    }
    debug_log!("==============================");

    // Funzione per il matching degli autori (semplificata)
    let is_author_match = |text: &str| -> bool {
        let match_result = is_similar_to_any_name(text, autori);
        debug_log!("  ✓ AUTHOR MATCH: \"{}\" trovato nella lista autori", text);
        match_result
    };

    // Funzione migliorata per il matching del titolo
    let is_title_match = |text: &str| -> bool {
        let match_result = is_similar_to_any_generic(text, titolo);
        debug_log!("  ✓ TITLE MATCH: \"{}\" ~ \"{:?}\"", text, titolo);
        match_result
    };

    // Ricerca con finestra scorrevole migliorata
    let result = items.windows(2).enumerate().find_map(|(i, window)| {
        let item0_text = window[0].text.trim();
        let item1_text = window[1].text.trim();
        //
        debug_log!("\n--- Analizzando coppia [{}]-[{}] ---", i, i + 1);
        debug_log!("  Item {}: \"{}\"", i, item0_text);
        debug_log!("  Item {}: \"{}\"", i + 1, item1_text);

        // Scenario 1: item0 è autore, item1 è titolo
        if is_author_match(item0_text) && is_title_match(item1_text) {
            debug_log!("  ✅ MATCH SCENARIO 1: Autore[{}] + Titolo[{}]", i, i + 1);
            return Some((i, i + 1));
        }

        // Scenario 2: item0 è titolo, item1 è autore
        if is_title_match(item0_text) && is_author_match(item1_text) {
            debug_log!("  ✅ MATCH SCENARIO 2: Titolo[{}] + Autore[{}]", i, i + 1);
            return Some((i + 1, i)); // Ritorna (autore_idx, titolo_idx)
        }
        debug_log!("  ❌ Nessun match per questa coppia");
        None
    });

    match result {
        Some((author_idx, title_idx)) => {
            debug_log!("\n🎯 RISULTATO FINALE:");
            debug_log!(
                "  Autore trovato all'indice {}: \"{}\"",
                author_idx,
                items[author_idx].text
            );
            debug_log!(
                "  Titolo trovato all'indice {}: \"{}\"",
                title_idx,
                items[title_idx].text
            );
        }
        None => {
            debug_log!("\n❌ NESSUN MATCH TROVATO");
        }
    }

    result
}

pub fn collapse_whitespace(
    content_items: &mut Vec<ContentItem>,
    in_place: bool,
) -> Vec<ContentItem> {
    // Funzione helper per collassare spazi bianchi in un singolo spazio
    fn collapse(text: &str) -> String {
        text.split_whitespace().collect::<Vec<_>>().join(" ")
    }

    if in_place {
        // Modifica il vettore in-place
        for item in content_items.iter_mut() {
            item.text = collapse(&item.text);
        }
        content_items.clone() // Ritorna il riferimento (opzionale)
    } else {
        // Restituisce un nuovo Vec<ContentItem> con testi modificati
        content_items
            .iter()
            .map(|item| ContentItem {
                text: collapse(&item.text),
                ..item.clone()
            })
            .collect()
    }
}

// Funzione ottimizzata per estrarre il testo pulito da un elemento HTML
// Focalizzata sulle prestazioni per chiamate frequenti
pub fn extract_clean_text(element: &ElementRef) -> String {
    // Ottieni il testo grezzo dall'elemento
    let raw_text = element.text().collect::<Vec<_>>().join("");

    // Versione ottimizzata per la velocità
    let mut result = String::with_capacity(raw_text.len());
    let mut last_was_whitespace = true; // Inizia come true per trimmare all'inizio

    for c in raw_text.chars() {
        // Salta caratteri di controllo e caratteri speciali di formattazione
        if (c.is_control() && c != '\n' && c != '\r') || c == '\u{00AD}' || is_special_formatting(c)
        {
            //        if c.is_control() || c == '\u{00AD}' || is_special_formatting(c) {
            continue;
        }

        // Converte newline in spazio
        let c = if c == '\n' || c == '\r' { ' ' } else { c };

        // Gestisci lo spazio
        if c.is_whitespace() {
            if !last_was_whitespace {
                // Aggiungi un solo spazio
                result.push(' ');
                last_was_whitespace = true;
            }
        } else {
            // Aggiungi carattere normale
            result.push(c);
            last_was_whitespace = false;
        }
    }

    // Trim finale (rimuovi spazio finale se presente)
    if result.ends_with(' ') {
        result.pop();
    }
    if result.len() >= MAX_LEN_FIRST_ROWS {
        return "".to_string();
    }
    result
}

// Identifica caratteri speciali di formattazione che dovrebbero essere rimossi
#[inline]
fn is_special_formatting(c: char) -> bool {
    // Hyphen caratteri
    c == '\u{00AD}' || // Soft hyphen (shy)
    c == '\u{2010}' || // Hyphen
    c == '\u{2011}' || // Non-breaking hyphen
    c == '\u{2027}' || // Hyphenation point
    c == '\u{2043}' || // Hyphen bullet

    // Zero-width caratteri
    c == '\u{200B}' || // Zero width space
    c == '\u{200C}' || // Zero width non-joiner
    c == '\u{200D}' || // Zero width joiner
    c == '\u{FEFF}' || // Zero width no-break space

    // Altri caratteri di formattazione invisibili
    c == '\u{200E}' || // Left-to-right mark
    c == '\u{200F}' || // Right-to-left mark
    c == '\u{202A}' || // Left-to-right embedding
    c == '\u{202B}' || // Right-to-left embedding
    c == '\u{202C}' || // Pop directional formatting
    c == '\u{202D}' || // Left-to-right override
    c == '\u{202E}' || // Right-to-left override
    c == '\u{2060}' || // Word joiner
    c == '\u{2061}' || // Function application
    c == '\u{2062}' || // Invisible times
    c == '\u{2063}' || // Invisible separator
    c == '\u{2064}' // Invisible plus
}

/// Trova l'indice dell'eventuale traduttore
/// Se il traduttore figura nella lista degli autori (come a volte capita), deve essere eliminato dalla lista degli autori
pub fn remove_translator(
    items: &[ContentItem],
    _titolo: &[String],
    autori: &[String],
) -> Option<Vec<String>> {
    let search_phrases = vec!["traduzione".to_string(), "tradotto".to_string()];

    // Validazione input base
    if items.len() < 2 {
        debug_log!("FAIL: Meno di 2 elementi nella lista");
        return None;
    }

    // Validazione autori non vuoti
    if autori.is_empty() {
        debug_log!("FAIL: Lista autori vuota");
        return None;
    }
    //
    debug_log!("==============================");
    debug_log!("autori: {:?}", autori);
    debug_log!("==============================");
    for (i, item) in items.iter().enumerate() {
        debug_log!("#{}: {:?}", i, item.text);
    }

    let filtered_texts: Vec<String> = items
        .iter()
        .filter_map(|item| {
            let text_lower = item.text.to_lowercase();
            let first_match_index = search_phrases
                .iter()
                .find_map(|phrase_lower| text_lower.find(phrase_lower));

            if let Some(start_index) = first_match_index {
                Some(item.text[start_index..].to_string())
            } else {
                None
            }
        })
        .collect();
    debug_log!("==============================");
    debug_log!("filtered_texts: {:?}", filtered_texts);

    let remaining_autori: Vec<String> = autori
        .iter()
        .filter(|autore_str| !is_similar_to_any_auto(autore_str, &filtered_texts))
        .map(|autore_str| autore_str.clone())
        .collect();

    debug_log!("==============================");
    debug_log!("remaining_autori: {:?}", remaining_autori);

    Some(remaining_autori)
}
