use epub::doc::EpubDoc;
use std::io::BufReader;
use std::fs::File;
use crate::pages_item::MAX_ROWS;
use scraper::Selector;
use scraper::Html;
use crate::pages_item::extract_clean_text;
use crate::pages_item::create_content_item;

#[derive(Debug, Default, Clone)]
pub struct ContentItem {
    pub text: String,
    pub position: usize,
    pub primary_selector: String,
}

fn extract_content_items_helper_fastest(doc: &mut EpubDoc<BufReader<File>>) -> Vec<ContentItem> {
    let mut content_items = Vec::with_capacity(MAX_ROWS);
    let mut position = 0;
    
    // Usa il selettore combinato per una sola passata
    let combined_selector = Selector::parse(
        "h1, h2, h3, h4, h5, h6, p, div, span, b, i, em, strong, u, s, mark, small, sub, sup, abbr, cite, q, dfn, code, kbd, samp, var, a"
    ).unwrap();
    
    while let Some((content, _mimetype)) = doc.get_current_str() {
        let documento = Html::parse_document(&content);
        let elementi = documento.select(&combined_selector);
        
        for elem in elementi {
            let text = extract_clean_text(&elem);
            if !text.is_empty() {
                if let Some(mut item) = create_content_item(elem, text, position) {
                    // Determina il tipo dall'elemento stesso invece di testare selettori
                    let tag_name = elem.value().name();
                    item.primary_selector = tag_name.to_string();
                    content_items.push(item);
                    position += 1;
                    
                    if position >= MAX_ROWS {
                        return content_items;
                    }
                }
            }
        }
        
        if !doc.go_next() {
            break;
        }
    }
    content_items
}