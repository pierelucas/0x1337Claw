fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    ox1337claw_buildinfo::emit();
}
