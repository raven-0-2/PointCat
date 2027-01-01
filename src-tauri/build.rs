fn main() {
    // Newer MinGW GCC adds its own manifest alongside Tauri's. Keep Tauri's
    // Common Controls v6 dependency and all other compiler end files.
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows")
        && std::env::var("CARGO_CFG_TARGET_ENV").as_deref() == Ok("gnu")
    {
        if let Ok(output) = std::process::Command::new("gcc").arg("-dumpspecs").output() {
            let specs = String::from_utf8_lossy(&output.stdout);
            if let Some(line) = specs.lines().skip_while(|l| *l != "*endfile:").nth(1) {
                let rule = "%{!shared:%:if-exists(default-manifest.o%s)}";
                if line.contains(rule) {
                    let path = std::path::PathBuf::from(std::env::var_os("OUT_DIR").unwrap())
                        .join("tauri.specs");
                    std::fs::write(&path, format!("*endfile:\n{}\n\n", line.replace(rule, "")))
                        .unwrap();
                    println!("cargo:rustc-link-arg=-specs={}", path.display());
                }
            }
        }
    }
    tauri_build::build()
}
