fn main() {
    let resources = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("resources/pikafish");
    for artifact in ["pikafish.exe", "Pikafish-source.zip", "pikafish.nnue"] {
        let path = resources.join(artifact);
        println!("cargo:rerun-if-changed={}", path.display());
        assert!(
            path.is_file(),
            "缺少引擎资源 {artifact}，请先在项目根目录执行 pnpm engine:prepare。"
        );
    }
    println!("cargo:rerun-if-changed=icons");
    tauri_build::build()
}
