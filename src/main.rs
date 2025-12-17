use crate::books::EpubFile;
use crate::debug_logger::{clear_debug_log, save_debug_log_if, set_debug_enabled};
use crate::log_mask::{LogMask, ToCsv};
use chrono::Local;
use clap::Parser;
use std::fs::File;
use std::io::{BufWriter, Write};
use std::path::Path;
use std::path::PathBuf;
use std::time::Instant;

use crate::errors::EbookErrors;
use crate::verify_path::verify_path;

mod book_processor;
mod books;
mod errors;
mod filters_item;
mod masks;
mod metadata_extractor;
mod pages_item;
mod sommario_parser;
mod toc_reader;
mod translator_extractor;
mod verify_path;
//mod css_rules;
mod debug_logger;
mod log_mask;
mod similarity_system;
//mod epub_content_extractor;

pub const SOGLIA: f64 = 0.74;

#[derive(Parser, Debug)]
#[command(version = "0.0.1", about, long_about = "epub file parser")]
struct Args {
    #[arg(short, long)]
    file: String,
    #[arg(short, long)]
    recursive: bool,
    #[arg(
        short,
        long,
        help = "Abilita il logging di debug e salva i log in un file"
    )]
    debug: bool,
    #[arg(short, long, help = "Genera file CSV con i risultati dei filtri")]
    csv: bool,
}

fn main() -> Result<(), EbookErrors> {
    let args = Args::parse();

    let path = PathBuf::from(args.file);
    let epub_files = verify_path(&path, args.recursive)?;

    // Attiva il debug logging se l'opzione debug è specificata
    set_debug_enabled(args.debug);

    debug_log!("Inizio analisi di {} file", epub_files.len());

    let mut indici = 0;
    let mut invalid = 0;

    // Vettore per salvare i risultati per il CSV
    let mut csv_results: Vec<(String, String, String, u32, String, LogMask)> = Vec::new();

    for (i, epub_file) in epub_files.iter().enumerate() {
        debug_log!("\n{:?}", path_tail(&epub_file, 2));
        let start = Instant::now();
        match EpubFile::new(epub_file.to_path_buf()) {
            Ok(mut x) => {
                debug_log!("File caricato con successo");
                debug_log!("Titoli trovati: {:?}", x.titolo);
                debug_log!("Autori trovati: {:?}", x.autore);

                // Esegui ricerca maschera per attivare i log dettagliati
                debug_log!("Iniziando ricerca maschera...");
                let mask_result = x.search_mask();
                debug_log!(
                    "Ricerca maschera completata. Risultato: {}, ID: {}",
                    mask_result,
                    x.mask_id
                );

                let duration = start.elapsed();
                let running_file = epub_file
                    .file_name()
                    .and_then(|f| f.to_str())
                    .unwrap_or("Unknown")
                    .to_string();

                let title = if x.titolo.is_empty() {
                    "N/A".to_string()
                } else {
                    x.titolo.join(", ")
                };
                let author = if x.autore.is_empty() {
                    "N/A".to_string()
                } else {
                    x.autore.join(", ")
                };

                // NUOVO: Processa il libro con il nuovo sistema
                match book_processor::process_epub(&x) {
                    Ok(book_data) => {
                        debug_log!("Book processed successfully");
                        debug_log!("Contents found: {}", book_data.contents.len());

                        // Mostra info estratte
                        if let Some(ref publisher) = book_data.publisher {
                            println!("  publisher: {}", publisher);
                        }
                        if !book_data.contents.is_empty() {
                            println!("  stories: {}", book_data.contents.len());
                            if args.debug {
                                for (idx, content) in book_data.contents.iter().take(5).enumerate()
                                {
                                    let author_name = content
                                        .people
                                        .iter()
                                        .find(|(role, _)| {
                                            matches!(role, crate::books::Roles::Author)
                                        })
                                        .map(|(_, name)| name.as_str())
                                        .unwrap_or("Unknown");
                                    println!(
                                        "    [{}] {} - {}",
                                        idx + 1,
                                        author_name,
                                        content.name
                                    );
                                }
                                if book_data.contents.len() > 5 {
                                    println!("    ... and {} more", book_data.contents.len() - 5);
                                }
                            }
                        }

                        // Salva JSON se in debug mode
                        if args.debug {
                            if let Ok(json) = book_processor::to_json(&book_data) {
                                let json_dir = Path::new("output");
                                if !json_dir.exists() {
                                    let _ = std::fs::create_dir_all(json_dir);
                                }
                                let json_filename =
                                    format!("output/{}.json", running_file.replace(".epub", ""));
                                if let Ok(mut file) = std::fs::File::create(&json_filename) {
                                    use std::io::Write;
                                    let _ = file.write_all(json.as_bytes());
                                    debug_log!("JSON saved to {}", json_filename);
                                }
                            }
                        }
                    }
                    Err(e) => {
                        debug_log!("Error processing book: {}", e);
                    }
                }

                // Salva i dati per il CSV
                if args.csv {
                    csv_results.push((
                        running_file.clone(),
                        title.clone(),
                        author.clone(),
                        x.filter_code as u32,
                        x.mask_id.clone(),
                        x.log_mask.clone(),
                    ));
                }

                println!(
                    "file: {} - rows: {}, time: {:?}",
                    running_file,
                    x.elements.len(),
                    duration
                );
                println!("  title: {}", title);
                println!("  author: {}", author);
                println!("  filter_code: {}, mask_id: {}", x.filter_code, x.mask_id);

                indici += 1;
            }
            Err(e) => {
                eprintln!("Errore nell'elaborazione del file {:?}: {}", epub_file, e);
                invalid += 1;
            }
        };

        // Genera il file CSV se richiesto
        if args.csv && !csv_results.is_empty() {
            generate_csv_report(&csv_results)?;
        }

        // Salva i log di debug per ogni libro se l'opzione debug è attiva
        if args.debug {
            // Crea directory logs se non esiste
            let log_dir = Path::new("logs");
            if !log_dir.exists() {
                if let Err(e) = std::fs::create_dir_all(log_dir) {
                    eprintln!("Errore nella creazione della directory logs: {}", e);
                    continue;
                }
            }

            // Crea un nome file con timestamp e nome epub
            let now = Local::now();

            let book_name = epub_file
                .file_name()
                .and_then(|n| n.to_str())
                .map(|s| s.to_owned())
                .unwrap_or_else(|| format!("book_{i}"));
            let safe_book_name =
                book_name.replace(|c: char| !c.is_ascii_alphanumeric() && c != '-', "_");
            let log_filename = format!(
                "logs/{}_debug_{}.log",
                safe_book_name,
                now.format("%Y%m%d_%H%M%S")
            );

            // Salva il log in un file
            if let Err(e) = save_debug_log_if(true, &log_filename) {
                eprintln!("Errore nel salvare il log di debug: {}", e);
            } else {
                println!("Debug log del libro salvato nel file: {}", log_filename);
            }

            // Pulisci il log per il prossimo libro
            clear_debug_log();
        }
    }
    println!("\nAnalisi completata:");
    println!("  File elaborati con successo: {}", indici);
    println!("  File con errori: {}", invalid);
    println!("  Totale file processati: {}", indici + invalid);

    Ok(())
}

