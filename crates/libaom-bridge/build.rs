use std::env;
use std::path::PathBuf;

fn main() {
    println!("cargo:rerun-if-changed=ffi/bridge.h");
    println!("cargo:rerun-if-changed=ffi/bridge.c");
    println!("cargo:rerun-if-env-changed=LIBAOM_SRC");

    let manifest_dir = PathBuf::from(env::var("CARGO_MANIFEST_DIR").expect("CARGO_MANIFEST_DIR"));
    let aom_src = env::var_os("LIBAOM_SRC")
        .map(PathBuf::from)
        .unwrap_or_else(|| manifest_dir.join("../../third_party/libaom"));
    if !aom_src.join("CMakeLists.txt").is_file() {
        panic!(
            "libaom sources not found at {}.\nFetch the vendored encoder first:\n\n    git submodule update --init --depth 1 third_party/libaom\n",
            aom_src.display()
        );
    }

    let arch = env::var("CARGO_CFG_TARGET_ARCH").unwrap_or_default();
    let is_windows = env::var("CARGO_CFG_TARGET_OS").is_ok_and(|os| os == "windows");
    let wants_static_crt = env::var("CARGO_CFG_TARGET_FEATURE")
        .unwrap_or_default()
        .split(',')
        .any(|feature| feature == "crt-static");
    let profile = env::var("PROFILE").unwrap_or_else(|_| "debug".to_string());
    let build_type = if profile == "debug" {
        "Debug"
    } else {
        "Release"
    };

    // Encoder only: no decoder, tools, tests, examples or docs, and a
    // position-independent static library because it ends up in a cdylib.
    let mut cfg = cmake::Config::new(&aom_src);
    cfg.profile(build_type)
        .define("ENABLE_TESTS", "OFF")
        .define("ENABLE_TOOLS", "OFF")
        .define("ENABLE_EXAMPLES", "OFF")
        .define("ENABLE_DOCS", "OFF")
        .define("ENABLE_TESTDATA", "OFF")
        .define("CONFIG_AV1_DECODER", "0")
        .define("CONFIG_WEBM_IO", "0")
        .define("CONFIG_PIC", "1")
        .define("CMAKE_POSITION_INDEPENDENT_CODE", "ON")
        .define("BUILD_SHARED_LIBS", "OFF")
        .define("CMAKE_POLICY_VERSION_MINIMUM", "3.5")
        .build_target("aom");

    // x86 builds need nasm for the assembly kernels; without it libaom falls
    // back to C only, which is several times slower.
    if arch == "x86_64" || arch == "x86" {
        cfg.define("ENABLE_NASM", "ON");
    }
    if is_windows {
        let runtime = if wants_static_crt {
            "MultiThreaded"
        } else {
            "MultiThreadedDLL"
        };
        cfg.define("CMAKE_MSVC_RUNTIME_LIBRARY", runtime);
    }

    let dst = cfg.build();
    let build_root = dst.join("build");
    println!("cargo:rustc-link-search=native={}", build_root.display());
    if is_windows {
        println!(
            "cargo:rustc-link-search=native={}",
            build_root.join(build_type).display()
        );
    }
    println!("cargo:rustc-link-lib=static=aom");
    if env::var("CARGO_CFG_TARGET_OS").is_ok_and(|os| os == "linux") {
        println!("cargo:rustc-link-lib=m");
        println!("cargo:rustc-link-lib=pthread");
    }

    cc::Build::new()
        .file(manifest_dir.join("ffi/bridge.c"))
        .include(manifest_dir.join("ffi"))
        .include(&aom_src)
        .flag_if_supported("-Wno-unused-parameter")
        .compile("lukisan_libaom_bridge");
}
