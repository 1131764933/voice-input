fn main() {
    let whisper_build = "/home/egama/桌面/whisper.cpp/build";
    println!("cargo:rustc-link-search=native={}/src", whisper_build);
    println!("cargo:rustc-link-search=native={}/ggml/src", whisper_build);
    println!("cargo:rustc-link-lib=dylib=whisper");
    println!("cargo:rustc-link-lib=dylib=ggml");
    println!("cargo:rustc-env=LD_LIBRARY_PATH={}/src:{}/ggml/src", whisper_build, whisper_build);
}
