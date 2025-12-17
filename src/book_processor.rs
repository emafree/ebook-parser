use crate::books::{BookUserData, ContentUserData, EpubFile, Roles};
use crate::debug_log;
use crate::metadata_extractor::extract_metadata_from_epub;
use crate::pages_item::BookType;
use crate::sommario_parser::parse_sommario_from_epub;
use crate::translator_extractor::extract_translators_from_epub;
use std::collections::HashMap;

/// Process an EPUB file and populate complete BookUserData
pub fn process_epub(epub: &EpubFile) -> Result<BookUserData, Box<dyn std::error::Error>> {
    debug_log!("========== PROCESSING EPUB ==========");
    debug_log!("File: {:?}", epub.filename);
    debug_log!("Type: {:?}", epub.book_type);
    debug_log!("Filter Code: {}", epub.filter_code);

    // Extract metadata (publisher, ISBN, etc.)
    let metadata = extract_metadata_from_epub(&epub.filename).unwrap_or_default();

    debug_log!("Metadata extracted: {:?}", metadata);

    // Create base BookUserData
    let mut book_data = BookUserData {
        name: epub.titolo.first().cloned().unwrap_or_default(),
        publisher: metadata.publisher,
        publication_date: metadata.publication_year.map(|y| y as i64),
        original_title: metadata.original_title.clone(),
        file_link: Some(epub.filename.to_string_lossy().to_string()),
        tags: vec![format!("{:?}", epub.book_type)],
        people: vec![],
        contents: vec![],
        acquisition_date: None,
        last_modified_date: None,
    };

    // Add authors to people list
    for author in &epub.autore {
        book_data.people.push((Roles::Author, author.clone()));
    }

    // Process based on book type
    match epub.book_type {
        BookType::Anthology => {
            debug_log!("Processing anthology...");
            book_data.contents = extract_anthology_contents(epub)?;
            debug_log!("Extracted {} stories", book_data.contents.len());
        }
        BookType::Collection => {
            debug_log!("Processing collection...");
            book_data.contents = extract_anthology_contents(epub)?;
            debug_log!("Extracted {} stories", book_data.contents.len());
        }
        BookType::Novel => {
            debug_log!("Processing novel (single work)");
            // For novels, create a single content entry
            book_data.contents = vec![ContentUserData {
                name: book_data.name.clone(),
                original_title: metadata.original_title,
                first_publication_date: metadata.publication_year.map(|y| y.to_string()),
                lang: vec![],
                people: vec![],
            }];
        }
        BookType::Unknown => {
            debug_log!("Unknown type - attempting anthology extraction");
            // Try to extract as anthology anyway
            if let Ok(contents) = extract_anthology_contents(epub) {
                if !contents.is_empty() {
                    book_data.contents = contents;
                }
            }
        }
    }

    debug_log!("========== PROCESSING COMPLETE ==========");
    Ok(book_data)
}

/// Extract story contents from anthology or collection
fn extract_anthology_contents(
    epub: &EpubFile,
) -> Result<Vec<ContentUserData>, Box<dyn std::error::Error>> {
    let mut contents = Vec::new();

    // Try to parse sommario HTML
    debug_log!("Attempting to parse sommario...");
    match parse_sommario_from_epub(&epub.filename) {
        Ok(stories) if !stories.is_empty() => {
            debug_log!("Found {} stories in sommario", stories.len());

            // Extract translators
            let translators = extract_translators_from_epub(&epub.filename).unwrap_or_default();
            debug_log!("Found {} translator entries", translators.len());

            // Build a mapping of story titles to translator files
            let translator_map = build_translator_mapping(&stories, &translators);

            for story in stories {
                let mut content = ContentUserData {
                    name: story.title.clone(),
                    original_title: story.original_title.clone(),
                    first_publication_date: None,
                    lang: vec![],
                    people: vec![],
                };

                // Add author
                content.people.push((Roles::Author, story.author.clone()));

                // Add translator if found
                if let Some(translator) = translator_map.get(&story.title) {
                    content.people.push((Roles::Translator, translator.clone()));
                    debug_log!("Matched translator for '{}': {}", story.title, translator);
                }

                contents.push(content);
            }
        }
        Ok(_) => {
            debug_log!("Sommario found but empty");
        }
        Err(e) => {
            debug_log!("Failed to parse sommario: {}", e);
        }
    }

    // Fallback: try to use TOC entries if sommario parsing failed
    if contents.is_empty() && !epub.toc_entries.is_empty() {
        debug_log!("Fallback: extracting from TOC entries");
        contents = extract_from_toc_entries(epub);
    }

    Ok(contents)
}

