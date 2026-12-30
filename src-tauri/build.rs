fn main() {
    println!("cargo:rustc-check-cfg=cfg(native_mac)");
    #[cfg(all(target_os = "macos", feature = "native-mac"))]
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("macos") {
        println!("cargo:rustc-cfg=native_mac");
        println!("cargo:rerun-if-changed=macos/platform.m");
        println!("cargo:rerun-if-changed=macos/wiki.m");
        println!("cargo:rerun-if-changed=macos/image_model.m");
        cc::Build::new()
            .file("macos/platform.m")
            .file("macos/wiki.m")
            .file("macos/image_model.m")
            .flag("-fobjc-arc")
            .flag("-fblocks")
            .flag("-mmacosx-version-min=13.0")
            .flag("-Wno-deprecated-declarations")
            .compile("adelasia_macos");
        for framework in [
            "AppKit",
            "MapKit",
            "PDFKit",
            "CoreLocation",
            "CoreML",
            "CoreImage",
            "ImageIO",
            "CoreText",
        ] {
            println!("cargo:rustc-link-lib=framework={framework}");
        }
    }
    tauri_build::build();
}
