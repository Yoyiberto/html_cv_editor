#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use base64::{engine::general_purpose, Engine};
use regex::Regex;
use serde::{Deserialize, Serialize};
use std::{
    fs,
    path::{Path, PathBuf},
    sync::Mutex,
};
use tauri::State;

const CSS_PROPS: &[&str] = &[
    "font-size",
    "font-weight",
    "color",
    "background-color",
    "margin",
    "margin-top",
    "margin-bottom",
    "padding",
    "padding-top",
    "padding-bottom",
    "letter-spacing",
    "line-height",
    "text-transform",
    "opacity",
    "width",
];
const SKIP: &[&str] = &[
    "cv-container",
    "left-column",
    "right-column",
    "left-section",
    "right-section",
    "profile-img-container",
    "skills-grid",
    "skill-category",
    "lang-dots",
    "job-header",
    "contact-icon",
    "header-line",
    "dot",
    "empty",
    "education-item",
    "contact-item",
    "lang-item",
    "job-item",
    "pub-item",
];

struct AppState {
    root: Mutex<PathBuf>,
}
#[derive(Serialize, Clone)]
struct Config {
    cv_dir: String,
    default_html: String,
    default_css: String,
    html_files: Vec<String>,
    css_files: Vec<String>,
    opened_html: Option<String>,
}
#[derive(Deserialize)]
struct PathBody {
    path: String,
}
#[derive(Deserialize)]
struct TextUpdate {
    html_file: String,
    edit_id: String,
    text: String,
}
#[derive(Deserialize)]
struct CssUpdate {
    css_file: String,
    selector: String,
    properties: std::collections::HashMap<String, String>,
}

fn root(state: &State<AppState>) -> Result<PathBuf, String> {
    state
        .root
        .lock()
        .map(|p| p.clone())
        .map_err(|e| e.to_string())
}

