//! 格间 GEJIAN · 多用户服务端。
//!
//! 前端（HTML + WASM）在编译期嵌入；业务数据与照片按用户隔离落到
//! GEJIAN_DATA/u_<用户ID>/ 下，会话与账号保存在 GEJIAN_DATA 根目录。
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
use rand::RngCore;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::collections::HashMap;
use std::path::{Path as FsPath, PathBuf};

const INDEX: &str = include_str!("../../web/static/index.html");
const GLUE: &str = include_str!("../../web/static/pkg/app.js");
const WASM: &[u8] = include_bytes!("../../web/static/pkg/app_bg.wasm");
const MAX_UPLOAD: usize = 12 * 1024 * 1024;
const COOKIE: &str = "gejian_sid";
const SESSION_MAX_AGE: u64 = 60 * 60 * 24 * 30;

#[derive(Clone, Debug, Serialize, Deserialize)]
struct User {
    id: String,
    username: String,
    salt: String,
    hash: String,
    #[serde(default)]
    admin: bool,
    #[serde(default)]
    created: u64,
}

#[derive(Default, Serialize, Deserialize)]
struct UsersFile {
    #[serde(default)]
    users: Vec<User>,
}

#[derive(Default, Serialize, Deserialize)]
struct SessionsFile {
    #[serde(default)]
    sessions: HashMap<String, String>,
}

#[derive(Clone)]
struct App {
    data_dir: PathBuf,
}