/// Build a mapping from story titles to translators
fn build_translator_mapping(
    stories: &[crate::sommario_parser::StoryEntry],
    translators: &HashMap<String, String>,
) -> HashMap<String, String> {
    let mut mapping = HashMap::new();

    // Simple approach: try to match file names or story order
    // This is a heuristic - might need refinement
    for (_file, translator) in translators {
        // For now, if there's only one translator, apply to all stories
        if translators.len() == 1 {
            for story in stories {
                mapping.insert(story.title.clone(), translator.clone());
            }
            break;
        }
        // TODO: More sophisticated matching based on file names/story order
    }

    mapping
}

/// Extract content from TOC entries (fallback method)
fn extract_from_toc_entries(epub: &EpubFile) -> Vec<ContentUserData> {
    use crate::toc_reader::parse_author_title;

    let mut contents = Vec::new();

    for entry in &epub.toc_entries {
        if entry.has_author_pattern {
            // Try to parse "Author: Title" format
            if let Some((author, title)) = parse_author_title(&entry.title) {
                contents.push(ContentUserData {
                    name: title,
                    original_title: None,
                    first_publication_date: None,
                    lang: vec![],
                    people: vec![(Roles::Author, author)],
                });
            }
        } else {
            // Just use the title as-is
            // Filter out common non-story entries
            let lower_title = entry.title.to_lowercase();
            if !lower_title.contains("prefazione")
                && !lower_title.contains("introduzione")
                && !lower_title.contains("sommario")
                && !lower_title.contains("indice")
            {
                contents.push(ContentUserData {
                    name: entry.title.clone(),
                    original_title: None,
                    first_publication_date: None,
                    lang: vec![],
                    people: vec![],
                });
            }
        }
    }

    debug_log!("Extracted {} entries from TOC", contents.len());
    contents
}

/// Export BookUserData to JSON string
pub fn to_json(book_data: &BookUserData) -> Result<String, Box<dyn std::error::Error>> {
    // Manual JSON construction since we don't have serde
    let mut json = String::from("{\n");

    json.push_str(&format!(
        "  \"name\": \"{}\",\n",
        escape_json(&book_data.name)
));

    if let Some(ref publisher) = book_data.publisher {
        json.push_str(&format!(
            "  \"publisher\": \"{}\",\n",
            escape_json(publisher)
        ));
    }

    if let Some(ref original_title) = book_data.original_title {
        json.push_str(&format!(
            "  \"original_title\": \"{}\",\n",
            escape_json(original_title)
        ));
    }

    json.push_str("  \"authors\": [\n");
    let authors: Vec<_> = book_data
        .people
        .iter()
        .filter(|(role, _)| matches!(role, Roles::Author))
        .map(|(_, name)| name)
        .collect();
    for (i, author) in authors.iter().enumerate() {
        json.push_str(&format!("    \"{}\"", escape_json(author)));
        if i < authors.len() - 1 {
            json.push_str(",");
        }
        json.push_str("\n");
    }
    json.push_str("  ],\n");

    json.push_str(&format!(
        "  \"story_count\": {},\n",
        book_data.contents.len()
));

    json.push_str("  \"contents\": [\n");
    for (i, content) in book_data.contents.iter().enumerate() {
        json.push_str("    {\n");
        json.push_str(&format!(
            "      \"title\": \"{}\",\n",
            escape_json(&content.name)
));

        if let Some(ref orig) = content.original_title {
            json.push_str(&format!(
                "      \"original_title\": \"{}\",\n",
                escape_json(orig)
            ));
}

        json.push_str("      \"author\": \"");
        if let Some((_, author)) = content
            .people
            .iter()
            .find(|(r, _)| matches!(r, Roles::Author))
        {
            json.push_str(&escape_json(author));
        }
        json.push_str("\",\n");

        json.push_str("      \"translator\": \"");
        if let Some((_, translator)) = content
            .people
            .iter()
            .find(|(r, _)| matches!(r, Roles::Translator))
        {
            json.push_str(&escape_json(translator));
        }
        json.push_str("\"\n");

        json.push_str("    }");
        if i < book_data.contents.len() - 1 {
            json.push_str(",");
        }
        json.push_str("\n");
    }
    json.push_str("  ]\n");

    json.push_str("}\n");

    Ok(json)
}

/// Escape string for JSON
fn escape_json(s: &str) -> String {
    s.replace("\\", "\\\\")
        .replace("\"", "\\\"")
        .replace("\n", "\\n")
        .replace("\r", "\\r")
        .replace("\t", "\\t")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_escape_json() {
        assert_eq!(escape_json("Hello \"World\""), "Hello \\\"World\\\"");
        assert_eq!(escape_json("Line\nBreak"), "Line\\nBreak");
    }
}
