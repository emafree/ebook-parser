use crate::debug_log;
use crate::filters_item::{vec_filter_by_text, FilterOptions};
use crate::log_mask::LogMask;
use crate::masks::SingleAction;
use crate::masks::INSIDE_CHECK_FUNCTIONS;
use crate::masks::OUTSIDE_CHECK_FUNCTIONS;
use crate::pages_item::{
    collapse_whitespace, create_content_item, extract_clean_text, find_author_title_indices,
    get_row_limit, BookType,
};
use crate::toc_reader::{parse_toc_from_epub, TocEntry};
use crate::EbookErrors;
use epub::doc::EpubDoc;
use regex::Regex;
use scraper::Html;
use scraper::Selector;
use std::fs::File;
use std::io::BufReader;
use std::path::PathBuf;

#[derive(Debug, Default, Clone)]
#[allow(dead_code)]
pub struct ContentItem {
    pub text: String,
    pub position: usize,
    pub primary_selector: String,
}

#[derive(Debug, Default)]
#[allow(dead_code)]
pub struct EpubFile {
    pub filename: PathBuf,
    pub titolo: Vec<String>,
    pub autore: Vec<String>,
    pub elements: Vec<ContentItem>,
    pub clean_elements_idx: Vec<usize>,
    pub toc: Vec<ContentItem>,
    pub clean_toc: Vec<ContentItem>,
    pub title_struct: Vec<ContentItem>,
    pub clean_title_struct: Vec<ContentItem>,
    pub mask_id: String,
    pub filter_code: i32,
    pub log_mask: LogMask,
    pub book_type: BookType,
    pub toc_entries: Vec<TocEntry>, // Parsed TOC from toc.ncx
}

impl EpubFile {
    pub fn new(filename: PathBuf) -> Result<Self, EbookErrors> {
        let mut doc = EpubDoc::new(&filename).map_err(|e| EbookErrors::EpubOpen {
            path: filename.clone(),
            message: e.to_string(),
        })?;

        let mut tmp_epub = EpubFile::default();
        tmp_epub.filename = filename.clone();
        tmp_epub.log_mask.open_ok = true;

        tmp_epub.titolo = doc.metadata.get("title").cloned().unwrap_or_default();
        tmp_epub.titolo.sort();
        tmp_epub.titolo.dedup();
        tmp_epub.autore = doc.metadata.get("creator").cloned().unwrap_or_default();
        tmp_epub.autore.sort();
        tmp_epub.autore.dedup();

        // Parse TOC from the EPUB file
        tmp_epub.toc_entries = parse_toc_from_epub(&filename).unwrap_or_else(|e| {
            debug_log!("Failed to parse TOC: {}", e);
            Vec::new()
        });
        debug_log!("Parsed {} TOC entries", tmp_epub.toc_entries.len());

        tmp_epub.elements = tmp_epub.extract_content_items_helper(&mut doc);
        let _ = collapse_whitespace(&mut tmp_epub.elements, false);
        tmp_epub.clean_elements_idx =
            vec_filter_by_text(&tmp_epub.elements, &FilterOptions::clean_for_first_rows());
        //        dbg!(&tmp_epub.clean_elements_idx);
        // Crea un nuovo vettore di stringhe filtrate
        let filtered_elements: Vec<String> = tmp_epub
            .clean_elements_idx
            .iter()
            .map(|&i| tmp_epub.elements[i].text.clone())
            .collect();

        let max_el = 10;
        let len_el = filtered_elements.len().min(max_el);
        dbg!(&filtered_elements[0..len_el]);
        dbg!(&tmp_epub.elements[0..len_el]);

        Ok(tmp_epub)
    }

