//! 格间 GEJIAN · 服务端。
//!
//! 职责很克制：把编译进二进制的前端（HTML + WASM）发出去，
//! 并把空间数据（state.json）和物品照片落到可挂载的数据目录，供所有设备共享。
//!
//! 环境变量：
//!   GEJIAN_DATA  数据目录，默认 ./data
//!   GEJIAN_BIND  监听地址，默认 0.0.0.0:8080
use axum::body::Bytes;
use axum::extract::{DefaultBodyLimit, Path, State};
use axum::http::{header, HeaderMap, HeaderValue, StatusCode};
use axum::response::{IntoResponse, Response};
use axum::routing::{delete, get, post, put};
use axum::Router;
use serde_json::Value;
use std::path::{Path as FsPath, PathBuf};

/// 前端资源在编译期嵌入，因此运行时只依赖一个可执行文件
const INDEX: &str = include_str!("../../web/static/index.html");
const GLUE: &str = include_str!("../../web/static/pkg/app.js");
const WASM: &[u8] = include_bytes!("../../web/static/pkg/app_bg.wasm");
const MAX_UPLOAD: usize = 12 * 1024 * 1024;

#[derive(Clone)]
struct App {
    data_dir: PathBuf,
}

fn text_response(mime: &'static str, body: impl IntoResponse) -> Response {
    ([(header::CONTENT_TYPE, HeaderValue::from_static(mime)), (header::CACHE_CONTROL, HeaderValue::from_static("no-cache"))], body).into_response()
}

async fn index() -> Response {
    text_response("text/html; charset=utf-8", INDEX)
}

async fn pkg_js() -> Response {
    text_response("application/javascript; charset=utf-8", GLUE)
}

async fn pkg_wasm() -> Response {
    text_response("application/wasm", WASM)
}

async fn healthz() -> Response {
    text_response("text/plain; charset=utf-8", "ok")
}

async fn get_state(State(app): State<App>) -> Response {
    let path = app.data_dir.join("state.json");
    match std::fs::read(&path) {
        Ok(bytes) => text_response("application/json; charset=utf-8", bytes),
        // 尚未保存过：返回空数据，前端会使用内置示例并回写
        Err(_) => text_response("application/json; charset=utf-8", "{\"rooms\":[],\"items\":[]}"),
    }
}

/// 整份保存：先写临时文件再原子重命名，避免断电 / 中断留下半截 JSON
async fn put_state(State(app): State<App>, body: Bytes) -> Response {
    let parsed: Result<Value, _> = serde_json::from_slice(&body);
    match parsed {
        Ok(v) if v.is_object() => {
            if let Err(e) = std::fs::create_dir_all(&app.data_dir) {
                return (StatusCode::INTERNAL_SERVER_ERROR, format!("create data dir: {e}")).into_response();
            }
            let tmp = app.data_dir.join("state.json.tmp");
            let dst = app.data_dir.join("state.json");
            let write = std::fs::write(&tmp, &body).and_then(|_| std::fs::rename(&tmp, &dst));
            match write {
                Ok(()) => text_response("application/json; charset=utf-8", "{\"ok\":true}"),
                Err(e) => (StatusCode::INTERNAL_SERVER_ERROR, format!("save state: {e}")).into_response(),
            }
        }
        _ => (StatusCode::BAD_REQUEST, "body must be a JSON object").into_response(),
    }
}

/// 只允许安全的 id 字符，杜绝路径穿越
fn safe_id(id: &str) -> bool {
    !id.is_empty() && id.len() <= 64 && id.chars().all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-')
}

fn ext_of(mime: &str) -> &'static str {
    match mime.split(';').next().unwrap_or("").trim() {
        "image/png" => "png",
        "image/webp" => "webp",
        "image/gif" => "gif",
        "image/heic" | "image/heif" => "heic",
        _ => "jpg",
    }
}

fn mime_of(ext: &str) -> &'static str {
    match ext {
        "png" => "image/png",
        "webp" => "image/webp",
        "gif" => "image/gif",
        "heic" => "image/heic",
        _ => "image/jpeg",
    }
}

fn photo_path(app: &App, id: &str) -> Option<(PathBuf, &'static str)> {
    let dir = app.data_dir.join("photos");
    for ext in ["jpg", "png", "webp", "gif", "heic"] {
        let p = dir.join(format!("{id}.{ext}"));
        if p.is_file() {
            return Some((p, mime_of(ext)));
        }
    }
    None
}

