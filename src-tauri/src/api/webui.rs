use axum::{
    body::Body,
    extract::Request,
    http::{header, StatusCode},
    response::Response,
};

include!(concat!(env!("OUT_DIR"), "/embedded_webui.rs"));

fn find_asset(web_path: &str) -> Option<&'static EmbeddedAsset> {
    EMBEDDED_WEBUI.iter().find(|a| a.path == web_path)
}

/// 同源托管内嵌 Web UI（供 `cqvcs server` 与 `cqvcs-gui` 共享单一实现，零外部运行期依赖）
pub async fn serve_embedded_webui(req: Request) -> Response {
    let raw_path = req.uri().path();
    // 未匹配的 API 路径严禁回退到 index.html，避免吞掉 404
    if raw_path == "/api" || raw_path.starts_with("/api/") {
        return Response::builder()
            .status(StatusCode::NOT_FOUND)
            .body(Body::empty())
            .unwrap();
    }

    if EMBEDDED_WEBUI.is_empty() {
        return Response::builder()
            .status(StatusCode::NOT_FOUND)
            .header(header::CONTENT_TYPE, "text/plain; charset=utf-8")
            .body(Body::from(
                "Web UI 未嵌入（请先在项目根目录运行 bun run build 后重新编译）",
            ))
            .unwrap();
    }

    let normalized = if raw_path == "/" || raw_path.is_empty() {
        "/index.html".to_string()
    } else if raw_path.starts_with('/') {
        raw_path.to_string()
    } else {
        format!("/{}", raw_path)
    };

    let asset = find_asset(&normalized).or_else(|| {
        let leaf = normalized.rsplit('/').next().unwrap_or("");
        if !leaf.contains('.') {
            find_asset("/index.html")
        } else {
            None
        }
    });

    match asset {
        Some(asset) => Response::builder()
            .status(StatusCode::OK)
            .header(header::CONTENT_TYPE, asset.mime)
            .header(header::X_CONTENT_TYPE_OPTIONS, "nosniff")
            .header(header::REFERRER_POLICY, "no-referrer")
            .body(Body::from(asset.bytes))
            .unwrap(),
        None => Response::builder()
            .status(StatusCode::NOT_FOUND)
            .body(Body::empty())
            .unwrap(),
    }
}
