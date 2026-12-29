fn main() {
    println!("cargo:rerun-if-env-changed=GITHUB_REPOSITORY");
    tauri_build::build()
}
