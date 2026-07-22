fn main() {
    println!("cargo:rerun-if-changed=migrations");
    println!("cargo:rerun-if-changed=../fincept-qt/scripts");
    tauri_build::build()
}
