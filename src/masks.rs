use crate::books::ContentItem;
use crate::debug_log;
use crate::masks::TitleKind::TitleH;
use crate::masks::TitleKind::TitleToc;
use crate::similarity_system::all_names_present_in_text;
use crate::similarity_system::is_similar_to_any_generic;
//use crate::filters_item::similarity;
use crate::books::EpubFile;
use crate::masks::SingleAction::*;
use crate::pages_item::BookType;
use crate::toc_reader::has_anthology_patterns;
use once_cell::sync::Lazy;
use regex::Regex;

#[derive(Debug, PartialEq)]
pub enum SingleAction {
    Discard,
    NextControl,
    Keep,
}

#[derive(Debug, PartialEq)]
pub enum TitleKind {
    TitleToc,
    TitleH,
}

// Inizializzazione statica di tutte le regex
static THIRD_ROW_REGEX1: Lazy<Regex> = Lazy::new(|| {
    //    Regex::new(r"(?i)\s*(?:\(\s*([\w ]+)[^\d]*(\d{4})*|\s*([\w ]+)\s*©[^\d]*(\d{4})*)").expect("Invalid regex pattern")
    Regex::new(r"^\s*\(\s*(.+?)[\s,:-]+(\d{4}).*\)\s*$").expect("Invalid regex pattern")
});

static THIRD_ROW_REGEX2: Lazy<Regex> =
    Lazy::new(|| Regex::new(r"^\s*(.+?)\s*©\s*(\d{4})\s*$").expect("Invalid regex pattern"));

// Additional flexible patterns for original titles
static THIRD_ROW_REGEX3: Lazy<Regex> = Lazy::new(|| {
    // Pattern with &nbsp; instead of space: "Title&nbsp;:&nbsp;..."
    Regex::new(r"^\s*(.+?)(?:&nbsp;)*\s*:\s*(.+)$").expect("Invalid regex pattern")
});

static THIRD_ROW_REGEX4: Lazy<Regex> = Lazy::new(|| {
    // Pattern with <br/> tag: "Author:<br/>Title"
    Regex::new(r"^\s*(.+?)\s*:\s*<br\s*/?\s*>\s*(.+)$").expect("Invalid regex pattern")
});

static THIRD_ROW_REGEX5: Lazy<Regex> = Lazy::new(|| {
    // More permissive pattern (fallback): any capitalized text before colon
    Regex::new(r"^([A-Z][^:]{2,40})\s*:\s*(.+)$").expect("Invalid regex pattern")
});

static NOVEL_REGEX: Lazy<Regex> =
    Lazy::new(|| Regex::new(r"(?i)^\s*romanzo\s*$").expect("Invalid regex pattern"));

static INDEX_REGEX: Lazy<Regex> =
    Lazy::new(|| Regex::new(r"(?i)^\s*(indice|sommario)\W*$").expect("Invalid regex pattern"));

static ANTHOLOGY_REGEX: Lazy<Regex> = Lazy::new(|| {
    Regex::new(r"(?i)\b(romanzi|racconti|storie|novelle)\b").expect("Invalid regex pattern")
});

static AUTHORS_REGEX: Lazy<Regex> = Lazy::new(|| {
    Regex::new(r"(?i)autori\s+vari|vari\s+autori|unknown|sconosciuto|a\W*a\W*v\W*v|a\W*v\W*a\W*v|a\W*v\W*v\W*a|v\W*a\W*a\W*v|v\W*a\W*v\W*a|v\W*v\W*a\W*a").expect("Invalid regex pattern")
});

static TEATRO_REGEX: Lazy<Regex> = Lazy::new(|| {
    Regex::new(r"(?i)(\s*tutto il teatro\s*|^\s*teatro\s*$)").expect("Invalid regex pattern")
});