    fn extract_content_items_helper(
        &mut self,
        doc: &mut EpubDoc<BufReader<File>>,
    ) -> Vec<ContentItem> {
        // Use dynamic limit based on book type, default to reasonable capacity
        let initial_capacity = get_row_limit(&self.book_type).unwrap_or(150);
        let mut content_items = Vec::with_capacity(initial_capacity);
        let mut position = 0;

        // Usa il selettore combinato per una sola passata
        let combined_selector = Selector::parse(
            "h1, h2, h3, h4, h5, h6, p, div, span, b, i, em, strong, u, s, mark, small, sub, sup, abbr, cite, q, dfn, code, kbd, samp, var, a"
        ).unwrap();

        // Get the row limit for this book type (None means no limit)
        let row_limit = get_row_limit(&self.book_type);

        while let Some((content, _mimetype)) = doc.get_current_str() {
            let documento = Html::parse_document(&content);
            let elementi = documento.select(&combined_selector);

            for elem in elementi {
                // Check if we've reached the limit (if one exists)
                if let Some(limit) = row_limit {
                    if position >= limit {
                        return content_items;
                    }
                }

                let text = extract_clean_text(&elem);
                if !text.is_empty() {
                    if let Some(mut item) = create_content_item(elem, text, position) {
                        // Determina il tipo dall'elemento stesso invece di testare selettori
                        let tag_name = elem.value().name();
                        item.primary_selector = tag_name.to_string();
                        content_items.push(item);
                        position += 1;
                    }
                }
            }

            if !doc.go_next() {
                break;
            }
        }
        content_items
    }

    pub fn clean_toc_text(item: &str) -> String {
        static TOC_REGEX: std::sync::OnceLock<Regex> = std::sync::OnceLock::new();
        println!("\n------clean_toc_regex-------\n");
        let regex =
            TOC_REGEX.get_or_init(|| Regex::new(r"\s*[.\-_…·•]\s*[.\-_…·•\s]{2,}.*$").unwrap());
        regex
            .replace(item.trim(), "")
            .into_owned()
            .trim()
            .to_string()
    }

    pub fn search_mask(&mut self) -> bool {
        debug_log!("========== OUTSIDE ================");
        for check_fn in OUTSIDE_CHECK_FUNCTIONS.iter() {
            let res = (check_fn.func)(self, 0);
            if res == SingleAction::Keep {
                self.mask_id = check_fn.name.to_string();
                return true;
            } else if res == SingleAction::Discard {
                self.mask_id = check_fn.name.to_string();
                return false;
            }
        }

        match find_author_title_indices(&self.elements, &self.titolo, &self.autore) {
            Some((autore_idx, titolo_idx)) => {
                self.log_mask.autore_titolo = true;
                let third_row = autore_idx.max(titolo_idx) + 1;
                debug_log!("========== titolo, autore ================");
                debug_log!("{:?} --- {:?}", self.titolo, self.autore);

                for check_fn in INSIDE_CHECK_FUNCTIONS.iter() {
                    let res = (check_fn.func)(self, third_row);
                    if res == SingleAction::Keep {
                        self.mask_id = check_fn.name.to_string();
                        return true;
                    } else if res == SingleAction::Discard {
                        self.mask_id = check_fn.name.to_string();
                        return false;
                    }
                }
            }
            None => {
                debug_log!("=======FAIL titolo, autore ================");
                debug_log!("{:?} --- {:?}", self.titolo, self.autore);
            }
        }
        self.mask_id = "No match".to_string();
        return false;
    }
}

#[derive(Debug)]
#[allow(dead_code)]
pub enum Roles {
    Undefined,
    Author,
    Translator,
    Curator,
    CoverDesigner,
    Commentator,
    Interviewer,
    Reporter,
    Photographer,
    ComicBookArtist,
}

impl Default for Roles {
    fn default() -> Self {
        Roles::Undefined
    }
}

#[derive(Debug)]
#[allow(dead_code)]
pub enum LangRoles {
    Undefined,
    Current,
    Original,
    Source,
}

impl Default for LangRoles {
    fn default() -> Self {
        LangRoles::Undefined
    }
}

#[derive(Debug, Default)]
#[allow(dead_code)]
pub struct ContentUserData {
    pub name: String,
    pub original_title: Option<String>,
    pub first_publication_date: Option<String>,
    pub lang: Vec<(LangRoles, String)>,
    pub people: Vec<(Roles, String)>,
}

#[derive(Debug, Default)]
#[allow(dead_code)]
pub struct BookUserData {
    pub name: String,
    pub publisher: Option<String>,
    pub publication_date: Option<i64>,
    pub acquisition_date: Option<i64>,
    pub last_modified_date: Option<i64>,
    pub original_title: Option<String>,
    pub file_link: Option<String>,
    pub tags: Vec<String>,
    pub people: Vec<(Roles, String)>,
    pub contents: Vec<ContentUserData>,
}
