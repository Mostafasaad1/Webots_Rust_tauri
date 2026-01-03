fn main() {
    let webots_path = "/usr/local/webots";
    println!("cargo:rustc-link-search=native={}/lib/controller", webots_path);
    println!("cargo:rustc-link-lib=dylib=Controller");
    println!("cargo:rustc-env=LD_LIBRARY_PATH={}/lib/controller", webots_path);
}