/* ------------------------------------------------------------------ 基础工具 */
fn text_response(mime: &'static str, body: impl IntoResponse) -> Response {
    (
        [
            (header::CONTENT_TYPE, HeaderValue::from_static(mime)),
            (header::CACHE_CONTROL, HeaderValue::from_static("no-cache")),
        ],
        body,
    )
        .into_response()
}
fn json_response(v: Value) -> Response {
    text_response("application/json; charset=utf-8", v.to_string())
}
fn err(code: StatusCode, msg: &str) -> Response {
    (
        code,
        [(header::CONTENT_TYPE, HeaderValue::from_static("application/json; charset=utf-8"))],
        json!({"message": msg}).to_string(),
    )
        .into_response()
}
fn unauthorized() -> Response {
    err(StatusCode::UNAUTHORIZED, "请先登录")
}
fn safe_id(id: &str) -> bool {
    !id.is_empty()
        && id.len() <= 64
        && id
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-')
}
fn now_secs() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}
fn rand_hex(bytes: usize) -> String {
    let mut buf = vec![0u8; bytes];
    rand::thread_rng().fill_bytes(&mut buf);
    buf.iter().map(|b| format!("{:02x}", b)).collect()
}
fn hash_pw(salt: &str, pw: &str) -> String {
    let mut h = Sha256::new();
    h.update(salt.as_bytes());
    h.update(b"|");
    h.update(pw.as_bytes());
    let mut cur = h.finalize().to_vec();
    for _ in 0..4096 {
        let mut d = Sha256::new();
        d.update(&cur);
        d.update(salt.as_bytes());
        cur = d.finalize().to_vec();
    }
    cur.iter().map(|b| format!("{:02x}", b)).collect()
}
fn verify_pw(u: &User, pw: &str) -> bool {
    hash_pw(&u.salt, pw) == u.hash
}
fn read_json<T: for<'de> Deserialize<'de> + Default>(p: &PathBuf) -> T {
    std::fs::read(p)
        .ok()
        .and_then(|b| serde_json::from_slice(&b).ok())
        .unwrap_or_default()
}
fn write_json_atomic<T: Serialize>(p: &PathBuf, v: &T) -> std::io::Result<()> {
    if let Some(dir) = p.parent() {
        std::fs::create_dir_all(dir)?;
    }
    let tmp = p.with_extension("tmp");
    let bytes = serde_json::to_vec(v).map_err(|e| std::io::Error::other(e.to_string()))?;
    std::fs::write(&tmp, &bytes)?;
    std::fs::rename(&tmp, p)
}
fn users_path(app: &App) -> PathBuf {
    app.data_dir.join("users.json")
}
fn sessions_path(app: &App) -> PathBuf {
    app.data_dir.join("sessions.json")
}
fn user_dir(app: &App, uid: &str) -> Option<PathBuf> {
    if safe_id(uid) && uid.starts_with("u_") {
        Some(app.data_dir.join(uid))
    } else {
        None
    }
}
fn cookie_value(headers: &HeaderMap, name: &str) -> Option<String> {
    headers
        .get(header::COOKIE)
        .and_then(|v| v.to_str().ok())
        .and_then(|s| {
            s.split(';')
                .map(|p| p.trim())
                .find(|p| p.starts_with(name))
                .map(|p| p[name.len()..].trim_start_matches('=').to_string())
        })
}
fn session_uid(app: &App, headers: &HeaderMap) -> Option<String> {
    let token = cookie_value(headers, COOKIE)?;
    let sessions: SessionsFile = read_json(&sessions_path(app));
    let uid = sessions.sessions.get(&token)?.clone();
    let users: UsersFile = read_json(&users_path(app));
    if users.users.iter().any(|u| u.id == uid) {
        Some(uid)
    } else {
        None
    }
}
fn require_user(app: &App, headers: &HeaderMap) -> Result<String, Response> {
    session_uid(app, headers).ok_or_else(unauthorized)
}
fn cookie_header(token: &str, max_age: u64) -> HeaderValue {
    HeaderValue::from_str(&format!(
        "{COOKIE}={token}; Path=/; HttpOnly; SameSite=Lax; Max-Age={max_age}"
    ))
    .unwrap_or(HeaderValue::from_static(""))
}
fn with_cookie(mut resp: Response, token: &str, max_age: u64) -> Response {
    resp.headers_mut()
        .insert(header::SET_COOKIE, cookie_header(token, max_age));
    resp
}
fn public_user(u: &User) -> Value {
    json!({"id": u.id, "username": u.username, "admin": u.admin, "created": u.created})
}
fn create_session(app: &App, uid: &str) -> String {
    let token = rand_hex(24);
    let mut s: SessionsFile = read_json(&sessions_path(app));
    s.sessions.insert(token.clone(), uid.to_string());
    let _ = write_json_atomic(&sessions_path(app), &s);
    token
}
fn create_user(app: &App, username: &str, password: &str, admin: bool) -> Result<User, String> {
    let username = username.trim();
    if username.len() < 2 || username.len() > 32 || !username.chars().all(|c| c.is_alphanumeric() || "_-.".contains(c)) {
        return Err("用户名需 2–32 位字母、数字、下划线、点或短横线".into());
    }
    if password.len() < 6 || password.len() > 128 {
        return Err("密码至少 6 位".into());
    }
    let mut f: UsersFile = read_json(&users_path(app));
    if f.users.iter().any(|u| u.username.eq_ignore_ascii_case(username)) {
        return Err("用户名已存在".into());
    }
    let salt = rand_hex(16);
    let hash = hash_pw(&salt, password);
    let u = User { id: format!("u_{}", rand_hex(6)), username: username.to_string(), salt, hash, admin, created: now_secs() };
    f.users.push(u.clone());
    write_json_atomic(&users_path(app), &f).map_err(|e| format!("保存账号失败：{e}"))?;
    if let Some(dir) = user_dir(app, &u.id) {
        let _ = std::fs::create_dir_all(dir.join("photos"));
        // 首次初始化：把旧版单用户文件迁移到第一个账号下
        if admin {
            let old_state = app.data_dir.join("state.json");
            let new_state = dir.join("state.json");
            if old_state.is_file() && !new_state.exists() {
                let _ = std::fs::rename(&old_state, &new_state);
            }
            let old_photos = app.data_dir.join("photos");
            let new_photos = dir.join("photos");
            if old_photos.is_dir() && !new_photos.exists() {
                let _ = std::fs::rename(&old_photos, &new_photos);
            } else if old_photos.is_dir() {
                if let Ok(entries) = std::fs::read_dir(&old_photos) {
                    for e in entries.flatten() {
                        let dst = new_photos.join(e.file_name());
                        if !dst.exists() {
                            let _ = std::fs::rename(e.path(), dst);
                        }
                    }
                }
            }
        }
    }
    Ok(u)
}

