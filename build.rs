fn main() {
    #[cfg(windows)]
    {
        println!("cargo:rerun-if-changed=assets/ink.rc");
        println!("cargo:rerun-if-changed=assets/icon.ico");
        embed_resource::compile(
            "assets/ink.rc",
            embed_resource::ParamsIncludeDirs(["assets"]),
        )
        .manifest_required()
        .expect("embed dashboard icon");
    }
}
