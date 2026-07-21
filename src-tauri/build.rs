fn main() {
    println!("cargo:rerun-if-changed=migrations");
    println!("cargo:rerun-if-changed=../fincept-qt/scripts/yfinance_data.py");
    tauri_build::build()
}