fn generate_csv_report(
    results: &[(String, String, String, u32, String, LogMask)],
) -> Result<(), EbookErrors> {
    // Crea directory reports se non esiste
    let report_dir = Path::new("reports");
    if !report_dir.exists() {
        std::fs::create_dir_all(report_dir)?;
    }

    // Crea un nome file con timestamp
    let now = Local::now();
    let csv_filename = format!(
        "reports/ebook_filters_report_{}.csv",
        now.format("%Y%m%d_%H%M%S")
    );

    let file = File::create(&csv_filename)?;
    let mut writer = BufWriter::new(file);

    // Scrivi l'header del CSV
    writeln!(
        writer,
        "filename;title;author;filter_code;mask_id;{}",
        LogMask::csv_header()
    )?;

    // Scrivi i dati
    for (filename, title, author, filter_code, mask_id, log_mask) in results {
        writeln!(
            writer,
            "{};{};{};{};{};{}",
            escape_csv_field(filename),
            escape_csv_field(title),
            escape_csv_field(author),
            filter_code,
            escape_csv_field(mask_id),
            log_mask.to_csv_row()
        )?;
    }

    writer.flush()?;
    println!("Report CSV salvato in: {}", csv_filename);

    Ok(())
}

fn escape_csv_field(field: &str) -> String {
    // Escape dei caratteri speciali per CSV
    if field.contains(';') || field.contains('\n') || field.contains('\r') || field.contains('"') {
        format!("\"{}\"", field.replace("\"", "\"\""))
    } else {
        field.to_string()
    }
}

fn path_tail(path: impl AsRef<Path>, n_folders: usize) -> String {
    let path_str = path.as_ref().to_string_lossy();
    let separator = if path_str.contains('\\') { '\\' } else { '/' };

    path_str
        .rsplit(separator)
        .take(n_folders + 1)
        .collect::<Vec<_>>()
        .into_iter()
        .rev()
        .collect::<Vec<_>>()
        .join(&separator.to_string())
}