/* ------------------------------------------------------------------ 静态资源 */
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

/* ------------------------------------------------------------------ 认证 */
async fn auth_me(State(app): State<App>, headers: HeaderMap) -> Response {
    let users: UsersFile = read_json(&users_path(&app));
    let user = session_uid(&app, &headers).and_then(|uid| users.users.iter().find(|u| u.id == uid).map(public_user));
    json_response(json!({"user": user, "needs_setup": users.users.is_empty()}))
}

async fn auth_setup(State(app): State<App>, headers: HeaderMap, body: Bytes) -> Response {
    let users: UsersFile = read_json(&users_path(&app));
    if !users.users.is_empty() {
        return err(StatusCode::CONFLICT, "账号已初始化，请直接登录");
    }
    let v: Value = match serde_json::from_slice(&body) {
        Ok(v) => v,
        Err(_) => return err(StatusCode::BAD_REQUEST, "请求格式错误"),
    };
    let username = v.get("username").and_then(|x| x.as_str()).unwrap_or("");
    let password = v.get("password").and_then(|x| x.as_str()).unwrap_or("");
    let u = match create_user(&app, username, password, true) {
        Ok(u) => u,
        Err(e) => return err(StatusCode::BAD_REQUEST, &e),
    };
    let token = create_session(&app, &u.id);
    with_cookie(json_response(json!({"user": public_user(&u)})), &token, SESSION_MAX_AGE)
}

async fn auth_login(State(app): State<App>, body: Bytes) -> Response {
    let v: Value = match serde_json::from_slice(&body) {
        Ok(v) => v,
        Err(_) => return err(StatusCode::BAD_REQUEST, "请求格式错误"),
    };
    let username = v.get("username").and_then(|x| x.as_str()).unwrap_or("").trim();
    let password = v.get("password").and_then(|x| x.as_str()).unwrap_or("");
    let users: UsersFile = read_json(&users_path(&app));
    match users.users.iter().find(|u| u.username.eq_ignore_ascii_case(username)) {
        Some(u) if verify_pw(u, password) => {
            let token = create_session(&app, &u.id);
            with_cookie(json_response(json!({"user": public_user(u)})), &token, SESSION_MAX_AGE)
        }
        _ => err(StatusCode::UNAUTHORIZED, "用户名或密码不正确"),
    }
}

async fn auth_logout(State(app): State<App>, headers: HeaderMap) -> Response {
    if let Some(token) = cookie_value(&headers, COOKIE) {
        let mut s: SessionsFile = read_json(&sessions_path(&app));
        if s.sessions.remove(&token).is_some() {
            let _ = write_json_atomic(&sessions_path(&app), &s);
        }
    }
    with_cookie(json_response(json!({"ok": true})), "", 0)
}

async fn auth_register(State(app): State<App>, headers: HeaderMap, body: Bytes) -> Response {
    let users: UsersFile = read_json(&users_path(&app));
    match session_uid(&app, &headers).and_then(|uid| users.users.iter().find(|u| u.id == uid)) {
        Some(admin) if admin.admin => {}
        _ => return err(StatusCode::FORBIDDEN, "仅管理员可添加用户"),
    }
    let v: Value = match serde_json::from_slice(&body) {
        Ok(v) => v,
        Err(_) => return err(StatusCode::BAD_REQUEST, "请求格式错误"),
    };
    let username = v.get("username").and_then(|x| x.as_str()).unwrap_or("");
    let password = v.get("password").and_then(|x| x.as_str()).unwrap_or("");
    let make_admin = v.get("admin").and_then(|x| x.as_bool()).unwrap_or(false);
    match create_user(&app, username, password, make_admin) {
        Ok(u) => json_response(json!({"user": public_user(&u)})),
        Err(e) => err(StatusCode::BAD_REQUEST, &e),
    }
}

