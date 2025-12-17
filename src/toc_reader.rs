use crate::debug_log;
use once_cell::sync::Lazy;
use regex::Regex;
use std::fs::File;
use std::io::Read;
use std::path::Path;
use zip::ZipArchive;

/// Represents a single entry in the Table of Contents
#[derive(Debug, Clone)]
pub struct TocEntry {
    pub title: String,
    pub src: String,
    pub has_author_pattern: bool, // True if contains ":" pattern suggesting "Author: Title"
}

/// Parse TOC from EPUB file (reads toc.ncx)
pub fn parse_toc_from_epub<P: AsRef<Path>>(
    epub_path: P,
) -> Result<Vec<TocEntry>, Box<dyn std::error::Error>> {
    let file = File::open(epub_path)?;
    let mut archive = ZipArchive::new(file)?;

    // Find toc.ncx file in the archive
    let mut toc_content = String::new();
    let mut found = false;

    for i in 0..archive.len() {
        let mut zip_file = archive.by_index(i)?;
        let file_name = zip_file.name().to_string();

        if file_name.ends_with("toc.ncx") || file_name.ends_with(".ncx") {
            zip_file.read_to_string(&mut toc_content)?;
            found = true;
            debug_log!("Found TOC file: {}", file_name);
            break;
        }
    }

    if !found {
        debug_log!("No toc.ncx file found in EPUB");
        return Ok(Vec::new());
    }

    parse_ncx_content(&toc_content)
}

/// Parse NCX XML content to extract TOC entries
pub fn parse_ncx_content(ncx_content: &str) -> Result<Vec<TocEntry>, Box<dyn std::error::Error>> {
    static NAV_POINT_REGEX: Lazy<Regex> = Lazy::new(|| {
        // Match navPoint elements with their text and content
        Regex::new(
            r#"<navPoint[^>]*>.*?<text>([^<]+)</text>.*?<content\s+src="([^"]+)".*?</navPoint>"#,
        )
        .unwrap()
    });

    static AUTHOR_PATTERN_REGEX: Lazy<Regex> = Lazy::new(|| {
        // Detect "Author: Title" or "Author - Title" patterns
        Regex::new(r"^[^:]{2,60}:\s*.+$|^[^-]{2,60}\s+-\s+.+$").unwrap()
    });

    let mut entries = Vec::new();

    debug_log!("Parsing NCX content, length: {} bytes", ncx_content.len());

    // Clean up the content for easier parsing (remove newlines within tags)
    let cleaned_content = ncx_content.replace("\n", " ").replace("\r", "");

    for cap in NAV_POINT_REGEX.captures_iter(&cleaned_content) {
        if let (Some(text_match), Some(src_match)) = (cap.get(1), cap.get(2)) {
            let title = text_match.as_str().trim().to_string();
            let src = src_match.as_str().trim().to_string();
            let has_author_pattern = AUTHOR_PATTERN_REGEX.is_match(&title);

            debug_log!(
                "TOC entry: '{}' -> {} [author_pattern: {}]",
                title,
                src,
                has_author_pattern
            );

            entries.push(TocEntry {
                title,
                src,
                has_author_pattern,
            });
        }
    }

    debug_log!("Parsed {} TOC entries", entries.len());
    Ok(entries)
}

/// Check if TOC contains author patterns (suggesting anthology)
pub fn has_anthology_patterns(entries: &[TocEntry]) -> bool {
    if entries.is_empty() {
        return false;
    }

    // Count how many entries have author patterns
    let pattern_count = entries.iter().filter(|e| e.has_author_pattern).count();
    let total = entries.len();

    // If more than 30% have author patterns, likely an anthology
    let threshold = (total as f64 * 0.3) as usize;

    debug_log!(
        "Anthology check: {}/{} entries have author patterns (threshold: {})",
        pattern_count,
        total,
        threshold
    );

    pattern_count > threshold && pattern_count >= 3
}

/// Extract author and title from entry with pattern "Author: Title"
pub fn parse_author_title(entry_title: &str) -> Option<(String, String)> {
    static SPLIT_REGEX: Lazy<Regex> = Lazy::new(|| Regex::new(r"^([^:]{2,60}):\s*(.+)$").unwrap());

    if let Some(caps) = SPLIT_REGEX.captures(entry_title) {
        let author = caps.get(1)?.as_str().trim().to_string();
        let title = caps.get(2)?.as_str().trim().to_string();

        if !author.is_empty() && !title.is_empty() {
            return Some((author, title));
        }
    }

    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_parse_author_title() {
        assert_eq!(
            parse_author_title("Isaac Asimov: Chissà come si divertivano"),
            Some((
                "Isaac Asimov".to_string(),
                "Chissà come si divertivano".to_string()
            ))
        );

        assert_eq!(parse_author_title("Regular title without pattern"), None);
    }

    #[test]
    fn test_ncx_parsing() {
        let ncx_sample = r#"
            <navPoint id="p1">
                <navLabel><text>Isaac Asimov: First Story</text></navLabel>
                <content src="text/story1.html"/>
            </navPoint>
            <navPoint id="p2">
                <navLabel><text>Arthur C. Clarke: Second Story</text></navLabel>
                <content src="text/story2.html"/>
            </navPoint>
        "#;

        let entries = parse_ncx_content(ncx_sample).unwrap();
        assert_eq!(entries.len(), 2);
        assert!(entries[0].has_author_pattern);
        assert_eq!(entries[0].title, "Isaac Asimov: First Story");
    }
}
