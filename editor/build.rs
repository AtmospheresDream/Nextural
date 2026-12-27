mod luau;

use std::env::var;
use std::path::Path;

fn main() {
    luau::build();
    let of = |name: &str| var(name).unwrap_or_default();
    let windows = of("CARGO_CFG_TARGET_OS") == "windows";
    let (folder, libraries): (String, &[&str]) = if windows {
        (
            format!("windows{}/lib", of("CARGO_CFG_TARGET_POINTER_WIDTH")),
            &[
                "user32", "gdi32", "winmm", "imm32", "ole32", "oleaut32", "version", "uuid",
                "advapi32", "setupapi", "shell32",
            ],
        )
    } else {
        ("linux".into(), &["m"])
    };
    let root =
        var("SDL3_DIR").unwrap_or_else(|_| format!("{}/../build/sdl3", of("CARGO_MANIFEST_DIR")));
    let folder = format!("{root}/{folder}");
    println!("cargo:rerun-if-env-changed=SDL3_DIR");
    println!("cargo:rerun-if-changed={folder}/libSDL3.a");
    if !Path::new(&folder).join("libSDL3.a").exists() {
        println!("cargo:warning=no {folder}/libSDL3.a: run editor/sdl3/build or set SDL3_DIR");
    }
    println!("cargo:rustc-link-search=native={folder}");
    println!("cargo:rustc-link-lib=static=SDL3");
    for library in libraries {
        println!("cargo:rustc-link-lib={library}");
    }
    if windows {
        println!("cargo:rustc-link-arg-bins=-l:libwinpthread.a");
    } else {
        for newer in [
            "hypot",
            "pidfd_spawnp",
            "pidfd_getpid",
            "__isoc23_strtol",
            "__isoc23_strtoul",
            "__isoc23_strtoull",
        ] {
            println!("cargo:rustc-link-arg-bins=-Wl,--wrap={newer}");
        }
    }
}
