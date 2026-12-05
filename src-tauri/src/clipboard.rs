use std::fs;
use std::io::Cursor;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;
use arboard::{Clipboard, ImageData};
use base64::Engine;
use chrono::Local;
use image::codecs::jpeg::JpegEncoder;
use image::codecs::png::PngEncoder;
use image::{ColorType, DynamicImage, ImageEncoder};
use parking_lot::Mutex;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use tauri::{AppHandle, Emitter, Manager};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ClipboardItem {
    pub id: String,
    pub content_type: String, // "text" | "code" | "link" | "image"
    pub text_content: Option<String>,
    pub image_data_url: Option<String>,
    pub image_width: Option<u32>,
    pub image_height: Option<u32>,
    pub image_size_bytes: Option<usize>,
    pub hash: String,
    pub copied_at: String,
    pub is_pinned: bool,
    pub char_count: Option<usize>,
    pub language: Option<String>,
}

pub struct ClipboardManager {
    pub items: Arc<Mutex<Vec<ClipboardItem>>>,
    pub last_hash: Arc<Mutex<Option<String>>>,
}

fn get_storage_path(app_handle: &AppHandle) -> Option<PathBuf> {
    if let Ok(app_dir) = app_handle.path().app_data_dir() {
        let _ = fs::create_dir_all(&app_dir);
        return Some(app_dir.join("clipboard_history.json"));
    }
    None
}

fn load_persisted_items(app_handle: &AppHandle) -> Vec<ClipboardItem> {
    if let Some(path) = get_storage_path(app_handle) {
        if path.exists() {
            if let Ok(content) = fs::read_to_string(path) {
                if let Ok(items) = serde_json::from_str::<Vec<ClipboardItem>>(&content) {
                    return items;
                }
            }
        }
    }
    Vec::new()
}

fn get_images_dir(app_handle: &AppHandle) -> Option<PathBuf> {
    if let Ok(app_dir) = app_handle.path().app_data_dir() {
        let dir = app_dir.join("images");
        let _ = fs::create_dir_all(&dir);
        return Some(dir);
    }
    None
}

fn save_image_file(app_handle: &AppHandle, id: &str, png_bytes: &[u8]) {
    if let Some(dir) = get_images_dir(app_handle) {
        let _ = fs::write(dir.join(format!("{}.png", id)), png_bytes);
    }
}

fn delete_image_file(app_handle: &AppHandle, id: &str) {
    if let Some(dir) = get_images_dir(app_handle) {
        let _ = fs::remove_file(dir.join(format!("{}.png", id)));
    }
}

fn load_image_file(app_handle: &AppHandle, id: &str) -> Option<Vec<u8>> {
    if let Some(dir) = get_images_dir(app_handle) {
        let path = dir.join(format!("{}.png", id));
        if path.exists() {
            return fs::read(path).ok();
        }
    }
    None
}

fn decode_data_url_bytes(data_url: &str) -> Result<Vec<u8>, String> {
    let b64 = data_url
        .split_once(";base64,")
        .map(|(_, rest)| rest)
        .unwrap_or(data_url);
    base64::engine::general_purpose::STANDARD
        .decode(b64)
        .map_err(|e| e.to_string())
}

fn make_thumbnail_data_url(img: &DynamicImage) -> Option<String> {
    let thumb = if img.width() > 480 {
        img.resize(480, 480, image::imageops::FilterType::Triangle)
    } else {
        img.clone()
    };
    let rgb = thumb.to_rgb8();
    let (w, h) = rgb.dimensions();
    let mut jpg_bytes = Vec::new();
    let mut encoder = JpegEncoder::new_with_quality(&mut jpg_bytes, 80);
    if encoder
        .encode(&rgb, w, h, ColorType::Rgb8.into())
        .is_ok()
    {
        let b64 = base64::engine::general_purpose::STANDARD.encode(&jpg_bytes);
        return Some(format!("data:image/jpeg;base64,{}", b64));
    }
    None
}

fn save_persisted_items(app_handle: &AppHandle, items: &[ClipboardItem]) {
    if let Some(path) = get_storage_path(app_handle) {
        if let Ok(json) = serde_json::to_string(items) {
            let _ = fs::write(path, json);
        }
    }
}

fn save_persisted_items_async(app_handle: &AppHandle, items: Vec<ClipboardItem>) {
    let app = app_handle.clone();
    std::thread::spawn(move || {
        save_persisted_items(&app, &items);
    });
}

#[cfg(windows)]
fn get_clipboard_seq() -> u32 {
    unsafe { windows_sys::Win32::System::DataExchange::GetClipboardSequenceNumber() }
}

