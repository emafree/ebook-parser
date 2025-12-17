# EPUB Parser - Usage Guide

## Quick Start

### Build the Project
```bash
cd /home/ema/emacal_rust/ebook-parser
cargo build --release
```

### Basic Usage
```bash
# Analyze a single EPUB
./target/debug/ebook-parser -f "path/to/book.epub"

# With debug logging
./target/debug/ebook-parser -f "path/to/book.epub" -d

# Analyze all EPUBs in directory recursively
./target/debug/ebook-parser -f "path/to/books/" -r

# Generate CSV report
./target/debug/ebook-parser -f "path/to/books/" -r --csv
```

## New Features Usage

### 1. Testing Dynamic Row Limits

```bash
# Anthologies now read unlimited rows (not capped at 60)
./target/debug/ebook-parser -f "./test_books/altare a Mezzanotte, L' - Isaac Asimov.epub" -d

# Check log for row count
grep "rows:" output
```

### 2. Viewing TOC Parsing

```bash
# Enable debug to see TOC entries
./target/debug/ebook-parser -f "book.epub" -d

# Check log file for TOC data
grep "TOC entry:" logs/latest.log
grep "Parsed.*TOC" logs/latest.log
```

### 3. Anthology Detection

```bash
# Anthologies are now processed (not discarded)
./target/debug/ebook-parser -f "anthology.epub" -d

# Look for classification in logs
grep "anthology" logs/latest.log
grep "Book classified" logs/latest.log
```

### 4. Accessing New Modules Programmatically

#### TOC Reader
```rust
use crate::toc_reader::{parse_toc_from_epub, has_anthology_patterns};

// Parse TOC
let toc_entries = parse_toc_from_epub("path/to/book.epub")?;

// Check if anthology
if has_anthology_patterns(&toc_entries) {
    println!("This is an anthology!");
}

// Extract author/title
for entry in &toc_entries {
    if entry.has_author_pattern {
        if let Some((author, title)) = parse_author_title(&entry.title) {
            println!("{} - {}", author, title);
        }
    }
}
```

#### Sommario Parser
```rust
use crate::sommario_parser::{parse_sommario_from_epub, StoryEntry};

// Parse sommario HTML
let stories = parse_sommario_from_epub("path/to/anthology.epub")?;

for story in stories {
    println!("Author: {}", story.author);
    println!("Title: {}", story.title);
    if let Some(orig) = story.original_title {
        println!("Original: {}", orig);
    }
}
```

#### Translator Extractor
```rust
use crate::translator_extractor::{
    extract_translators_from_epub,
    extract_translator_from_html
};

// Extract all translators from EPUB
let translators = extract_translators_from_epub("path/to/book.epub")?;

for (file, translator) in &translators {
    println!("{}: translated by {}", file, translator);
}

// Extract from HTML content
if let Some(translator) = extract_translator_from_html(&html_content) {
    println!("Translator: {}", translator);
}
```

#### Metadata Extractor
```rust
use crate::metadata_extractor::{extract_metadata_from_epub, BookMetadata};

// Extract metadata
let metadata = extract_metadata_from_epub("path/to/book.epub")?;

if let Some(publisher) = metadata.publisher {
    println!("Publisher: {}", publisher);
}
if let Some(isbn) = metadata.isbn {
    println!("ISBN: {}", isbn);
}
if let Some(year) = metadata.publication_year {
    println!("Year: {}", year);
}
```

## Testing with Sample Books

### Test Anthology (Asimov - 52 stories)
```bash
./target/debug/ebook-parser \
  -f "./test_books/altare a Mezzanotte, L' - Isaac Asimov.epub" \
  -d

# Expected results:
# - Parsed 56 TOC entries
# - Classified as anthology
# - Sommario with "Author: Title" format detected
# - No truncation at 60 rows
```

### Test Novel (Yokomizo Seishi)
```bash
./target/debug/ebook-parser \
  -f "./test_books/teatro_fantasma.epub" \
  -d

# Expected results:
# - Classified as novel or collection
# - Row limit appropriate for type
```

### Test with Multiple Books
```bash
./target/debug/ebook-parser -f "./test_books/" -r -d --csv

# Results:
# - Debug logs in logs/ directory
# - CSV report in reports/ directory
```

## Interpreting Results

