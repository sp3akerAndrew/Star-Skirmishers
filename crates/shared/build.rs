//! Both the browser and the server are built from this crate. A number made from its source tells whether two builds
//! play by the same rules, so the server can refuse an old copy of the game.
use std::{env, fs, path::Path};

fn main() {
    let mut files: Vec<_> = fs::read_dir("src").unwrap().map(|f| f.unwrap().path()).collect();
    files.sort();
    let mut hash = 0x811c_9dc5u32;
    for file in files {
        println!("cargo:rerun-if-changed={}", file.display());
        for byte in fs::read(file).unwrap().into_iter().filter(|b| *b != b'\r') {
            hash = (hash ^ u32::from(byte)).wrapping_mul(0x0100_0193);
        }
    }
    println!("cargo:rerun-if-changed=src");
    let out = Path::new(&env::var("OUT_DIR").unwrap()).join("version.rs");
    fs::write(out, format!("pub const VERSION: u32 = {hash};\n")).unwrap();
}
