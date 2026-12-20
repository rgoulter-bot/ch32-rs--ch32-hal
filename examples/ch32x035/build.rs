fn main() {
    println!("cargo:rustc-link-arg-bins=--nmagic");
    println!("cargo:rustc-link-arg-bins=-Tlink.x");
    // `pioc_rainbow` runs firmware out of the top 4 KiB of SRAM, which `memory-x`
    // otherwise hands to the stack. Only that binary gets the reservation.
    println!("cargo:rustc-link-search={}", std::env::var("CARGO_MANIFEST_DIR").unwrap());
    println!("cargo:rustc-link-arg-bin=pioc_rainbow=-Tpioc.x");
    println!("cargo:rerun-if-changed=pioc.x");
    // println!("cargo:rustc-link-arg-bins=-Tdefmt.x");

    // Prebuilt libsmart_keymap.a for usb_compositekm_transliterated, like the
    // C firmware's libsmartkeymap target. The .a itself is never committed.
    // NOTE: cargo forwards this package's own `rustc-link-lib` to the lib
    // target only, never to bins (verified: no `-l` on the bin's rustc line),
    // so the `#[link(kind = "static")]` lives on the extern block in
    // usb_compositekm_transliterated/smart_keymap.rs; build.rs only provides
    // the (env-configurable) search path.
    let lib_dir = std::env::var("SMART_KEYMAP_LIB_DIR").unwrap_or_else(|_| {
        "/home/rgoulter/github/rgoulter/smart-keymap/firmware/ch32x035-usb-device-compositekm-c/libsmartkeymap"
            .to_string()
    });
    println!("cargo:rustc-link-search=native={lib_dir}");
    println!("cargo:rerun-if-env-changed=SMART_KEYMAP_LIB_DIR");
}