### Filter Codes
- **100**: Third row pattern (parentheses + year)
- **105**: Copyright symbol pattern
- **106**: Pattern with &nbsp; entities (NEW)
- **107**: Pattern with <br/> tags (NEW)
- **108**: Permissive fallback pattern (NEW)
- **120**: Novel detected
- **200**: Anthology (author field)
- **210**: "Autori Vari" pattern
- **220**: Multiple authors
- **230**: Teatro/theatre collection
- **240**: TOC pattern anthology (NEW)

### Mask IDs
- **"3rd row"**: Matched third row pattern
- **"novel"**: Identified as novel
- **"anthology"**: Identified as anthology (now processes instead of discard)
- **"No match"**: No mask matched

### Book Types
- **Novel**: Single-author novel (limit: 100 rows)
- **Anthology**: Multi-author collection (limit: NONE)
- **Collection**: Single-author story collection (limit: 200 rows)
- **Unknown**: Unclassified (limit: 150 rows)

## Debug Log Analysis

### Finding TOC Information
```bash
grep "TOC entry:" logs/yourbook_debug_*.log | head -20
grep "Parsed.*TOC entries" logs/yourbook_debug_*.log
```

### Finding Anthology Classification
```bash
grep "anthology" logs/yourbook_debug_*.log
grep "Book classified" logs/yourbook_debug_*.log
```

### Finding Pattern Matches
```bash
grep "Matched with" logs/yourbook_debug_*.log
grep "REGEX" logs/yourbook_debug_*.log
```

### Finding Translator Info
```bash
grep "Translator" logs/yourbook_debug_*.log
```

### Finding Metadata
```bash
grep -E "(Publisher|ISBN|year)" logs/yourbook_debug_*.log
```

## Example Integration Code

### Complete Book Processing
```rust
use crate::books::EpubFile;
use crate::toc_reader::parse_toc_from_epub;
use crate::sommario_parser::parse_sommario_from_epub;
use crate::translator_extractor::extract_translators_from_epub;
use crate::metadata_extractor::extract_metadata_from_epub;

fn process_book(path: &str) -> Result<(), Box<dyn std::error::Error>> {
    // 1. Parse EPUB structure
    let mut epub = EpubFile::new(path.into())?;
    
    // 2. Search for mask (classify book)
    epub.search_mask();
    
    println!("Book Type: {:?}", epub.book_type);
    println!("Filter Code: {}", epub.filter_code);
    println!("Mask: {}", epub.mask_id);
    
    // 3. Extract metadata
    let metadata = extract_metadata_from_epub(path)?;
    println!("Publisher: {:?}", metadata.publisher);
    println!("ISBN: {:?}", metadata.isbn);
    
    // 4. For anthologies, extract stories
    if epub.book_type == BookType::Anthology {
        let stories = parse_sommario_from_epub(path)?;
        let translators = extract_translators_from_epub(path)?;
        
        println!("Found {} stories", stories.len());
        for story in stories {
            println!("  {} - {}", story.author, story.title);
        }
    }
    
    Ok(())
}
```

## Common Issues & Solutions

### Issue: "No TOC entries found"
**Solution:** Some EPUBs don't have toc.ncx files. Use sommario parser as fallback.

### Issue: "Anthology not detected"
**Solution:** 
- Check if TOC has "Author: Title" format
- Use sommario parser for HTML-based TOC
- Manually verify author field patterns

### Issue: "Translator not found"
**Solution:**
- Check HTML for translator patterns
- Translator might be in different format
- Add custom regex pattern if needed

### Issue: "Row limit reached"
**Solution:** Check book_type classification. Anthologies should have no limit.

## Performance Tips

1. **Use release build** for production:
   ```bash
   cargo build --release
   ./target/release/ebook-parser -f books/ -r
   ```

2. **Batch processing**: Use recursive mode for directories
3. **CSV output**: Enable for easy data analysis
4. **Debug mode**: Only use when investigating specific books

## File Locations

- **Source code**: `src/`
- **Debug logs**: `logs/` (created automatically)
- **CSV reports**: `reports/` (with --csv flag)
- **Test books**: `test_books/`

## Next Steps

See `IMPLEMENTATION_SUMMARY.md` for:
- Integration roadmap
- Data structure population
- Export functionality
- Future enhancements

---

*Last Updated: 2025-12-17*
