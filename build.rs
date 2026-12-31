//! Collects every `pets/*.pet` file so that adding a pet never requires touching Rust code.

use std::{env, fmt::Write, fs, path::Path};

fn main() {
    println!("cargo:rerun-if-changed=pets");
    let root = env::var("CARGO_MANIFEST_DIR").unwrap();
    let mut files: Vec<_> = fs::read_dir(Path::new(&root).join("pets"))
        .expect("the pets folder is missing")
        .map(|entry| entry.unwrap().path())
        .filter(|path| path.extension().is_some_and(|ext| ext == "pet"))
        .collect();
    files.sort();

    let mut out = String::from("pub static BUILTIN: &[(&str, &str)] = &[\n");
    for path in files {
        let id = path.file_stem().unwrap().to_str().unwrap();
        writeln!(
            out,
            "    ({id:?}, include_str!({:?})),",
            path.display().to_string()
        )
        .unwrap();
    }
    out.push_str("];\n");
    fs::write(
        Path::new(&env::var("OUT_DIR").unwrap()).join("builtin.rs"),
        out,
    )
    .unwrap();
}