pub fn get_third_row_data(epub: &mut EpubFile, third_row: usize) -> SingleAction {
    if third_row >= epub.elements.len() {
        debug_log!("========== 3rd row BAD ============");
        debug_log!(
            "third row :{:?}, epub.elements.len(): {:?}",
            third_row,
            epub.elements.len()
        );
        epub.log_mask.third_row_too_far = true;
        return NextControl;
    }
    debug_log!("========== 3rd row ============");
    debug_log!("{:?}", epub.elements[third_row].text);

    if let Some(caps) = THIRD_ROW_REGEX1.captures(&epub.elements[third_row].text) {
        debug_log!("========== captures ============");
        for (i, cap_option) in caps.iter().enumerate() {
            if let Some(m) = cap_option {
                debug_log!(
                    "  Gruppo {}: \"{}\" (Range: {:?})",
                    i,
                    m.as_str(),
                    m.range()
                );
            } else {
                debug_log!("  Gruppo {}: None", i);
            }
        }
        // Controllo del primo pattern (parentesi)
        if caps.get(1).is_some() && caps.get(2).is_some() {
            epub.filter_code = 100;
            epub.log_mask.third_row_match1 = true;
            return Keep;
        }
    }

    if let Some(caps) = THIRD_ROW_REGEX2.captures(&epub.elements[third_row].text) {
        debug_log!("========== captures ============");
        for (i, cap_option) in caps.iter().enumerate() {
            if let Some(m) = cap_option {
                debug_log!(
                    "  Gruppo {}: \"{}\" (Range: {:?})",
                    i,
                    m.as_str(),
                    m.range()
                );
            } else {
                debug_log!("  Gruppo {}: None", i);
            }
        }

        // Controllo del secondo pattern (copyright)
        if caps.get(1).is_some() && caps.get(2).is_some() {
            epub.filter_code = 105;
            epub.log_mask.third_row_match1 = true;
            return Keep;
        }
    }

    // Try pattern 3: with &nbsp; entities
    if let Some(caps) = THIRD_ROW_REGEX3.captures(&epub.elements[third_row].text) {
        debug_log!("========== REGEX3 captures (nbsp pattern) ============");
        for (i, cap_option) in caps.iter().enumerate() {
            if let Some(m) = cap_option {
                debug_log!(
                    "  Gruppo {}: \"{}\" (Range: {:?})",
                    i,
                    m.as_str(),
                    m.range()
                );
            } else {
                debug_log!("  Gruppo {}: None", i);
            }
        }

        if caps.get(1).is_some() && caps.get(2).is_some() {
            epub.filter_code = 106;
            epub.log_mask.third_row_match1 = true;
            debug_log!("Matched with &nbsp; pattern");
            return Keep;
        }
    }

    // Try pattern 4: with <br/> tags
    if let Some(caps) = THIRD_ROW_REGEX4.captures(&epub.elements[third_row].text) {
        debug_log!("========== REGEX4 captures (br tag pattern) ============");
        for (i, cap_option) in caps.iter().enumerate() {
            if let Some(m) = cap_option {
                debug_log!(
                    "  Gruppo {}: \"{}\" (Range: {:?})",
                    i,
                    m.as_str(),
                    m.range()
                );
            } else {
                debug_log!("  Gruppo {}: None", i);
            }
        }

        if caps.get(1).is_some() && caps.get(2).is_some() {
            epub.filter_code = 107;
            epub.log_mask.third_row_match1 = true;
            debug_log!("Matched with <br/> pattern");
            return Keep;
        }
    }

    // Try pattern 5: more permissive (fallback)
    if let Some(caps) = THIRD_ROW_REGEX5.captures(&epub.elements[third_row].text) {
        debug_log!("========== REGEX5 captures (permissive pattern) ============");
        for (i, cap_option) in caps.iter().enumerate() {
            if let Some(m) = cap_option {
                debug_log!(
                    "  Gruppo {}: \"{}\" (Range: {:?})",
                    i,
                    m.as_str(),
                    m.range()
                );
            } else {
                debug_log!("  Gruppo {}: None", i);
            }
        }

        if caps.get(1).is_some() && caps.get(2).is_some() {
            epub.filter_code = 108;
            epub.log_mask.third_row_match1 = true;
            debug_log!("Matched with permissive pattern");
            return Keep;
        }
    }

    NextControl
}

pub fn is_novel(epub: &mut EpubFile, _third_row: usize) -> SingleAction {
    debug_log!("========== is novel ===========");

    if epub
        .elements
        .iter()
        .any(|item| NOVEL_REGEX.is_match(&item.text))
    {
        epub.log_mask.is_novel = true;
        epub.filter_code = 120;
        epub.book_type = BookType::Novel;
        debug_log!("Book classified as NOVEL");
        return Keep;
    }
    NextControl
}

