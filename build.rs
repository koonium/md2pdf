use std::env;
use std::fs;
use std::path::PathBuf;

fn main() {
    println!("cargo:rerun-if-changed=assets/fonts");

    let out_dir = PathBuf::from(env::var("OUT_DIR").unwrap());
    let dest = out_dir.join("embedded_fonts.rs");

    let mut entries = Vec::new();
    if let Ok(read_dir) = fs::read_dir("assets/fonts") {
        for entry in read_dir.flatten() {
            let path = entry.path();
            let ext = path
                .extension()
                .and_then(|e| e.to_str())
                .map(|s| s.to_ascii_lowercase());
            if matches!(ext.as_deref(), Some("ttf" | "otf")) {
                if let Ok(abs) = fs::canonicalize(&path) {
                    entries.push(abs);
                }
            }
        }
    }
    entries.sort();

    let mut code = String::from("pub static CUSTOM_FONTS: &[&[u8]] = &[\n");
    for path in entries {
        code.push_str(&format!("    include_bytes!({:?}),\n", path));
    }
    code.push_str("];\n");

    fs::write(dest, code).unwrap();
}
