fn main() {
    println!("cargo:rerun-if-changed=files");
    if !std::path::Path::new("files/game.html").exists() {
        panic!("Run `npm run prepare-files` in the lan folder first.");
    }
    tauri_build::build()
}
