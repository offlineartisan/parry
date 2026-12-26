use std::env;
use std::path::PathBuf;

fn main() {
    let manifest_dir = PathBuf::from(env::var("CARGO_MANIFEST_DIR").unwrap());
    let rattle_opt_dir = manifest_dir.parent().unwrap();
    let lib_dir = env::var("PARRY_RATTLE_LIB_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(|_| rattle_opt_dir.join("build"));

    println!("cargo:rustc-link-search=native={}", lib_dir.display());
    println!("cargo:rustc-link-lib=dylib=parry_rattle");
    println!("cargo:rustc-link-arg=-Wl,-rpath,{}", lib_dir.display());
    println!("cargo:rerun-if-env-changed=PARRY_RATTLE_LIB_DIR");
    println!("cargo:rerun-if-changed={}", lib_dir.join("libparry_rattle.so").display());
}