async fn auth_password(State(app): State<App>, headers: HeaderMap, body: Bytes) -> Response {
    let uid = match require_user(&app, &headers) {
        Ok(uid) => uid,
        Err(r) => return r,
    };
    let v: Value = match serde_json::from_slice(&body) {
        Ok(v) => v,
        Err(_) => return err(StatusCode::BAD_REQUEST, "请求格式错误"),
    };
    let old = v.get("old").and_then(|x| x.as_str()).unwrap_or("");
    let new = v.get("new").and_then(|x| x.as_str()).unwrap_or("");
    let mut f: UsersFile = read_json(&users_path(&app));
    let Some(u) = f.users.iter_mut().find(|u| u.id == uid) else {
        return unauthorized();
    };
    if !verify_pw(u, old) {
        return err(StatusCode::BAD_REQUEST, "原密码不正确");
    }
    if new.len() < 6 || new.len() > 128 {
        return err(StatusCode::BAD_REQUEST, "新密码至少 6 位");
    }
    u.salt = rand_hex(16);
    u.hash = hash_pw(&u.salt, new);
    match write_json_atomic(&users_path(&app), &f) {
        Ok(()) => json_response(json!({"ok": true})),
        Err(e) => err(StatusCode::INTERNAL_SERVER_ERROR, &format!("保存失败：{e}")),
    }
}

async fn list_users(State(app): State<App>, headers: HeaderMap) -> Response {
    let users: UsersFile = read_json(&users_path(&app));
    match session_uid(&app, &headers).and_then(|uid| users.users.iter().find(|u| u.id == uid)) {
        Some(u) if u.admin => json_response(json!({"users": users.users.iter().map(public_user).collect::<Vec<_>>()})),
        _ => err(StatusCode::FORBIDDEN, "仅管理员可查看用户列表"),
    }
}

async fn delete_user(State(app): State<App>, headers: HeaderMap, Path(id): Path<String>) -> Response {
    let uid = match require_user(&app, &headers) {
        Ok(uid) => uid,
        Err(r) => return r,
    };
    let mut f: UsersFile = read_json(&users_path(&app));
    match f.users.iter().find(|u| u.id == uid) {
        Some(u) if u.admin => {}
        _ => return err(StatusCode::FORBIDDEN, "仅管理员可删除用户"),
    }
    if id == uid {
        return err(StatusCode::BAD_REQUEST, "不能删除当前登录的账号");
    }
    let Some(target) = user_dir(&app, &id) else {
        return err(StatusCode::BAD_REQUEST, "无效用户 ID");
    };
    if !f.users.iter().any(|u| u.id == id) {
        return err(StatusCode::NOT_FOUND, "用户不存在");
    }
    f.users.retain(|u| u.id != id);
    if let Err(e) = write_json_atomic(&users_path(&app), &f) {
        return err(StatusCode::INTERNAL_SERVER_ERROR, &format!("保存失败：{e}"));
    }
    let mut s: SessionsFile = read_json(&sessions_path(&app));
    s.sessions.retain(|_, v| v != &id);
    let _ = write_json_atomic(&sessions_path(&app), &s);
    let _ = std::fs::remove_dir_all(target);
    json_response(json!({"ok": true}))
}

async fn set_user_role(State(app): State<App>, headers: HeaderMap, Path(id): Path<String>, body: Bytes) -> Response {
    let uid = match require_user(&app, &headers) {
        Ok(uid) => uid,
        Err(r) => return r,
    };
    let mut f: UsersFile = read_json(&users_path(&app));
    match f.users.iter().find(|u| u.id == uid) {
        Some(u) if u.admin => {}
        _ => return err(StatusCode::FORBIDDEN, "仅管理员可设置角色"),
    }
    if id == uid {
        return err(StatusCode::BAD_REQUEST, "不能修改当前登录账号的角色");
    }
    let v: Value = match serde_json::from_slice(&body) {
        Ok(v) => v,
        Err(_) => return err(StatusCode::BAD_REQUEST, "请求格式错误"),
    };
    let admin = match v.get("admin").and_then(|x| x.as_bool()) {
        Some(a) => a,
        None => return err(StatusCode::BAD_REQUEST, "缺少 admin 字段"),
    };
    let Some(u) = f.users.iter_mut().find(|u| u.id == id) else {
        return err(StatusCode::NOT_FOUND, "用户不存在");
    };
    u.admin = admin;
    match write_json_atomic(&users_path(&app), &f) {
        Ok(()) => json_response(json!({"ok": true})),
        Err(e) => err(StatusCode::INTERNAL_SERVER_ERROR, &format!("保存失败：{e}")),
    }
}

