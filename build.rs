// Made by Kushagra
// Embed the icon and version details into the Windows exe.
fn main() {
    println!("cargo:rerun-if-changed=assets");
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") {
        return;
    }
    let out = std::env::var("OUT_DIR").unwrap() + "/app.res.o";
    let windres = if cfg!(windows) { "windres" } else { "x86_64-w64-mingw32-windres" };
    match std::process::Command::new(windres).args(["--include-dir", "assets", "assets/app.rc", "-O", "coff", "-o", &out]).status() {
        Ok(s) if s.success() => println!("cargo:rustc-link-arg-bins={out}"),
        _ => println!("cargo:warning=windres not found: building without an icon"),
    }
}
