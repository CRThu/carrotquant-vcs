use std::env;
use std::fs;
use std::path::{Path, PathBuf};

fn guess_mime(path: &Path) -> &'static str {
    match path
        .extension()
        .and_then(|e| e.to_str())
        .map(|s| s.to_ascii_lowercase())
        .as_deref()
    {
        Some("html") | Some("htm") => "text/html; charset=utf-8",
        Some("js") | Some("mjs") => "application/javascript; charset=utf-8",
        Some("css") => "text/css; charset=utf-8",
        Some("json") => "application/json; charset=utf-8",
        Some("svg") => "image/svg+xml",
        Some("png") => "image/png",
        Some("jpg") | Some("jpeg") => "image/jpeg",
        Some("webp") => "image/webp",
        Some("gif") => "image/gif",
        Some("ico") => "image/x-icon",
        Some("woff2") => "font/woff2",
        Some("woff") => "font/woff",
        Some("ttf") => "font/ttf",
        Some("wasm") => "application/wasm",
        Some("txt") => "text/plain; charset=utf-8",
        _ => "application/octet-stream",
    }
}

fn collect_files(dir: &Path, out: &mut Vec<PathBuf>) {
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            collect_files(&path, out);
        } else if path.is_file() {
            out.push(path);
        }
    }
}

fn generate_embedded_webui() {
    let manifest_dir = PathBuf::from(env::var("CARGO_MANIFEST_DIR").unwrap());
    let dist_dir = manifest_dir.join("..").join("dist");
    let out_dir = PathBuf::from(env::var("OUT_DIR").unwrap());
    let dest = out_dir.join("embedded_webui.rs");

    println!("cargo:rerun-if-changed={}", dist_dir.display());

    let mut files = Vec::new();
    if dist_dir.is_dir() {
        collect_files(&dist_dir, &mut files);
        files.sort();
    }

    let mut code = String::from(
        "pub struct EmbeddedAsset {\n\
         \tpub path: &'static str,\n\
         \tpub bytes: &'static [u8],\n\
         \tpub mime: &'static str,\n\
         }\n\n\
         pub static EMBEDDED_WEBUI: &[EmbeddedAsset] = &[\n",
    );

    for file in files {
        println!("cargo:rerun-if-changed={}", file.display());
        let rel = match file.strip_prefix(&dist_dir) {
            Ok(r) => r,
            Err(_) => continue,
        };
        let web_path = format!(
            "/{}",
            rel.to_string_lossy().replace('\\', "/")
        );
        let abs_path = fs::canonicalize(&file).unwrap_or(file.clone());
        let mime = guess_mime(&file);
        code.push_str(&format!(
            "\tEmbeddedAsset {{ path: {:?}, bytes: include_bytes!({:?}), mime: {:?} }},\n",
            web_path,
            abs_path.to_string_lossy(),
            mime
        ));
    }
    code.push_str("];\n");

    fs::write(&dest, code).expect("failed to generate embedded_webui.rs");
}

fn main() {
    generate_embedded_webui();
    #[cfg(feature = "gui")]
    tauri_build::build();
}