async fn reset_user_password(State(app): State<App>, headers: HeaderMap, Path(id): Path<String>, body: Bytes) -> Response {
    let uid = match require_user(&app, &headers) {
        Ok(uid) => uid,
        Err(r) => return r,
    };
    let mut f: UsersFile = read_json(&users_path(&app));
    match f.users.iter().find(|u| u.id == uid) {
        Some(u) if u.admin => {}
        _ => return err(StatusCode::FORBIDDEN, "仅管理员可重置用户密码"),
    }
    let v: Value = match serde_json::from_slice(&body) {
        Ok(v) => v,
        Err(_) => return err(StatusCode::BAD_REQUEST, "请求格式错误"),
    };
    let password = v.get("password").and_then(|x| x.as_str()).unwrap_or("");
    if password.len() < 6 || password.len() > 128 {
        return err(StatusCode::BAD_REQUEST, "新密码至少 6 位");
    }
    let Some(u) = f.users.iter_mut().find(|u| u.id == id) else {
        return err(StatusCode::NOT_FOUND, "用户不存在");
    };
    u.salt = rand_hex(16);
    u.hash = hash_pw(&u.salt, password);
    if let Err(e) = write_json_atomic(&users_path(&app), &f) {
        return err(StatusCode::INTERNAL_SERVER_ERROR, &format!("保存失败：{e}"));
    }
    let mut s: SessionsFile = read_json(&sessions_path(&app));
    s.sessions.retain(|_, v| v != &id);
    let _ = write_json_atomic(&sessions_path(&app), &s);
    json_response(json!({"ok": true}))
}

/* ------------------------------------------------------------------ 业务数据（按用户隔离） */
async fn get_state(State(app): State<App>, headers: HeaderMap) -> Response {
    let uid = match require_user(&app, &headers) {
        Ok(uid) => uid,
        Err(r) => return r,
    };
    let Some(dir) = user_dir(&app, &uid) else { return unauthorized() };
    match std::fs::read(dir.join("state.json")) {
        Ok(bytes) => text_response("application/json; charset=utf-8", bytes),
        Err(_) => text_response("application/json; charset=utf-8", "{\"rooms\":[],\"items\":[],\"tags\":[]}"),
    }
}

