use crate::debug_log;
use once_cell::sync::Lazy;
use regex::Regex;
use scraper::{Html, Selector};
use std::fs::File;
use std::io::Read;
use std::path::Path;
use zip::ZipArchive;

/// Represents a story entry extracted from the sommario
#[derive(Debug, Clone)]
pub struct StoryEntry {
    pub author: String,
    pub title: String,
    pub original_title: Option<String>,
}

/// Parse sommario HTML from EPUB archive
pub fn parse_sommario_from_epub<P: AsRef<Path>>(
    epub_path: P,
) -> Result<Vec<StoryEntry>, Box<dyn std::error::Error>> {
    let file = File::open(epub_path)?;
    let mut archive = ZipArchive::new(file)?;

    // Look for files that might contain the sommario (table of contents)
    let sommario_patterns = vec![
        "sommario",
        "indice",
        "toc",
        "content002", // Common in Italian EPUBs
        "contents",
        "index",
    ];

    let mut html_content = String::new();
    let mut found = false;

    for i in 0..archive.len() {
        let mut zip_file = archive.by_index(i)?;
        let file_name = zip_file.name().to_lowercase();

        // Check if file name contains any sommario pattern and is HTML
        if (file_name.ends_with(".html") || file_name.ends_with(".xhtml"))
            && sommario_patterns
                .iter()
                .any(|pattern| file_name.contains(pattern))
        {
            zip_file.read_to_string(&mut html_content)?;
            found = true;
            debug_log!("Found sommario HTML file: {}", zip_file.name());
            break;
        }
    }

    if !found {
        debug_log!("No sommario HTML file found in EPUB");
        return Ok(Vec::new());
    }

    parse_sommario_html(&html_content)
}

/// Parse HTML content to extract story entries
pub fn parse_sommario_html(html: &str) -> Result<Vec<StoryEntry>, Box<dyn std::error::Error>> {
    static AUTHOR_TITLE_REGEX: Lazy<Regex> = Lazy::new(|| {
        // Pattern: "Author: Title" with flexible whitespace
        // Handles &nbsp;, regular spaces, and various punctuation
        Regex::new(r"^([^:]{2,60})(?::|&nbsp;:|\s+:)\s*(.+)$").unwrap()
    });

    static AUTHOR_TITLE_BR_REGEX: Lazy<Regex> = Lazy::new(|| {
        // Pattern: "Author:<br/>Title" or similar
        Regex::new(r"^([^:]{2,60}):\s*<br\s*/?\s*>\s*(.+)$").unwrap()
    });

    let document = Html::parse_document(html);
    let mut entries = Vec::new();

    // Try multiple selector strategies
    let selectors = vec![
        "p.Sommario1 a", // Specific class for sommario
        "p.sommario a",  // Lowercase variant
        "div.toc a",     // TOC in div
        "p a",           // Generic paragraph links
        "li a",          // List items with links
    ];

    for selector_str in &selectors {
        if let Ok(selector) = Selector::parse(selector_str) {
            for element in document.select(&selector) {
                let text = element.text().collect::<String>();
                let clean_text = clean_html_entities(&text);

                debug_log!("Checking sommario text: '{}'", clean_text);

                // Try to parse author:title pattern
                if let Some(entry) = parse_story_entry(&clean_text) {
                    debug_log!("Extracted story: {} - {}", entry.author, entry.title);
                    entries.push(entry);
                }
            }

            // If we found entries with this selector, don't try others
            if !entries.is_empty() {
                debug_log!(
                    "Found {} entries using selector '{}'",
                    entries.len(),
                    selector_str
                );
                break;
            }
        }
    }

    // Also try parsing paragraphs directly (without links)
    if entries.is_empty() {
        debug_log!("No entries found via links, trying paragraph text");
        if let Ok(p_selector) = Selector::parse("p") {
            for element in document.select(&p_selector) {
                let inner_html = element.inner_html();
                let text = element.text().collect::<String>();
                let clean_text = clean_html_entities(&text);

                // Check for <br/> pattern in HTML
                if inner_html.contains("<br") {
                    if let Some(caps) = AUTHOR_TITLE_BR_REGEX.captures(&inner_html) {
                        if let (Some(author), Some(title)) = (caps.get(1), caps.get(2)) {
                            let author_clean = clean_html_entities(author.as_str().trim());
                            let title_clean = clean_html_entities(title.as_str().trim());

                            if !author_clean.is_empty() && !title_clean.is_empty() {
                                entries.push(StoryEntry {
                                    author: author_clean,
                                    title: title_clean,
                                    original_title: None,
                                });
                            }
                        }
                    }
                } else if let Some(entry) = parse_story_entry(&clean_text) {
                    entries.push(entry);
                }
            }
        }
    }

    debug_log!("Total stories extracted from sommario: {}", entries.len());
    Ok(entries)
}