fn persist_root(path: &Path) {
    if let Some(base) = dirs::data_local_dir() {
        let _ = fs::create_dir_all(&base);
        let _ = fs::write(
            base.join("html-cv-editor-root.json"),
            serde_json::to_string(&path.to_string_lossy().to_string()).unwrap_or_default(),
        );
    }
}
fn safe(root: &Path, name: &str) -> Result<PathBuf, String> {
    let p = Path::new(name);
    if name.is_empty() || p.file_name().and_then(|x| x.to_str()) != Some(name) {
        return Err("El archivo debe ser un nombre simple".into());
    }
    let full = root
        .join(name)
        .canonicalize()
        .unwrap_or_else(|_| root.join(name));
    if full.parent().and_then(|p| p.canonicalize().ok()).as_deref() != Some(root)
        && !full.starts_with(root)
    {
        return Err("Ruta fuera del proyecto".into());
    }
    Ok(full)
}
fn list(root: &Path, opened: Option<String>) -> Config {
    let mut html = vec![];
    let mut css = vec![];
    if let Ok(entries) = fs::read_dir(root) {
        for e in entries.flatten() {
            let p = e.path();
            if p.is_file() {
                if let Some(ext) = p.extension().and_then(|x| x.to_str()) {
                    let n = p.file_name().unwrap().to_string_lossy().to_string();
                    if ext.eq_ignore_ascii_case("html") || ext.eq_ignore_ascii_case("htm") {
                        html.push(n.clone());
                    }
                    if ext.eq_ignore_ascii_case("css") {
                        css.push(n);
                    }
                }
            }
        }
    }
    html.sort();
    css.sort();
    let default_html = if html.iter().any(|x| x == "cv_fr_mod.html") {
        "cv_fr_mod.html"
    } else {
        html.first().map(String::as_str).unwrap_or("")
    }
    .to_string();
    let default_css = if css.iter().any(|x| x == "style_.css") {
        "style_.css"
    } else {
        css.first().map(String::as_str).unwrap_or("")
    }
    .to_string();
    Config {
        cv_dir: root.to_string_lossy().to_string(),
        default_html,
        default_css,
        html_files: html,
        css_files: css,
        opened_html: opened,
    }
}
fn clean_ids(s: &str) -> String {
    Regex::new(r#"\s*data-edit-id="e\d+""#)
        .unwrap()
        .replace_all(s, "")
        .to_string()
}
fn inject_ids(html: &str) -> String {
    let tag_re = Regex::new(r#"(?is)<(div|span|a|p|h[1-6]|li)(\s[^>]*)?>"#).unwrap();
    let class_re = Regex::new(r#"class=["']([^"']*)["']"#).unwrap();
    let mut n = 0;
    let mut out = String::new();
    let mut last = 0;
    for m in tag_re.captures_iter(html) {
        let whole = m.get(0).unwrap();
        out.push_str(&html[last..whole.start()]);
        let attrs = m.get(2).map(|x| x.as_str()).unwrap_or("");
        let classes = class_re
            .captures(attrs)
            .map(|x| {
                x[1].split_whitespace()
                    .map(String::from)
                    .collect::<Vec<_>>()
            })
            .unwrap_or_default();
        let tag = &m[1];
        let skip = classes.iter().any(|c| SKIP.contains(&c.as_str()))
            || classes
                .iter()
                .any(|c| c.starts_with("fa-") || ["fas", "fab", "far"].contains(&c.as_str()));
        let content=classes.iter().any(|c|Regex::new(r"(?i)(title|name|item|role|date|company|details|school|degree|year|text|link|header-name|header-title|lang-name|cat-title)").unwrap().is_match(c)) || tag.eq_ignore_ascii_case("a") || (tag.eq_ignore_ascii_case("div") && classes.is_empty());
        if !skip && content {
            n += 1;
            out.push_str(&whole.as_str()[..whole.as_str().len() - 1]);
            out.push_str(&format!(r#" data-edit-id="e{}">"#, n));
        } else {
            out.push_str(whole.as_str());
        }
        last = whole.end();
    }
    out.push_str(&html[last..]);
    out
}
fn escape_text(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('\n', "<br>")
        .replace("&lt;br&gt;", "<br>")
}
fn update_text(html: &str, id: &str, text: &str) -> Result<String, String> {
    let num = id
        .strip_prefix('e')
        .and_then(|x| x.parse::<usize>().ok())
        .ok_or("ID inválido")?;
    let clean = clean_ids(html);
    let re = Regex::new(r#"(?is)<(div|span|a|p|h[1-6]|li)(\s[^>]*)?>"#).unwrap();
    let class_re = Regex::new(r#"class=["']([^"']*)["']"#).unwrap();
    let mut count = 0;
    for m in re.find_iter(&clean) {
        let open = &clean[m.start()..m.end()];
        let tag = Regex::new(r"(?is)^<(\w+)").unwrap().captures(open).unwrap()[1].to_string();
        let attrs = Regex::new(r"(?is)^<\w+(\s[^>]*)?>")
            .unwrap()
            .captures(open)
            .and_then(|x| x.get(1))
            .map(|x| x.as_str())
            .unwrap_or("");
        let classes = class_re
            .captures(attrs)
            .map(|x| {
                x[1].split_whitespace()
                    .map(String::from)
                    .collect::<Vec<_>>()
            })
            .unwrap_or_default();
        let skip = classes.iter().any(|c| SKIP.contains(&c.as_str()));
        let content=classes.iter().any(|c|Regex::new(r"(?i)(title|name|item|role|date|company|details|school|degree|year|text|link|header-name|header-title|lang-name|cat-title)").unwrap().is_match(c)) || tag.eq_ignore_ascii_case("a") || (tag.eq_ignore_ascii_case("div") && classes.is_empty());
        if skip || !content {
            continue;
        }
        count += 1;
        if count == num {
            let close = Regex::new(&format!(r"(?is)</{}>", regex::escape(&tag))).unwrap();
            if let Some(c) = close.find_at(&clean, m.end()) {
                return Ok(format!(
                    "{}{}{}",
                    &clean[..m.end()],
                    escape_text(text),
                    &clean[c.start()..]
                ));
            }
        }
    }
    Err("Elemento no encontrado".into())
}
fn parse_rule(css: &str, selector: &str) -> std::collections::HashMap<String, String> {
    let mut out = std::collections::HashMap::new();
    let pat = Regex::new(&format!(
        r"(?is){}\s*\{{([^}}]*)\}}",
        regex::escape(selector)
    ))
    .unwrap();
    if let Some(c) = pat.captures(css) {
        let d = Regex::new(r"(?is)([\w-]+)\s*:\s*([^;]+)").unwrap();
        for x in d.captures_iter(&c[1]) {
            out.insert(x[1].trim().into(), x[2].trim().into());
        }
    }
    out
}
fn update_css(
    css: &str,
    selector: &str,
    props: &std::collections::HashMap<String, String>,
) -> String {
    let mut declarations = parse_rule(css, selector);
    for (k, v) in props {
        if v.trim().is_empty() {
            declarations.remove(k);
        } else {
            declarations.insert(k.clone(), v.clone());
        }
    }
    let body = declarations
        .iter()
        .filter(|(_, v)| !v.is_empty())
        .map(|(k, v)| format!("    {}: {};", k, v))
        .collect::<Vec<_>>()
        .join("\n");
    let pat = Regex::new(&format!(r"(?is){}\s*\{{[^}}]*\}}", regex::escape(selector))).unwrap();
    if pat.is_match(css) {
        pat.replace(css, format!("{} {{\n{}\n}}", selector, body))
            .to_string()
    } else {
        format!("{}\n\n{} {{\n{}\n}}\n", css.trim_end(), selector, body)
    }
}

#[tauri::command]
fn get_config(state: State<AppState>) -> Result<Config, String> {
    Ok(list(&root(&state)?, None))
}
#[tauri::command]
fn set_folder(body: PathBody, state: State<AppState>) -> Result<Config, String> {
    let raw = body.path.trim().trim_matches(['"', '\'']);
    let p = PathBuf::from(raw);
    let p = if p.is_file() {
        p.parent().unwrap().to_path_buf()
    } else {
        p
    };
    if !p.is_dir() {
        return Err("La ruta no existe o no es una carpeta".into());
    }
    let opened = if PathBuf::from(raw).is_file() {
        PathBuf::from(raw)
            .file_name()
            .map(|x| x.to_string_lossy().to_string())
    } else {
        None
    };
    let selected = p.canonicalize().unwrap();
    *state.root.lock().unwrap() = selected.clone();
    persist_root(&selected);
    Ok(list(&root(&state)?, opened))
}
#[tauri::command]
fn read_file(name: String, state: State<AppState>) -> Result<String, String> {
    fs::read_to_string(safe(&root(&state)?, &name)?).map_err(|e| e.to_string())
}
#[tauri::command]
fn write_file(name: String, content: String, state: State<AppState>) -> Result<(), String> {
    fs::write(safe(&root(&state)?, &name)?, content).map_err(|e| e.to_string())
}
fn mime_for(ext: &str) -> &str {
    match ext.to_ascii_lowercase().as_str() {
        "png" => "image/png",
        "jpg" | "jpeg" => "image/jpeg",
        "gif" => "image/gif",
        "webp" => "image/webp",
        "bmp" => "image/bmp",
        "ico" => "image/x-icon",
        "svg" => "image/svg+xml",
        "woff2" => "font/woff2",
        "woff" => "font/woff",
        "ttf" => "font/ttf",
        "eot" => "application/vnd.ms-fontobject",
        _ => "application/octet-stream",
    }
}

fn relative_path(value: &str) -> &str {
    value.split(['?', '#']).next().unwrap_or(value).trim()
}

fn read_asset(root: &Path, base: &Path, rel: &str) -> Option<Vec<u8>> {
    let cleaned = relative_path(rel).replace('\\', "/");
    let p = base.join(&cleaned);
    let canon = p.canonicalize().ok()?;
    if !canon.starts_with(root) {
        return None;
    }
    fs::read(&canon).ok()
}

fn data_uri(root: &Path, base: &Path, rel: &str) -> String {
    match read_asset(root, base, rel) {
        Some(bytes) => {
            let ext = Path::new(relative_path(rel))
                .extension()
                .and_then(|x| x.to_str())
                .unwrap_or("");
            let mime = mime_for(ext);
            let b64 = general_purpose::STANDARD.encode(&bytes);
            format!("data:{};base64,{}", mime, b64)
        }
        None => rel.to_string(),
    }
}

fn is_external(url: &str) -> bool {
    let u = url.trim();
    u.starts_with("http://")
        || u.starts_with("https://")
        || u.starts_with("data:")
        || u.starts_with("file://")
        || u.starts_with('#')
        || u.starts_with("//")
}

fn inline_css_urls(css: &str, root: &Path, css_dir: &Path) -> String {
    let re = Regex::new(r#"url\((['"]?)([^)'"]+)\1\)"#).unwrap();
    re.replace_all(css, |caps: &regex::Captures| {
        let q = caps.get(1).map(|x| x.as_str()).unwrap_or("");
        let url = caps[2].trim();
        if is_external(url) {
            format!("url({}{})", q, url)
        } else {
            let rel = url.trim_start_matches("./");
            format!("url({}{})", q, data_uri(root, css_dir, rel))
        }
    })
    .to_string()
}

fn inline_assets(html: &str, root: &Path, html_dir: &Path) -> String {
    let link_re = Regex::new(r#"(?is)<link\b[^>]*>"#).unwrap();
    let href_re = Regex::new(r#"(?i)href\s*=\s*["']([^"']+)["']"#).unwrap();
    let rel_re = Regex::new(r#"(?i)\brel\s*=\s*["']([^"']+)["']"#).unwrap();

    let html = link_re
        .replace_all(html, |caps: &regex::Captures| {
            let tag = &caps[0];
            let is_css = rel_re
                .captures(tag)
                .map(|c| {
                    c[1].split_whitespace()
                        .any(|x| x.eq_ignore_ascii_case("stylesheet"))
                })
                .unwrap_or(false);
            if !is_css {
                return tag.to_string();
            }
            let href = match href_re.captures(tag) {
                Some(c) => c[1].trim().to_string(),
                None => return String::new(),
            };
            if is_external(&href) {
                return tag.to_string();
            }
            let rel = href.trim_start_matches("./").replace('\\', "/");
            let css_path = html_dir.join(relative_path(&rel));
            match fs::read_to_string(&css_path) {
                Ok(css) => {
                    let css_dir = css_path.parent().unwrap_or(html_dir);
                    format!(
                        "<style>\n{}\n</style>",
                        inline_css_urls(&css, root, css_dir)
                    )
                }
                Err(_) => tag.to_string(),
            }
        })
        .to_string();

    let img_re = Regex::new(r#"(?is)<img\b[^>]*>"#).unwrap();
    let src_re = Regex::new(r#"(?i)(\bsrc\s*=\s*["'])([^"']+)(["'])"#).unwrap();
    img_re
        .replace_all(&html, |caps: &regex::Captures| {
            let tag = &caps[0];
            let m = match src_re.captures(tag) {
                Some(m) => m,
                None => return tag.to_string(),
            };
            let src = m[2].trim();
            if is_external(src) {
                return tag.to_string();
            }
            let rel = src.trim_start_matches("./");
            let uri = data_uri(root, html_dir, rel);
            src_re
                .replace(tag, |c: &regex::Captures| {
                    format!("{}{}{}", &c[1], uri, &c[3])
                })
                .to_string()
        })
        .to_string()
}

#[tauri::command]
fn preview_html(name: String, state: State<AppState>) -> Result<String, String> {
    let r = root(&state)?;
    let p = safe(&r, &name)?;
    let mut h = fs::read_to_string(&p).map_err(|e| e.to_string())?;
    h = inject_ids(&clean_ids(&h));
    let html_dir = p.parent().unwrap_or(&r);
    h = inline_assets(&h, &r, html_dir);
    let script = include_str!("../frontend/inspector.js");
    Ok(h.replace("</body>", &format!("<script>{}</script></body>", script)))
}
#[tauri::command]
fn update_text_cmd(body: TextUpdate, state: State<AppState>) -> Result<(), String> {
    let p = safe(&root(&state)?, &body.html_file)?;
    let h = fs::read_to_string(&p).map_err(|e| e.to_string())?;
    fs::write(p, update_text(&h, &body.edit_id, &body.text)?).map_err(|e| e.to_string())
}
#[tauri::command]
fn css_rule(
    css_file: String,
    classes: String,
    selector: String,
    state: State<AppState>,
) -> Result<serde_json::Value, String> {
    let h = fs::read_to_string(safe(&root(&state)?, &css_file)?).map_err(|e| e.to_string())?;
    let mut sel = selector;
    if sel.is_empty() {
        for c in classes.split_whitespace() {
            let x = format!(".{}", c);
            if !parse_rule(&h, &x).is_empty() {
                sel = x;
                break;
            }
        }
    }
    let props = parse_rule(&h, &sel);
    let mut all = serde_json::Map::new();
    for p in CSS_PROPS {
        all.insert(
            (*p).into(),
            serde_json::Value::String(props.get(*p).cloned().unwrap_or_default()),
        );
    }
    for (k, v) in props {
        all.insert(k, serde_json::Value::String(v));
    }
    Ok(serde_json::json!({"found":!all.is_empty(),"selector":sel,"properties":all}))
}
#[tauri::command]
fn update_css_cmd(body: CssUpdate, state: State<AppState>) -> Result<(), String> {
    let p = safe(&root(&state)?, &body.css_file)?;
    let h = fs::read_to_string(&p).map_err(|e| e.to_string())?;
    fs::write(p, update_css(&h, &body.selector, &body.properties)).map_err(|e| e.to_string())
}
#[tauri::command]
fn strip_ids(name: String, state: State<AppState>) -> Result<usize, String> {
    let p = safe(&root(&state)?, &name)?;
    let h = fs::read_to_string(&p).map_err(|e| e.to_string())?;
    let n = h.matches("data-edit-id").count();
    fs::write(p, clean_ids(&h)).map_err(|e| e.to_string())?;
    Ok(n)
}

fn main() {
    let root = dirs::data_local_dir().unwrap_or_else(|| PathBuf::from("."));
    let state_file = root.join("html-cv-editor-root.json");
    let initial = fs::read_to_string(&state_file)
        .ok()
        .and_then(|x| serde_json::from_str::<String>(&x).ok())
        .filter(|x| Path::new(x).is_dir())
        .map(PathBuf::from)
        .unwrap_or_else(|| std::env::current_dir().unwrap());
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .manage(AppState {
            root: Mutex::new(initial),
        })
        .invoke_handler(tauri::generate_handler![
            get_config,
            set_folder,
            read_file,
            write_file,
            preview_html,
            update_text_cmd,
            css_rule,
            update_css_cmd,
            strip_ids
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn preview_ids_are_removed_before_disk_updates() {
        let html = r#"<div class="name" data-edit-id="e1">Old</div>"#;
        assert_eq!(clean_ids(html), r#"<div class="name">Old</div>"#);
        assert_eq!(
            update_text(html, "e1", "New").unwrap(),
            r#"<div class="name">New</div>"#
        );
    }

    #[test]
    fn css_properties_are_updated_and_removed() {
        let css = ".name { color: red; font-size: 12px; }";
        let mut props = std::collections::HashMap::new();
        props.insert("color".into(), "blue".into());
        props.insert("font-size".into(), String::new());
        let result = update_css(css, ".name", &props);
        assert!(result.contains("color: blue"));
        assert!(!result.contains("font-size"));
    }
}
