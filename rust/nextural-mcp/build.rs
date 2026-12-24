use std::fmt::Write;
use std::path::{Path, PathBuf};
use std::{env, fs, io};

const PLACES: [&str; 5] = ["docs/sdk", "docs/spec", "docs/design", "sdk", "examples"];
const KINDS: [&str; 5] = ["md", "luau", "gd", "txt", "json"];

fn walk(dir: &Path, found: &mut Vec<PathBuf>) -> io::Result<()> {
    println!("cargo::rerun-if-changed={}", dir.display());
    if !dir.is_dir() {
        return Ok(());
    }
    for entry in fs::read_dir(dir)? {
        let path = entry?.path();
        if path.is_dir() {
            walk(&path, found)?;
        } else if path
            .extension()
            .is_some_and(|e| KINDS.iter().any(|k| e == *k))
        {
            println!("cargo::rerun-if-changed={}", path.display());
            found.push(path);
        }
    }
    Ok(())
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let root = Path::new(&env::var("CARGO_MANIFEST_DIR")?)
        .join("../..")
        .canonicalize()?;
    let mut table = String::from("pub static FILES: &[(&str, &str)] = &[\n");
    for place in PLACES {
        let mut found = Vec::new();
        walk(&root.join(place), &mut found)?;
        found.sort();
        for path in found {
            let name = path.strip_prefix(&root)?.display().to_string();
            writeln!(table, "({name:?}, include_str!({path:?})),")?;
        }
    }
    table.push_str("];\n");
    fs::write(Path::new(&env::var("OUT_DIR")?).join("docs.rs"), table)?;
    Ok(())
}
