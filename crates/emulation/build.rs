fn main() {
    println!("cargo:rerun-if-changed=src/log_shim.c");
    cc::Build::new().file("src/log_shim.c").warnings(false).compile("retroplay_log_shim");
}
