use crate::debug_log;
use lazy_static::lazy_static;
use regex::Regex;
use scraper::{Html, Selector};
use std::collections::HashMap;
use std::fs::File;
use std::io::Read;
use std::path::Path;
use zip::ZipArchive;

lazy_static! {
    /// Pattern 1: "Traduzione di:" followed by name in next paragraph
    static ref TRANSLATOR_PATTERN_1: Regex =
        Regex::new(r"(?i)traduzione\s+di[:\s]*\n\s*([A-Z][^\n]+)").unwrap();

    /// Pattern 2: "Traduzione di:<br/>NAME"
    static ref TRANSLATOR_PATTERN_2: Regex =
        Regex::new(r"(?i)traduzione\s+di[:\s]*<br\s*/?\s*>([^\n<]+)").unwrap();

    /// Pattern 3: "Traduzione di: NAME" (same line)
    static ref TRANSLATOR_PATTERN_3: Regex =
        Regex::new(r"(?i)traduzione\s+di[:\s]+([A-Z][A-Z\s\.]+?)(?:\n|$|</|,)").unwrap();

    /// Pattern 4: Variants like "Traduttore:", "tradotto da", etc.
    static ref TRANSLATOR_PATTERN_4: Regex =
        Regex::new(r"(?i)(traduttore|tradotto\s+da)[:\s]+([A-Z][^\n<,.]{2,50})").unwrap();

    /// Pattern 5: Catch any capitalized name after translation keywords
    static ref TRANSLATOR_PATTERN_5: Regex =
        Regex::new(r"(?i)(?:traduzione|tradotto|translator)[:\s]+(?:di|da|by)?[:\s]*([A-Z][a-z]+(?:\s+[A-Z][a-z]+)+)").unwrap();
}

/// Extract translator from HTML content
pub fn extract_translator_from_html(html: &str) -> Option<String> {
    debug_log!(
        "Extracting translator from HTML (length: {} bytes)",
        html.len()
    );

    // Try patterns in order of specificity
    let patterns = vec![
        &*TRANSLATOR_PATTERN_1,
        &*TRANSLATOR_PATTERN_2,
        &*TRANSLATOR_PATTERN_3,
        &*TRANSLATOR_PATTERN_4,
        &*TRANSLATOR_PATTERN_5,
    ];

    for (i, pattern) in patterns.iter().enumerate() {
        if let Some(caps) = pattern.captures(html) {
            // Get the last capture group (translator name)
            if let Some(translator_match) = caps.get(caps.len() - 1) {
                let translator = clean_translator_name(translator_match.as_str());
                if !translator.is_empty() {
                    debug_log!("Translator found with pattern {}: '{}'", i + 1, translator);
                    return Some(translator);
                }
            }
        }
    }

    // Try parsing structured HTML
    if let Some(translator) = extract_translator_from_structured_html(html) {
        debug_log!("Translator found via structured HTML: '{}'", translator);
        return Some(translator);
    }

    debug_log!("No translator found in HTML");
    None
}

/// Extract translator from structured HTML (paragraphs, divs, etc.)
fn extract_translator_from_structured_html(html: &str) -> Option<String> {
    let document = Html::parse_document(html);

    // Look for paragraphs or divs containing translation info
    let selectors_to_try = vec!["p", "div", "span"];

    for selector_str in selectors_to_try {
        if let Ok(selector) = Selector::parse(selector_str) {
            let elements: Vec<_> = document.select(&selector).collect();

            for (i, element) in elements.iter().enumerate() {
                let text = element.text().collect::<String>();
                let lower_text = text.to_lowercase();

                // Check if this element contains translation keywords
                if lower_text.contains("traduzione")
                    || lower_text.contains("tradotto")
                    || lower_text.contains("traduttore")
                {
                    debug_log!("Found translation keyword in element: '{}'", text.trim());

                    // Case 1: Translation info is in this element
                    if let Some(translator) = extract_translator_from_text(&text) {
                        return Some(translator);
                    }

                    // Case 2: Translator name is in the next element
                    if i + 1 < elements.len() {
                        let next_text = elements[i + 1].text().collect::<String>();
                        if let Some(translator) = extract_name_from_text(&next_text) {
                            debug_log!("Translator found in next element: '{}'", translator);
                            return Some(translator);
                        }
                    }
                }
            }
        }
    }

    None
}

