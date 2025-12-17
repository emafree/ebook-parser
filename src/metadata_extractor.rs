use crate::debug_log;
use lazy_static::lazy_static;
use regex::Regex;
use scraper::Html;
use std::fs::File;
use std::io::Read;
use std::path::Path;
use zip::ZipArchive;

lazy_static! {
    /// Pattern for publisher extraction
    static ref PUBLISHER_PATTERN_1: Regex =
        Regex::new(r"©\s*(?:\d{4})?\s*([A-Z][^\n\r]{2,60}(?:Editore|Edizioni|Publishing|Press|Books))").unwrap();

    static ref PUBLISHER_PATTERN_2: Regex =
        Regex::new(r"(?i)(?:editore|publisher|casa\s+editrice)[:\s]+([A-Z][^\n\r<]{2,60})").unwrap();

    static ref PUBLISHER_PATTERN_3: Regex =
        Regex::new(r"(?i)finito\s+di\s+stampare.*?per\s+conto\s+di\s+([A-Z][^\n\r<]{2,60})").unwrap();

    static ref PUBLISHER_PATTERN_4: Regex =
        Regex::new(r"(?i)pubblicato\s+da[:\s]+([A-Z][^\n\r<]{2,60})").unwrap();

    /// Pattern for ISBN
    static ref ISBN_PATTERN: Regex =
        Regex::new(r"ISBN[:\s-]*([0-9-]{10,17})").unwrap();

    /// Pattern for publication year
    static ref YEAR_PATTERN: Regex =
        Regex::new(r"©\s*(\d{4})").unwrap();

    /// Pattern for cover designer
    static ref COVER_PATTERN: Regex =
        Regex::new(r"(?i)(?:copertina|cover)[:\s]+([A-Z][^\n\r<]{2,60})").unwrap();

    /// Pattern for original title
    static ref ORIGINAL_TITLE_PATTERN: Regex =
        Regex::new(r"(?i)(?:titolo\s+originale|original\s+title)[:\s]+(.+?)(?:\n|$|<)").unwrap();
}

/// Metadata extracted from the book
#[derive(Debug, Default, Clone)]
pub struct BookMetadata {
    pub publisher: Option<String>,
    pub isbn: Option<String>,
    pub publication_year: Option<i32>,
    pub cover_designer: Option<String>,
    pub original_title: Option<String>,
}

/// Extract metadata from EPUB file
pub fn extract_metadata_from_epub<P: AsRef<Path>>(
    epub_path: P,
) -> Result<BookMetadata, Box<dyn std::error::Error>> {
    let file = File::open(epub_path)?;
    let mut archive = ZipArchive::new(file)?;

    let mut metadata = BookMetadata::default();

    // File patterns to look for
    let metadata_file_patterns = vec![
        "colophon",
        "copyright",
        "copy",
        "legal",
        "imprint",
        "frontmatter",
    ];

    for i in 0..archive.len() {
        let mut zip_file = archive.by_index(i)?;
        let file_name = zip_file.name().to_lowercase();

        // Check if this file might contain metadata
        if (file_name.ends_with(".html") || file_name.ends_with(".xhtml"))
            && metadata_file_patterns
                .iter()
                .any(|pattern| file_name.contains(pattern))
{
            let mut html_content = String::new();
            zip_file.read_to_string(&mut html_content)?;

            debug_log!("Found metadata file: {}", zip_file.name());

            // Extract all metadata from this file
            extract_metadata_from_html(&html_content, &mut metadata);

            // If we found most metadata, we can stop searching
            if metadata.publisher.is_some() && metadata.isbn.is_some() {
                debug_log!("Found sufficient metadata, stopping search");
                break;
            }
        }
    }

    debug_log!("Metadata extraction complete: {:?}", metadata);
    Ok(metadata)
}

/// Extract metadata from HTML content
fn extract_metadata_from_html(html: &str, metadata: &mut BookMetadata) {
    // Clean HTML for easier parsing
    let document = Html::parse_document(html);
    let text = document.root_element().text().collect::<String>();

    // Also get the raw HTML for pattern matching
    let combined_text = format!("{}\n{}", text, html);

    // Extract publisher
    if metadata.publisher.is_none() {
        metadata.publisher = extract_publisher(&combined_text);
    }

    // Extract ISBN
    if metadata.isbn.is_none() {
        metadata.isbn = extract_isbn(&combined_text);
    }

    // Extract publication year
    if metadata.publication_year.is_none() {
        metadata.publication_year = extract_year(&combined_text);
    }

    // Extract cover designer
    if metadata.cover_designer.is_none() {
        metadata.cover_designer = extract_cover_designer(&combined_text);
    }

    // Extract original title
    if metadata.original_title.is_none() {
        metadata.original_title = extract_original_title(&combined_text);
    }
}

/// Extract publisher name
fn extract_publisher(text: &str) -> Option<String> {
    let patterns = vec![
        &*PUBLISHER_PATTERN_1,
        &*PUBLISHER_PATTERN_2,
        &*PUBLISHER_PATTERN_3,
        &*PUBLISHER_PATTERN_4,
    ];

    for (i, pattern) in patterns.iter().enumerate() {
        if let Some(caps) = pattern.captures(text) {
            if let Some(m) = caps.get(1) {
                let publisher = clean_metadata_text(m.as_str());
                if is_valid_publisher(&publisher) {
                    debug_log!("Publisher found with pattern {}: '{}'", i + 1, publisher);
                    return Some(publisher);
                }
            }
        }
    }

    None
}

