//! Module for certain handling of directories and files

use std::{ffi::OsStr, fs::File, io::Write, path::{Path, PathBuf}};


///Returns all files in directory `dir` which match predicate `f(file)`.
pub fn get_files_by(
    dir: &Path,
    f: impl Fn(&str) -> bool
) -> Vec<PathBuf> {
    let mut files = Vec::new();

    for file in dir.read_dir().expect("failed to read directory!") {
        if let Ok(file) = file {
            let path = file.path();
            let strpath = match path.to_str() {
                Some(value) => value,
                None => continue
            };

            if f(strpath) {
                files.push(path);
            }
        }
    }

    files
}

///A safer write to prevent overwriting important data.  
/// 
///If the given `path` already exists, it attempts to rename the old file by
/// appending `.bak` to its extension. If the resulting path *also* exists, 
/// such as if this function had been run before, then it is NOT renamed. This means that 
/// in practice, the oldest or "original" version is kept.
/// 
///After all that, `data` is written to `path`, overwriting any file that still exists at that path.  
/// 
///Thus, after running this function, `file.ext` will be the given `data`, and `file.ext.bak` will be the oldest
/// backup.
pub fn checked_write(
    data: &[u8],
    path: &Path
) -> std::io::Result<()> {
    if path.try_exists()? {
        let to = path.with_added_extension("bak");
        if !to.exists() {
            std::fs::rename(&path, to)?;
        }
    }
    std::fs::write(path, data)
}


///Returns `true` if the given `path` contains `sequence` at any point in its length.
/// 
/// For example, `path/to/my/file` contains `"to/my"`, but not `"your/file"`.
pub fn path_has_sequence(path: &Path, sequence: &[&str]) -> bool {
    path.iter()
        .collect::<Vec<&OsStr>>()
        .windows(sequence.len())
        .any(|w| w==sequence)
}