/// Extract translator from plain text
fn extract_translator_from_text(text: &str) -> Option<String> {
    let patterns = vec![
        &*TRANSLATOR_PATTERN_3,
        &*TRANSLATOR_PATTERN_4,
        &*TRANSLATOR_PATTERN_5,
    ];

    for pattern in patterns {
        if let Some(caps) = pattern.captures(text) {
            if let Some(m) = caps.get(caps.len() - 1) {
                let translator = clean_translator_name(m.as_str());
                if !translator.is_empty() {
                    return Some(translator);
                }
            }
        }
    }

    None
}

/// Extract a capitalized name from text (used when translator is in next paragraph)
fn extract_name_from_text(text: &str) -> Option<String> {
    lazy_static! {
        static ref NAME_PATTERN: Regex = Regex::new(r"^([A-Z][a-z]+(?:\s+[A-Z][a-z]+)+)").unwrap();
    }

    let trimmed = text.trim();
    if let Some(caps) = NAME_PATTERN.captures(trimmed) {
        if let Some(name) = caps.get(1) {
            let cleaned = clean_translator_name(name.as_str());
            if is_valid_name(&cleaned) {
                return Some(cleaned);
            }
        }
    }

    None
}

/// Clean and normalize translator name
fn clean_translator_name(name: &str) -> String {
    name.trim()
        .replace("&nbsp;", " ")
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
}

/// Check if a name looks valid (not a common false positive)
fn is_valid_name(name: &str) -> bool {
    // Must have at least 2 words
    let word_count = name.split_whitespace().count();
    if word_count < 2 {
        return false;
    }

    // Shouldn't contain common false positives
    let lower = name.to_lowercase();
    let invalid_terms = vec![
        "tutti i diritti",
        "tutti diritti",
        "copyright",
        "edizioni",
        "editore",
        "casa editrice",
        "isbn",
    ];

    for term in invalid_terms {
        if lower.contains(term) {
            return false;
        }
    }

    true
}

/// Extract translators from all story HTML files in an EPUB
pub fn extract_translators_from_epub<P: AsRef<Path>>(
    epub_path: P,
) -> Result<HashMap<String, String>, Box<dyn std::error::Error>> {
    let file = File::open(epub_path)?;
    let mut archive = ZipArchive::new(file)?;

    let mut translators = HashMap::new();

    for i in 0..archive.len() {
        let mut zip_file = archive.by_index(i)?;
        let file_name = zip_file.name().to_string();

        // Process HTML/XHTML files in text or content directories
        if (file_name.ends_with(".html") || file_name.ends_with(".xhtml"))
            && (file_name.contains("text/") || file_name.contains("content/"))
        {
            let mut html_content = String::new();
            zip_file.read_to_string(&mut html_content)?;

            if let Some(translator) = extract_translator_from_html(&html_content) {
                translators.insert(file_name.clone(), translator);
                debug_log!(
                    "Translator mapping: {} -> {}",
                    file_name,
                    translators[&file_name]
                );
            }
        }
    }

    debug_log!("Found translators in {} files", translators.len());
    Ok(translators)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_extract_translator_pattern_3() {
        let html = "Traduzione di: Gianni Montanari";
        let result = extract_translator_from_html(html);
        assert!(result.is_some());
        assert!(result.unwrap().contains("Gianni Montanari"));
    }

    #[test]
    fn test_extract_translator_pattern_2() {
        let html = "Traduzione di:<br/>Gianni Montanari";
        let result = extract_translator_from_html(html);
        assert!(result.is_some());
    }

    #[test]
    fn test_clean_translator_name() {
        assert_eq!(
            clean_translator_name("  Gianni  Montanari  "),
            "Gianni Montanari"
        );
        assert_eq!(
            clean_translator_name("Gianni&nbsp;Montanari"),
            "Gianni Montanari"
        );
    }

    #[test]
    fn test_is_valid_name() {
        assert!(is_valid_name("Gianni Montanari"));
        assert!(is_valid_name("Maria Luisa Balsamo"));
        assert!(!is_valid_name("Copyright"));
        assert!(!is_valid_name("Tutti I Diritti Riservati"));
    }

    #[test]
    fn test_extract_from_structured_html() {
        let html = r#"
            <p>Traduzione di:</p>
            <p>Gianni Montanari</p>
        "#;
        let result = extract_translator_from_html(html);
        assert!(result.is_some());
    }
}