#[cfg(not(windows))]
fn get_clipboard_seq() -> u32 {
    0
}

impl ClipboardManager {
    pub fn new() -> Self {
        Self {
            items: Arc::new(Mutex::new(Vec::new())),
            last_hash: Arc::new(Mutex::new(None)),
        }
    }

    pub fn init_from_disk(&self, app_handle: &AppHandle) {
        let items_arc = Arc::clone(&self.items);
        let app = app_handle.clone();
        std::thread::spawn(move || {
            let mut loaded = load_persisted_items(&app);
            if !loaded.is_empty() {
                let mut migrated = false;
                for item in loaded.iter_mut() {
                    if item.content_type == "image" {
                        if let Some(data_url) = &item.image_data_url {
                            if data_url.len() > 120_000 {
                                if let Ok(raw_bytes) = decode_data_url_bytes(data_url) {
                                    save_image_file(&app, &item.id, &raw_bytes);
                                    if let Ok(img) = image::load_from_memory(&raw_bytes) {
                                        if let Some(thumb) = make_thumbnail_data_url(&img) {
                                            item.image_data_url = Some(thumb);
                                            migrated = true;
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
                if migrated {
                    save_persisted_items(&app, &loaded);
                }
                *items_arc.lock() = loaded.clone();
                let _ = app.emit("clipboard-updated", loaded);
            }
        });
    }

    pub fn get_items(&self) -> Vec<ClipboardItem> {
        self.items.lock().clone()
    }

    pub fn toggle_pin(&self, id: &str, app_handle: &AppHandle) -> Vec<ClipboardItem> {
        let mut items = self.items.lock();
        if let Some(item) = items.iter_mut().find(|i| i.id == id) {
            item.is_pinned = !item.is_pinned;
        }
        let list = items.clone();
        drop(items);
        save_persisted_items_async(app_handle, list.clone());
        let _ = app_handle.emit("clipboard-updated", list.clone());
        list
    }

    pub fn delete_item(&self, id: &str, app_handle: &AppHandle) -> Vec<ClipboardItem> {
        let mut items = self.items.lock();
        items.retain(|i| i.id != id);
        let list = items.clone();
        drop(items);
        delete_image_file(app_handle, id);
        save_persisted_items_async(app_handle, list.clone());
        let _ = app_handle.emit("clipboard-updated", list.clone());
        list
    }

    pub fn clear_unpinned(&self, app_handle: &AppHandle) -> Vec<ClipboardItem> {
        let mut items = self.items.lock();
        let removed_ids: Vec<String> = items
            .iter()
            .filter(|i| !i.is_pinned && i.content_type == "image")
            .map(|i| i.id.clone())
            .collect();
        items.retain(|i| i.is_pinned);
        let list = items.clone();
        drop(items);
        for id in removed_ids {
            delete_image_file(app_handle, &id);
        }
        save_persisted_items_async(app_handle, list.clone());
        let _ = app_handle.emit("clipboard-updated", list.clone());
        list
    }

    pub fn copy_and_bump_to_top(&self, id: &str, app_handle: &AppHandle) -> Result<(), String> {
        let item_to_write = {
            let mut items = self.items.lock();
            if let Some(pos) = items.iter().position(|i| i.id == id) {
                let mut item = items.remove(pos);
                item.copied_at = Local::now().format("%l:%M %p").to_string().trim().to_string();
                items.insert(0, item.clone());
                let list = items.clone();
                drop(items);
                save_persisted_items_async(app_handle, list.clone());
                let _ = app_handle.emit("clipboard-updated", list);
                Some(item)
            } else {
                None
            }
        };

        if let Some(item) = item_to_write {
            let mut last_err = String::new();
            for attempt in 0..8 {
                let res = (|| -> Result<(), String> {
                    let mut clipboard = Clipboard::new().map_err(|e| e.to_string())?;

                    if item.content_type == "image" {
                        let img_bytes = load_image_file(app_handle, &item.id)
                            .or_else(|| {
                                item.image_data_url
                                    .as_deref()
                                    .and_then(|u| decode_data_url_bytes(u).ok())
                            });
                        if let Some(png_bytes) = img_bytes {
                            let img = image::load_from_memory(&png_bytes).map_err(|e| e.to_string())?;
                            let rgba = img.to_rgba8();
                            let (width, height) = (rgba.width() as usize, rgba.height() as usize);

                            let img_data = ImageData {
                                width,
                                height,
                                bytes: std::borrow::Cow::Owned(rgba.into_raw()),
                            };

                            *self.last_hash.lock() = Some(item.hash.clone());
                            clipboard.set_image(img_data).map_err(|e| e.to_string())?;
                        }
                    } else if let Some(text) = &item.text_content {
                        *self.last_hash.lock() = Some(item.hash.clone());
                        clipboard.set_text(text.clone()).map_err(|e| e.to_string())?;
                    }
                    Ok(())
                })();

                match res {
                    Ok(()) => return Ok(()),
                    Err(e) => {
                        last_err = e;
                        if attempt < 7 {
                            std::thread::sleep(Duration::from_millis(25));
                        }
                    }
                }
            }
            return Err(last_err);
        }
        Ok(())
    }

    pub fn add_text_item(&self, text: &str, app_handle: &AppHandle) {
        let trimmed = text.trim();
        if trimmed.is_empty() {
            return;
        }

        let mut hasher = Sha256::new();
        hasher.update(text.as_bytes());
        let hash = format!("{:x}", hasher.finalize());

        *self.last_hash.lock() = Some(hash.clone());

        let now = Local::now().format("%l:%M %p").to_string().trim().to_string();
        let char_count = text.chars().count();
        let content_type = detect_content_type(text);
        let language = detect_code_language(text);

        let mut items = self.items.lock();

        if let Some(pos) = items.iter().position(|i| i.hash == hash) {
            let mut existing = items.remove(pos);
            existing.copied_at = now;
            items.insert(0, existing);
        } else {
            let new_item = ClipboardItem {
                id: format!("txt_{}_{}", chrono::Utc::now().timestamp_millis(), &hash[..8]),
                content_type,
                text_content: Some(text.to_string()),
                image_data_url: None,
                image_width: None,
                image_height: None,
                image_size_bytes: None,
                hash: hash.clone(),
                copied_at: now,
                is_pinned: false,
                char_count: Some(char_count),
                language,
            };
            items.insert(0, new_item);

            if items.len() > 150 {
                if let Some(last_unpinned) = items.iter().rposition(|i| !i.is_pinned) {
                    items.remove(last_unpinned);
                }
            }
        }

        save_persisted_items(app_handle, &items);
        let _ = app_handle.emit("clipboard-updated", items.clone());
    }

    pub fn start_monitoring(&self, app_handle: AppHandle) {
        let items_arc = Arc::clone(&self.items);
        let last_hash_arc = Arc::clone(&self.last_hash);
        let app_handle_for_save = app_handle.clone();

        std::thread::spawn(move || {
            let mut clipboard = match Clipboard::new() {
                Ok(cb) => cb,
                Err(e) => {
                    log::error!("Failed to initialize clipboard listener: {}", e);
                    return;
                }
            };

            let mut last_seq: u32 = 0;
            loop {
                std::thread::sleep(Duration::from_millis(300));

                #[cfg(windows)]
                {
                    let seq = get_clipboard_seq();
                    if seq != 0 && seq == last_seq {
                        continue;
                    }
                    last_seq = seq;
                }

                // 1. Try reading Image first (for screenshots & copied graphics)
                if let Ok(img_data) = clipboard.get_image() {
                    let mut hasher = Sha256::new();
                    hasher.update(&img_data.bytes);
                    let hash = format!("{:x}", hasher.finalize());

                    let is_new = {
                        let current = last_hash_arc.lock();
                        current.as_deref() != Some(&hash)
                    };

                    if is_new {
                        *last_hash_arc.lock() = Some(hash.clone());

                        let width = img_data.width as u32;
                        let height = img_data.height as u32;
                        let mut png_bytes = Vec::new();
                        let encoder = PngEncoder::new(Cursor::new(&mut png_bytes));
                        if encoder
                            .write_image(&img_data.bytes, width, height, ColorType::Rgba8.into())
                            .is_ok()
                        {
                            let thumb_url = image::load_from_memory(&png_bytes)
                                .ok()
                                .and_then(|dyn_img| make_thumbnail_data_url(&dyn_img))
                                .unwrap_or_else(|| {
                                    let b64 = base64::engine::general_purpose::STANDARD.encode(&png_bytes);
                                    format!("data:image/png;base64,{}", b64)
                                });
                            let now = Local::now().format("%l:%M %p").to_string().trim().to_string();

                            let mut items = items_arc.lock();

                            // Deduplication: Check if image with same hash exists -> bump to top
                            if let Some(pos) = items.iter().position(|i| i.hash == hash) {
                                let mut existing = items.remove(pos);
                                existing.copied_at = now;
                                items.insert(0, existing);
                            } else {
                                let new_id = format!("img_{}_{}", chrono::Utc::now().timestamp_millis(), &hash[..8]);
                                save_image_file(&app_handle_for_save, &new_id, &png_bytes);
                                let new_item = ClipboardItem {
                                    id: new_id,
                                    content_type: "image".to_string(),
                                    text_content: None,
                                    image_data_url: Some(thumb_url),
                                    image_width: Some(width),
                                    image_height: Some(height),
                                    image_size_bytes: Some(png_bytes.len()),
                                    hash: hash.clone(),
                                    copied_at: now,
                                    is_pinned: false,
                                    char_count: None,
                                    language: None,
                                };
                                items.insert(0, new_item);

                                if items.len() > 150 {
                                    if let Some(last_unpinned) =
                                        items.iter().rposition(|i| !i.is_pinned)
                                    {
                                        let removed = items.remove(last_unpinned);
                                        if removed.content_type == "image" {
                                            delete_image_file(&app_handle_for_save, &removed.id);
                                        }
                                    }
                                }
                            }

                            let list = items.clone();
                            drop(items);
                            save_persisted_items(&app_handle_for_save, &list);
                            let _ = app_handle.emit("clipboard-updated", list);
                        }
                    }
                    continue;
                }

                // 2. Try reading Text
                if let Ok(text) = clipboard.get_text() {
                    let trimmed = text.trim();
                    if !trimmed.is_empty() {
                        let mut hasher = Sha256::new();
                        hasher.update(text.as_bytes());
                        let hash = format!("{:x}", hasher.finalize());

                        let is_new = {
                            let current = last_hash_arc.lock();
                            current.as_deref() != Some(&hash)
                        };

                        if is_new {
                            *last_hash_arc.lock() = Some(hash.clone());

                            let now = Local::now().format("%l:%M %p").to_string().trim().to_string();
                            let char_count = text.chars().count();
                            let content_type = detect_content_type(&text);
                            let language = detect_code_language(&text);

                            let mut items = items_arc.lock();

                            // Deduplication: Check if text with same hash exists -> bump to top
                            if let Some(pos) = items.iter().position(|i| i.hash == hash) {
                                let mut existing = items.remove(pos);
                                existing.copied_at = now;
                                items.insert(0, existing);
                            } else {
                                let new_item = ClipboardItem {
                                    id: format!("txt_{}_{}", chrono::Utc::now().timestamp_millis(), &hash[..8]),
                                    content_type,
                                    text_content: Some(text),
                                    image_data_url: None,
                                    image_width: None,
                                    image_height: None,
                                    image_size_bytes: None,
                                    hash: hash.clone(),
                                    copied_at: now,
                                    is_pinned: false,
                                    char_count: Some(char_count),
                                    language,
                                };
                                items.insert(0, new_item);

                                if items.len() > 150 {
                                    if let Some(last_unpinned) =
                                        items.iter().rposition(|i| !i.is_pinned)
                                    {
                                        items.remove(last_unpinned);
                                    }
                                }
                            }

                            save_persisted_items(&app_handle_for_save, &items);
                            let _ = app_handle.emit("clipboard-updated", items.clone());
                        }
                    }
                }
            }
        });
    }
}

fn detect_content_type(text: &str) -> String {
    let trimmed = text.trim();
    if trimmed.starts_with("http://") || trimmed.starts_with("https://") {
        return "link".to_string();
    }
    if trimmed.contains('{') && trimmed.contains('}')
        || trimmed.contains("const ")
        || trimmed.contains("function ")
        || trimmed.contains("import ")
        || trimmed.contains("fn ")
        || trimmed.contains("let ")
        || trimmed.contains("public class")
        || trimmed.contains("def ")
        || trimmed.contains("SELECT ")
        || trimmed.lines().count() > 3
    {
        return "code".to_string();
    }
    "text".to_string()
}

fn detect_code_language(text: &str) -> Option<String> {
    let trimmed = text.trim();
    if trimmed.starts_with("http://") || trimmed.starts_with("https://") {
        return None;
    }
    if trimmed.contains("fn ") || trimmed.contains("impl ") || trimmed.contains("pub struct") {
        return Some("rust".to_string());
    }
    if trimmed.contains("const ") || trimmed.contains("=>") || trimmed.contains("export default") {
        return Some("typescript".to_string());
    }
    if trimmed.contains("def ") || trimmed.contains("import numpy") || trimmed.contains("__main__") {
        return Some("python".to_string());
    }
    if trimmed.starts_with('{') && trimmed.ends_with('}') && trimmed.contains(':') {
        return Some("json".to_string());
    }
    if trimmed.contains("SELECT ") || trimmed.contains("FROM ") || trimmed.contains("WHERE ") {
        return Some("sql".to_string());
    }
    if trimmed.contains("npm ") || trimmed.contains("cargo ") || trimmed.contains("git ") {
        return Some("bash".to_string());
    }
    None
}