/// Extract ISBN
fn extract_isbn(text: &str) -> Option<String> {
    if let Some(caps) = ISBN_PATTERN.captures(text) {
        if let Some(m) = caps.get(1) {
            let isbn = m.as_str().replace("-", "").replace(" ", "");
            debug_log!("ISBN found: '{}'", isbn);
            return Some(isbn);
        }
    }
    None
}

/// Extract publication year
fn extract_year(text: &str) -> Option<i32> {
    if let Some(caps) = YEAR_PATTERN.captures(text) {
        if let Some(m) = caps.get(1) {
            if let Ok(year) = m.as_str().parse::<i32>() {
                // Sanity check: year should be reasonable
                if year >= 1900 && year <= 2100 {
                    debug_log!("Publication year found: {}", year);
                    return Some(year);
                }
            }
        }
    }
    None
}

/// Extract cover designer
fn extract_cover_designer(text: &str) -> Option<String> {
    if let Some(caps) = COVER_PATTERN.captures(text) {
        if let Some(m) = caps.get(1) {
            let designer = clean_metadata_text(m.as_str());
            if is_valid_name(&designer) {
                debug_log!("Cover designer found: '{}'", designer);
                return Some(designer);
            }
        }
    }
    None
}

/// Extract original title
fn extract_original_title(text: &str) -> Option<String> {
    if let Some(caps) = ORIGINAL_TITLE_PATTERN.captures(text) {
        if let Some(m) = caps.get(1) {
            let title = clean_metadata_text(m.as_str());
            if !title.is_empty() && title.len() > 2 {
                debug_log!("Original title found: '{}'", title);
                return Some(title);
            }
        }
    }
    None
}

/// Clean metadata text
fn clean_metadata_text(text: &str) -> String {
    text.trim()
        .replace("&nbsp;", " ")
        .replace("\n", " ")
        .replace("\r", "")
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .trim_end_matches(|c| c == ',' || c == ';' || c == '.')
        .to_string()
}

/// Validate publisher name
fn is_valid_publisher(publisher: &str) -> bool {
    // Must have at least one word
    if publisher.split_whitespace().count() == 0 {
        return false;
    }

    // Should contain typical publisher keywords or be capitalized
    let lower = publisher.to_lowercase();
    let valid_keywords = vec![
        "editore",
        "edizioni",
        "publishing",
        "press",
        "books",
        "casa",
        "group",
        "media",
        "ltd",
        "inc",
        "spa",
        "srl",
    ];

    let has_keyword = valid_keywords.iter().any(|kw| lower.contains(kw));
    let is_capitalized = publisher.chars().next().map_or(false, |c| c.is_uppercase());

    // Exclude common false positives
    let invalid_terms = vec!["tutti i diritti", "copyright", "isbn"];
    let not_invalid = !invalid_terms.iter().any(|term| lower.contains(term));

    (has_keyword || is_capitalized) && not_invalid && publisher.len() < 80
}

/// Validate if text looks like a person's name
fn is_valid_name(name: &str) -> bool {
    let word_count = name.split_whitespace().count();
    if word_count < 2 || word_count > 5 {
        return false;
    }

    // Should have capital letters
    let has_capitals = name.chars().any(|c| c.is_uppercase());

    // Shouldn't contain invalid patterns
    let lower = name.to_lowercase();
    let invalid = vec!["isbn", "copyright", "tutti", "diritti", "http"];
    let not_invalid = !invalid.iter().any(|term| lower.contains(term));

    has_capitals && not_invalid
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_extract_publisher() {
        let text = "© 2023 Mondadori Editore";
        let publisher = extract_publisher(text);
        assert!(publisher.is_some());
        assert!(publisher.unwrap().contains("Mondadori"));
    }

    #[test]
    fn test_extract_isbn() {
        let text = "ISBN: 978-88-04-12345-6";
        let isbn = extract_isbn(text);
        assert!(isbn.is_some());
        assert_eq!(isbn.unwrap(), "9788804123456");
    }

    #[test]
    fn test_extract_year() {
        let text = "© 2023 Publisher Name";
        let year = extract_year(text);
        assert_eq!(year, Some(2023));
    }

    #[test]
    fn test_clean_metadata_text() {
        assert_eq!(
            clean_metadata_text("  Test  Publisher  \n  Inc.  "),
            "Test Publisher Inc."
        );
    }

    #[test]
    fn test_is_valid_publisher() {
        assert!(is_valid_publisher("Mondadori Editore"));
        assert!(is_valid_publisher("Penguin Books"));
        assert!(!is_valid_publisher("Tutti i diritti riservati"));
        assert!(!is_valid_publisher("Copyright"));
    }

    #[test]
    fn test_extract_original_title() {
        let text = "Titolo originale: The Foundation";
        let title = extract_original_title(text);
        assert!(title.is_some());
        assert_eq!(title.unwrap(), "The Foundation");
    }
}
