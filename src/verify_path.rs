use std::path::{Path, PathBuf};
use walkdir::WalkDir;
use crate::errors::EbookErrors;

pub fn verify_path(
    path_ref: impl AsRef<Path>,
    recursive: bool,
) -> Result<Vec<PathBuf>, EbookErrors> {
    let initial_path = path_ref.as_ref();
    let mut files = Vec::<PathBuf>::new();

    let canonical_path = initial_path.canonicalize().map_err(|e| {
        EbookErrors::Canonicalization {
            path: initial_path.to_path_buf(),
            source: e,
        }
    })?;

    if canonical_path.is_file() {
        if let Some(ext) = canonical_path.extension().and_then(|s| s.to_str()) {
            if ext.eq_ignore_ascii_case("epub") {
                files.push(canonical_path);
            }
        }
    } else if canonical_path.is_dir() {
        let mut walker = WalkDir::new(&canonical_path);
        if !recursive {
            walker = walker.max_depth(1);
        }

        for entry_result in walker.into_iter() {
            let entry = entry_result.map_err(|e| EbookErrors::DirectoryTraversal {
                path: canonical_path.clone(),
                source: e,
            })?;

            let entry_path = entry.path();

            if entry.file_type().is_file() {
                if let Some(ext) = entry_path.extension().and_then(|s| s.to_str()) {
                    if ext.eq_ignore_ascii_case("epub") {
                        files.push(entry_path.to_path_buf());
                    }
                }
            }
        }
    }

    Ok(files)
}