pub fn anthology(epub: &mut EpubFile, _third_row: usize) -> SingleAction {
    debug_log!("========== anthology ===========");

    let mut is_anthology = false;

    for aut in &epub.autore {
        if ANTHOLOGY_REGEX.is_match(&aut) {
            epub.filter_code = 200;
            epub.log_mask.antology1 = true;
            is_anthology = true;
            debug_log!("Anthology detected via author field: {}", aut);
        }
        if AUTHORS_REGEX.is_match(&aut) {
            epub.filter_code = 210;
            epub.log_mask.antology2 = true;
            is_anthology = true;
            debug_log!("Anthology detected via 'Autori Vari' pattern: {}", aut);
        }
    }

    if epub.autore.len() >= 2
        && epub
            .elements
            .iter()
            .all(|item| !all_names_present_in_text(&item.text, &epub.autore))
    {
        epub.filter_code = 220;
        epub.log_mask.antology4 = true;
        is_anthology = true;
        debug_log!("Anthology detected via multiple authors");
    }

    for tit in &epub.titolo {
        if TEATRO_REGEX.is_match(&tit) {
            epub.filter_code = 230;
            epub.log_mask.antology3 = true;
            is_anthology = true;
            debug_log!("Collection/Teatro detected via title: {}", tit);
        }
    }

    // Check TOC for anthology patterns (Author: Title format)
    if has_anthology_patterns(&epub.toc_entries) {
        debug_log!("Anthology detected via TOC patterns");
        is_anthology = true;
        if epub.filter_code == 0 {
            epub.filter_code = 240;
        }
    }

    // If it's an anthology, set the book type but DON'T discard
    if is_anthology {
        epub.book_type = BookType::Anthology;
        debug_log!("Book classified as ANTHOLOGY - will process all stories");
        // Continue processing instead of discarding
        return NextControl;
    }

    NextControl
}

pub fn check_titles(epub: &mut EpubFile, _third_row: usize) -> SingleAction {
    //
    debug_log!("========== toc ================");
    for item in &epub.toc {
        debug_log!("{:?}", item.text);
    }
    let valid_items_count = check_titles_helper(epub, TitleToc);

    match valid_items_count {
        Some(x) => {
            if x == 0 {
                epub.log_mask.chapters_toc = true;
                epub.filter_code = 130;
                return Keep;
            }
        }
        None => {
            return NextControl;
        }
    }
    NextControl
}

pub fn check_titles_helper(epub: &mut EpubFile, kind: TitleKind) -> Option<usize> {
    let mut items = &Vec::new();
    let mut clean_items = &Vec::new();
    if kind == TitleToc {
        items = &epub.toc;
        clean_items = &epub.clean_toc;
    } else if kind == TitleH {
        items = &epub.title_struct;
        clean_items = &epub.clean_title_struct;
    }

    let items_len = items.len();
    if items_len < 2 {
        epub.log_mask.toc_just_1 = true;
        return None;
    }

    let clean_items_len = clean_items.len();

    debug_log!("=========== clean_items =======");
    debug_log!("clean==items? {:?}", clean_items_len == items_len);
    //
    for item in clean_items {
        debug_log!("{:?}", item.text);
    }

    let valid_items_count = filter_and_count_items(&clean_items, epub);
    debug_log!("items_count: {:?}", valid_items_count);

    Some(valid_items_count)
}

fn filter_and_count_items(clean_items: &Vec<ContentItem>, epub_data: &EpubFile) -> usize {
    let valid_items_count = clean_items
        .iter()
        .filter(|item| {
            // Condizioni esistenti
            let not_similar_to_any_title =
                !is_similar_to_any_generic(&item.text, &epub_data.titolo);
            let should_keep_based_on_authors_together =
                !all_names_present_in_text(&item.text, &epub_data.autore);
            not_similar_to_any_title && should_keep_based_on_authors_together
        })
        .count();

    debug_log!("items_count: {:?}", valid_items_count);

    valid_items_count
}

pub fn indice(epub: &mut EpubFile, _third_row: usize) -> SingleAction {
    let index_count = epub
        .elements
        .iter()
        .filter(|item| INDEX_REGEX.is_match(&item.text))
        .count();
    if index_count > 0 {
        epub.log_mask.index_present = true;
    }

    NextControl
}

pub struct CheckFunction<'a> {
    pub name: &'a str, // Nome della funzione
    pub func: fn(&mut EpubFile, usize) -> SingleAction,
}

pub static INSIDE_CHECK_FUNCTIONS: &[CheckFunction] = &[
    CheckFunction {
        name: "3rd row ",
        func: get_third_row_data,
    },
    CheckFunction {
        name: "novel   ",
        func: is_novel,
    },
    CheckFunction {
        name: "titles  ",
        func: check_titles,
    },
    //CheckFunction { name: "h titles  ", func: h_titles },
    CheckFunction {
        name: "indice  ",
        func: indice,
    },
];

pub static OUTSIDE_CHECK_FUNCTIONS: &[CheckFunction] = &[CheckFunction {
    name: "anthology",
    func: anthology,
}];
