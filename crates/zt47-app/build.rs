fn main() {
    #[cfg(target_os = "windows")]
    {
        println!("cargo:rerun-if-changed=../../pixmaps/gnusim8085.ico");
        // Export NvOptimusEnablement=0 & AmdPowerXpressRequestHighPerformance=0 in PE Export Table
        // so hybrid-GPU laptops prefer power-saving iGPU instead of loading 200+ MB dGPU shader compilers.
        if let Ok(out_dir) = std::env::var("OUT_DIR") {
            let def_path = std::path::PathBuf::from(out_dir).join("igpu_exports.def");
            let def_contents = "EXPORTS\n    NvOptimusEnablement DATA\n    AmdPowerXpressRequestHighPerformance DATA\n";
            if std::fs::write(&def_path, def_contents).is_ok() {
                let target_env = std::env::var("CARGO_CFG_TARGET_ENV").unwrap_or_default();
                if target_env == "msvc" {
                    println!(
                        "cargo:rustc-link-arg-bin=ZT47-Simulator=/DEF:{}",
                        def_path.display()
                    );
                } else {
                    println!(
                        "cargo:rustc-link-arg-bin=ZT47-Simulator={}",
                        def_path.display()
                    );
                }
            }
        }

        let mut res = winresource::WindowsResource::new();
        res.set_icon("../../pixmaps/gnusim8085.ico");
        res.set("ProductName", "ZT47-8085-Sim");
        res.set("FileDescription", "ZT47-8085-Sim — Intel 8085 Microprocessor Studio");
        res.set("LegalCopyright", "Copyright (C) 2003-2026 ZT47 & GNUSim8085 Contributors (GPL-2.0+)");
        let _ = res.compile();
    }
}
