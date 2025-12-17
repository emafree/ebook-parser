// ==================== debug_logger.rs ====================
// File dedicato per il debug logger - crea questo file

use std::sync::{Mutex, OnceLock};
use std::fs;
use std::io;
use std::sync::atomic::{AtomicBool, Ordering};

// Variabile globale statica per il debug log
static DEBUG_LOG: OnceLock<Mutex<Vec<String>>> = OnceLock::new();

// Flag globale per abilitare/disabilitare il debug
static DEBUG_ENABLED: AtomicBool = AtomicBool::new(false);

// Funzione per abilitare/disabilitare il debug
pub fn set_debug_enabled(enabled: bool) {
    DEBUG_ENABLED.store(enabled, Ordering::Relaxed);
}

pub fn is_debug_enabled() -> bool {
    DEBUG_ENABLED.load(Ordering::Relaxed)
}

// Funzione helper per ottenere il riferimento al debug log - DEVE essere pubblica
pub fn get_debug_log() -> &'static Mutex<Vec<String>> {
    DEBUG_LOG.get_or_init(|| Mutex::new(Vec::new()))
}

// Macro per semplificare il logging - deve essere pubblica
#[macro_export]
macro_rules! debug_log {
    ($($arg:tt)*) => {
        if $crate::debug_logger::is_debug_enabled() {
            if let Ok(mut log) = $crate::debug_logger::get_debug_log().lock() {
                log.push(format!($($arg)*));
            }
        }
    };
}

// Funzioni pubbliche per gestire il debug log
pub fn save_debug_log_if(condition: bool, filename: &str) -> Result<(), io::Error> {
    if condition {
        if let Ok(log) = get_debug_log().lock() {
            let content = log.join("\n");
            fs::write(filename, content)?;
//            println!("Debug log salvato in: {}", filename);
        }
    }
    Ok(())
}

#[allow(dead_code)]
pub fn clear_debug_log() {
    if let Ok(mut log) = get_debug_log().lock() {
        log.clear();
    }
}

#[allow(dead_code)]
pub fn debug_log_len() -> usize {
    get_debug_log().lock().map(|log| log.len()).unwrap_or(0)
}

