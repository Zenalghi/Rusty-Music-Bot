//! Embed the Windows application icon (`assets/ico/waa.ico`) into `rdm-bot.exe`.

fn main() {
    println!("cargo:rerun-if-changed=assets/ico/waa.ico");
    #[cfg(windows)]
    embed_windows_icon();
}

#[cfg(windows)]
fn embed_windows_icon() {
    if std::env::var_os("CARGO_CFG_WINDOWS").is_some()
        && std::path::Path::new("assets/ico/waa.ico").exists()
    {
        let mut res = winresource::WindowsResource::new();
        res.set_icon("assets/ico/waa.ico");
        if let Err(err) = res.compile() {
            panic!("failed to embed Windows icon: {err}");
        }
    }
}
