#![allow(unused)]
use std::io;
use thiserror::Error;
use std::path::{Path, PathBuf};
use scraper::error::SelectorErrorKind;
use zip::ZipArchive;
use epub::doc::EpubDoc; 
use epub::doc::DocError as EpubDocError;

#[derive(Debug, Error)]
pub enum EbookErrors {
    #[error("Impossibile canonicalizzare il percorso '{path}': {source}")]
    Canonicalization {
        path: PathBuf,
        #[source]
        source: io::Error,
    },
    
    #[error("Errore durante l'attraversamento della directory '{path}': {source}")]
    DirectoryTraversal {
        path: PathBuf,
        #[source]
        source: walkdir::Error,
    },
    
    #[error("Errore durante la compilazione della Regex '{pattern}': {source}")]
    RegexCompilation {
        pattern: String,
        #[source]
        source: regex::Error,
    },
    
    #[error("Il percorso specificato non è UTF-8 valido: '{}'", .path.display())]
    PathNotUtf8 { path: PathBuf },
    
    #[error("Errore nell'apertura o lettura del file EPUB '{}': {message}", .path.display())]
    EpubOpen {
        path: PathBuf,
        message: String,
    },
    
    #[error("Errore durante il parsing del selettore CSS '{selector}': {error_message}")]
    SelectorParse {
        selector: String,
        error_message: String,
    },
    
    #[error("Errore I/O generico: {0}")]
    Io(#[from] io::Error),
    
    #[error("Errore durante il parsing del contenuto CSS: {error_message}")]
    CssParse {
        error_message: String,
    },
    
    // Aggiunti per gestire gli errori di zip
    #[error("Errore nell'apertura dell'archivio ZIP: {0}")]
    ZipOpen(#[from] zip::result::ZipError),
    
    #[error("File '{0}' non trovato nell'archivio EPUB")]
    FileNotFound(String),
    
    #[error("Errore di codifica del file '{path}': {message}")]
    EncodingError {
        path: String,
        message: String,
    },
    
    #[error("Errore durante l'operazione EPUB: {source}")]
    EpubDocError {
        #[from]
        source: EpubDocError,
    },
    
    #[error("Level overflow")]
    LevelOverflow { level: usize },
    
    // Nuova variante per gli errori degli strumenti esterni
    #[error("Errore nell'esecuzione di uno strumento esterno: {0}")]
    ExternalToolError(String),
    
    // Puoi aggiungere ulteriori varianti per errori specifici di EPUBCheck
    #[error("Errore di validazione EPUB: {path} - {message}")]
    EpubValidationError {
        path: PathBuf,
        message: String,
    },
    
    // Nuova variante per gli errori di ricerca nei documenti EPUB
    #[error("Errore durante la ricerca nel documento EPUB: {message}")]
    SearchError {
        message: String,
    },
    
    // NUOVI ERRORI per le funzionalità di ricerca e navigazione
    
    #[error("Errore di navigazione: {message}")]
    Navigation {
        message: String,
    },
    
    #[error("Nessun risultato trovato per il pattern di ricerca '{pattern}'")]
    NoSearchResults {
        pattern: String,
    },
    
    #[error("Errore nel selettore di nodo: impossibile trovare l'elemento con il selettore '{selector}'")]
    NodeSelectorError {
        selector: String,
    },
    
    #[error("Indice non valido: l'indice {index} è fuori dai limiti (risultati totali: {total})")]
    InvalidIndex {
        index: usize,
        total: usize,
    },
    
    #[error("Risultato di ricerca non valido o danneggiato")]
    InvalidSearchResult,
    
    #[error("Impossibile analizzare il documento HTML/XHTML: {message}")]
    HtmlParseError {
        message: String,
    },
    
    #[error("Errore di accesso al DOM: {message}")]
    DomAccessError {
        message: String,
    },
    
    #[error("Risorsa non trovata: {resource_id}")]
    ResourceNotFound {
        resource_id: String, 
    },
    
    #[error("Non è possibile navigare a un risultato senza prima effettuare una ricerca")]
    NoSearchPerformed,
}

pub fn setup_logger() -> Result<(), fern::InitError> {
    fern::Dispatch::new()
        .format(|out, message, record| {
            out.finish(format_args!(
                "{}[{}][{}] {}",
                chrono::Local::now().format("[%Y-%m-%d][%H:%M:%S]"),
                record.target(),
                record.level(),
                message
            ))
        })
        .level(log::LevelFilter::Debug)
        .chain(std::io::stdout())
        .chain(fern::log_file("output.log")?)
        .apply()?;
    Ok(())
}
