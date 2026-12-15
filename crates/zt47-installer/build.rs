use std::path::PathBuf;

fn main() {
    println!("cargo:rerun-if-env-changed=ZT47_PAYLOAD_TGZ");
    if let Ok(custom_tgz) = std::env::var("ZT47_PAYLOAD_TGZ") {
        let p = PathBuf::from(&custom_tgz);
        if p.is_file() {
            println!("cargo:rerun-if-changed={}", p.display());
            println!("cargo:rustc-env=ZT47_RESOLVED_PAYLOAD={}", p.display());
        } else {
            emit_fallback_payload();
        }
    } else {
        emit_fallback_payload();
    }

    #[cfg(target_os = "windows")]
    {
        println!("cargo:rerun-if-changed=../../pixmaps/gnusim8085.ico");
        let mut res = winresource::WindowsResource::new();
        res.set_icon("../../pixmaps/gnusim8085.ico");
        res.set("ProductName", "ZT47-8085-Sim Setup");
        res.set("FileDescription", "ZT47-8085-Sim Pure-Rust Setup Wizard & Uninstaller");
        res.set(
            "LegalCopyright",
            "Copyright (C) 2003-2026 Zanwer-T & GNUSim8085 Contributors (GPL-2.0+)",
        );
        let _ = res.compile();
    }
}

fn emit_fallback_payload() {
    let out_dir = PathBuf::from(std::env::var("OUT_DIR").unwrap_or_else(|_| ".".to_string()));
    let fallback = out_dir.join("empty_payload.tar.gz");
    // Valid minimal 20-byte empty gzip stream so `cargo check` / `cargo test` succeed without pre-packed release payload
    let empty_gz: [u8; 20] = [
        0x1f, 0x8b, 0x08, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0xff, 0x03, 0x00, 0x00, 0x00, 0x00,
        0x00, 0x00, 0x00, 0x00, 0x00,
    ];
    let _ = std::fs::write(&fallback, empty_gz);
    println!(
        "cargo:rustc-env=ZT47_RESOLVED_PAYLOAD={}",
        fallback.display()
    );
}