/// Parse a single story entry from text
fn parse_story_entry(text: &str) -> Option<StoryEntry> {
    static AUTHOR_TITLE_REGEX: Lazy<Regex> =
        Lazy::new(|| Regex::new(r"^([^:]{2,60}):\s*(.+)$").unwrap());

    if let Some(caps) = AUTHOR_TITLE_REGEX.captures(text.trim()) {
        let author = caps.get(1)?.as_str().trim().to_string();
        let title_part = caps.get(2)?.as_str().trim().to_string();

        // Filter out non-story entries (like "Parte I", "Capitolo 1", etc.)
        if is_valid_story_entry(&author, &title_part) {
            return Some(StoryEntry {
                author,
                title: title_part,
                original_title: None,
            });
        }
    }

    None
}

/// Check if this looks like a real story entry (not a chapter/section marker)
fn is_valid_story_entry(author: &str, title: &str) -> bool {
    static INVALID_PATTERNS: Lazy<Regex> = Lazy::new(|| {
        Regex::new(
            r"(?i)^\s*(parte|capitolo|sezione|prefazione|introduzione|note|indice|appendice)\b",
        )
        .unwrap()
    });

    // Author should contain at least one letter and not be a section marker
    let has_letters = author.chars().any(|c| c.is_alphabetic());
    let not_invalid = !INVALID_PATTERNS.is_match(author) && !INVALID_PATTERNS.is_match(title);

    // Author should look like a name (contains spaces or capital letters)
    let looks_like_name =
        author.chars().filter(|c| c.is_uppercase()).count() >= 2 || author.contains(' ');

    has_letters && not_invalid && looks_like_name && !title.is_empty()
}

/// Clean HTML entities like &nbsp;, &quot;, etc.
fn clean_html_entities(text: &str) -> String {
    text.replace("&nbsp;", " ")
        .replace("&quot;", "\"")
        .replace("&apos;", "'")
        .replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&amp;", "&")
        .trim()
        .to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_parse_story_entry() {
        let entry = parse_story_entry("Isaac Asimov: Chissà come si divertivano");
        assert!(entry.is_some());
        let e = entry.unwrap();
        assert_eq!(e.author, "Isaac Asimov");
        assert_eq!(e.title, "Chissà come si divertivano");
    }

    #[test]
    fn test_invalid_entries() {
        assert!(parse_story_entry("Parte I: Introduzione").is_none());
        assert!(parse_story_entry("Capitolo 1: Il viaggio").is_none());
    }

    #[test]
    fn test_clean_html_entities() {
        assert_eq!(clean_html_entities("Test&nbsp;Text"), "Test Text");
        assert_eq!(clean_html_entities("&quot;Quote&quot;"), "\"Quote\"");
    }

    #[test]
    fn test_sommario_html_parsing() {
        let html = r#"
            <p class="Sommario1">
                <a>Isaac Asimov: The Last Question</a>
            </p>
            <p class="Sommario1">
                <a>Arthur C. Clarke: The Sentinel</a>
            </p>
        "#;

        let entries = parse_sommario_html(html).unwrap();
        assert_eq!(entries.len(), 2);
        assert_eq!(entries[0].author, "Isaac Asimov");
        assert_eq!(entries[0].title, "The Last Question");
    }
}