async fn put_state(State(app): State<App>, headers: HeaderMap, body: Bytes) -> Response {
    let uid = match require_user(&app, &headers) {
        Ok(uid) => uid,
        Err(r) => return r,
    };
    let Some(dir) = user_dir(&app, &uid) else { return unauthorized() };
    let parsed: Result<Value, _> = serde_json::from_slice(&body);
    match parsed {
        Ok(v) if v.is_object() => {
            let tmp = dir.join("state.json.tmp");
            let dst = dir.join("state.json");
            match std::fs::create_dir_all(&dir).and_then(|_| std::fs::write(&tmp, &body)).and_then(|_| std::fs::rename(&tmp, &dst)) {
                Ok(()) => text_response("application/json; charset=utf-8", "{\"ok\":true}"),
                Err(e) => err(StatusCode::INTERNAL_SERVER_ERROR, &format!("save state: {e}")),
            }
        }
        _ => err(StatusCode::BAD_REQUEST, "body must be a JSON object"),
    }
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
/// dir 为已定位到用户目录的 photos 子目录
fn photo_path(photos_dir: &PathBuf, id: &str) -> Option<(PathBuf, &'static str)> {
    for ext in ["jpg", "png", "webp", "gif", "heic"] {
        let p = photos_dir.join(format!("{id}.{ext}"));
        if p.is_file() {
            return Some((p, mime_of(ext)));
        }
    }
    None
}
fn user_photos_dir(app: &App, headers: &HeaderMap) -> Result<PathBuf, Response> {
    let uid = require_user(app, headers)?;
    let dir = user_dir(app, &uid).ok_or_else(unauthorized)?;
    Ok(dir.join("photos"))
}

async fn upload_photo(State(app): State<App>, headers: HeaderMap, Path(id): Path<String>, body: Bytes) -> Response {
    let dir = match user_photos_dir(&app, &headers) {
        Ok(d) => d,
        Err(r) => return r,
    };
    if !safe_id(&id) {
        return err(StatusCode::BAD_REQUEST, "invalid item id");
    }
    if body.len() > MAX_UPLOAD {
        return err(StatusCode::PAYLOAD_TOO_LARGE, "photo exceeds 12 MB");
    }
    let mime = headers.get(header::CONTENT_TYPE).and_then(|v| v.to_str().ok()).unwrap_or("");
    if let Err(e) = std::fs::create_dir_all(&dir) {
        return err(StatusCode::INTERNAL_SERVER_ERROR, &format!("create photos dir: {e}"));
    }
    for ext in ["jpg", "png", "webp", "gif", "heic"] {
        let _ = std::fs::remove_file(dir.join(format!("{id}.{ext}")));
    }
    let tmp = dir.join(format!("{id}.tmp"));
    let dst = dir.join(format!("{id}.{}", ext_of(mime)));
    match std::fs::write(&tmp, &body).and_then(|_| std::fs::rename(&tmp, &dst)) {
        Ok(()) => text_response("application/json; charset=utf-8", "{\"ok\":true}"),
        Err(e) => err(StatusCode::INTERNAL_SERVER_ERROR, &format!("save photo: {e}")),
    }
}

async fn delete_photo(State(app): State<App>, headers: HeaderMap, Path(id): Path<String>) -> Response {
    let dir = match user_photos_dir(&app, &headers) {
        Ok(d) => d,
        Err(r) => return r,
    };
    if !safe_id(&id) {
        return err(StatusCode::BAD_REQUEST, "invalid item id");
    }
    for ext in ["jpg", "png", "webp", "gif", "heic"] {
        let _ = std::fs::remove_file(dir.join(format!("{id}.{ext}")));
    }
    json_response(json!({"ok": true}))
}

async fn get_photo(State(app): State<App>, headers: HeaderMap, Path(id): Path<String>) -> Response {
    let dir = match user_photos_dir(&app, &headers) {
        Ok(d) => d,
        Err(r) => return r,
    };
    if !safe_id(&id) {
        return err(StatusCode::BAD_REQUEST, "invalid item id");
    }
    match photo_path(&dir, &id).and_then(|(p, m)| std::fs::read(FsPath::new(&p)).ok().map(|b| (b, m))) {
        Some((bytes, mime)) => {
            let mut resp = bytes.into_response();
            let hs = resp.headers_mut();
            hs.insert(header::CONTENT_TYPE, HeaderValue::from_str(mime).unwrap_or(HeaderValue::from_static("application/octet-stream")));
            hs.insert(header::CACHE_CONTROL, HeaderValue::from_static("no-cache"));
            resp
        }
        None => (StatusCode::NOT_FOUND, "no photo").into_response(),
    }
}

fn main() {
    let data_dir = PathBuf::from(std::env::var("GEJIAN_DATA").unwrap_or_else(|_| "./data".into()));
    let bind = std::env::var("GEJIAN_BIND").unwrap_or_else(|_| "0.0.0.0:8080".into());
    let _ = std::fs::create_dir_all(&data_dir);
    let app = Router::new()
        .route("/", get(index))
        .route("/index.html", get(index))
        .route("/pkg/app.js", get(pkg_js))
        .route("/pkg/app_bg.wasm", get(pkg_wasm))
        .route("/healthz", get(healthz))
        .route("/api/auth/me", get(auth_me))
        .route("/api/auth/setup", post(auth_setup))
        .route("/api/auth/login", post(auth_login))
        .route("/api/auth/logout", post(auth_logout))
        .route("/api/auth/register", post(auth_register))
        .route("/api/auth/password", post(auth_password))
        .route("/api/users", get(list_users))
        .route("/api/users/{id}", delete(delete_user))
        .route("/api/users/{id}/role", post(set_user_role))
        .route("/api/users/{id}/password", post(reset_user_password))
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