async fn upload_photo(State(app): State<App>, Path(id): Path<String>, headers: HeaderMap, body: Bytes) -> Response {
    if !safe_id(&id) {
        return (StatusCode::BAD_REQUEST, "invalid item id").into_response();
    }
    if body.len() > MAX_UPLOAD {
        return (StatusCode::PAYLOAD_TOO_LARGE, "photo exceeds 12 MB").into_response();
    }
    let mime = headers.get(header::CONTENT_TYPE).and_then(|v| v.to_str().ok()).unwrap_or("");
    let dir = app.data_dir.join("photos");
    if let Err(e) = std::fs::create_dir_all(&dir) {
        return (StatusCode::INTERNAL_SERVER_ERROR, format!("create photos dir: {e}")).into_response();
    }
    // 同一件物品只保留一张照片：先清掉旧扩展名的文件
    for ext in ["jpg", "png", "webp", "gif", "heic"] {
        let _ = std::fs::remove_file(dir.join(format!("{id}.{ext}")));
    }
    let tmp = dir.join(format!("{id}.tmp"));
    let dst = dir.join(format!("{id}.{}", ext_of(mime)));
    match std::fs::write(&tmp, &body).and_then(|_| std::fs::rename(&tmp, &dst)) {
        Ok(()) => text_response("application/json; charset=utf-8", "{\"ok\":true}"),
        Err(e) => (StatusCode::INTERNAL_SERVER_ERROR, format!("save photo: {e}")).into_response(),
    }
}

async fn delete_photo(State(app): State<App>, Path(id): Path<String>) -> Response {
    if !safe_id(&id) {
        return (StatusCode::BAD_REQUEST, "invalid item id").into_response();
    }
    let dir = app.data_dir.join("photos");
    for ext in ["jpg", "png", "webp", "gif", "heic"] {
        let _ = std::fs::remove_file(dir.join(format!("{id}.{ext}")));
    }
    text_response("application/json; charset=utf-8", "{\"ok\":true}")
}

async fn get_photo(State(app): State<App>, Path(id): Path<String>) -> Response {
    if !safe_id(&id) {
        return (StatusCode::BAD_REQUEST, "invalid item id").into_response();
    }
    match photo_path(&app, &id).and_then(|(p, m)| std::fs::read(FsPath::new(&p)).ok().map(|b| (b, m))) {
        Some((bytes, mime)) => {
            let mut resp = bytes.into_response();
            let headers = resp.headers_mut();
            headers.insert(header::CONTENT_TYPE, HeaderValue::from_str(mime).unwrap_or(HeaderValue::from_static("application/octet-stream")));
            headers.insert(header::CACHE_CONTROL, HeaderValue::from_static("no-cache"));
            resp
        }
        None => (StatusCode::NOT_FOUND, "no photo").into_response(),
    }
}

fn main() {
    let data_dir = PathBuf::from(std::env::var("GEJIAN_DATA").unwrap_or_else(|_| "./data".into()));
    let bind = std::env::var("GEJIAN_BIND").unwrap_or_else(|_| "0.0.0.0:8080".into());
    let _ = std::fs::create_dir_all(data_dir.join("photos"));
    let app = Router::new()
        .route("/", get(index))
        .route("/index.html", get(index))
        .route("/pkg/app.js", get(pkg_js))
        .route("/pkg/app_bg.wasm", get(pkg_wasm))
        .route("/healthz", get(healthz))
        .route("/api/state", get(get_state).put(put_state))
        .route("/api/items/{id}/photo", post(upload_photo).delete(delete_photo).get(get_photo))
        .layer(DefaultBodyLimit::max(MAX_UPLOAD + 1024 * 1024))
        .with_state(App { data_dir: data_dir.clone() });

    let runtime = tokio::runtime::Builder::new_multi_thread().enable_all().build().expect("tokio runtime");
    runtime.block_on(async move {
        let listener = tokio::net::TcpListener::bind(&bind).await.unwrap_or_else(|e| panic!("listen {bind}: {e}"));
        eprintln!("格间 GEJIAN 已启动：http://{bind}  数据目录：{}", data_dir.display());
        axum::serve(listener, app).await.expect("server");
    });
}
