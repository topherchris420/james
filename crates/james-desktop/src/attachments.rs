//! Files explicitly selected for a single chat question. They are never persisted.
//! Selected contents are frozen once loaded; the file on disk is never reread.
use eframe::egui;
use std::io::Read;
use std::path::{Path, PathBuf};

const MAX_FILE_BYTES: u64 = 16 * 1024 * 1024;
const MAX_TEXT_BYTES: usize = 24 * 1024;
const MAX_PIXELS: u64 = 40_000_000;
const PREVIEW_SIDE: u32 = 640;

/// At most this many files may be selected for one question.
pub const MAX_FILES: usize = 8;
/// The extracted text of all selected files together.
pub const MAX_TOTAL_TEXT_BYTES: usize = 96 * 1024;
/// All prepared images together.
pub const MAX_TOTAL_IMAGE_BYTES: usize = 16 * 1024 * 1024;

#[derive(Debug, Clone)]
pub struct Attachment {
    /// Unique within one collection, so two files with the same name can be
    /// removed independently.
    pub id: u32,
    pub name: String,
    pub content: Content,
}

#[derive(Debug, Clone)]
pub enum Content {
    Text(String),
    Image(Vec<u8>),
}

/// The worker decodes images once. It returns small previews made from the
/// very pixels encoded for the model, never a path to reopen in the UI.
#[derive(Clone)]
pub struct Loaded<T = egui::ColorImage> {
    file: Attachment,
    preview: Option<T>,
}

fn load(path: &Path) -> Result<Loaded, String> {
    let name = path
        .file_name()
        .and_then(|n| n.to_str())
        .ok_or("Choose a file with a valid name.")?
        .to_owned();
    let mut preview = None;
    let extension = path
        .extension()
        .and_then(|s| s.to_str())
        .unwrap_or("")
        .to_ascii_lowercase();
    // In particular, do not block a worker opening a named pipe.
    if !std::fs::metadata(path)
        .map_err(|e| format!("Could not inspect file: {e}"))?
        .is_file()
    {
        return Err("Choose a regular file.".into());
    }
    let file = std::fs::File::open(path).map_err(|e| format!("Could not open file: {e}"))?;
    if !file.metadata().map_err(|e| e.to_string())?.is_file() {
        return Err("Choose a regular file.".into());
    }
    let mut bytes = Vec::new();
    file.take(MAX_FILE_BYTES + 1)
        .read_to_end(&mut bytes)
        .map_err(|e| format!("Could not read file: {e}"))?;
    if bytes.len() as u64 > MAX_FILE_BYTES {
        return Err("Attachments must be 16 MiB or smaller.".into());
    }
    let content = match extension.as_str() {
        "png" | "jpg" | "jpeg" | "webp" => {
            let reader = image::ImageReader::new(std::io::Cursor::new(&bytes))
                .with_guessed_format()
                .map_err(|e| format!("Could not read image: {e}"))?;
            let (width, height) = reader
                .into_dimensions()
                .map_err(|e| format!("Could not read image dimensions: {e}"))?;
            if u64::from(width) * u64::from(height) > MAX_PIXELS {
                return Err("Image exceeds 40 million pixels.".into());
            }
            let image = image::load_from_memory(&bytes)
                .map_err(|e| format!("Could not decode image: {e}"))?;
            let image = if width.max(height) > crate::MAX_IMAGE_SIDE {
                image.thumbnail(crate::MAX_IMAGE_SIDE, crate::MAX_IMAGE_SIDE)
            } else {
                image
            };
            let mut png = std::io::Cursor::new(Vec::new());
            image
                .write_to(&mut png, image::ImageFormat::Png)
                .map_err(|e| format!("Could not prepare image: {e}"))?;
            let thumbnail = if image.width().max(image.height()) > PREVIEW_SIDE {
                image.thumbnail(PREVIEW_SIDE, PREVIEW_SIDE)
            } else {
                image
            }
            .into_rgba8();
            preview = Some(egui::ColorImage::from_rgba_unmultiplied(
                [thumbnail.width() as usize, thumbnail.height() as usize],
                thumbnail.as_raw(),
            ));
            Content::Image(png.into_inner())
        }
        "pdf" => {
            let text = pdf_extract::extract_text_from_mem(&bytes)
                .map_err(|e| format!("Could not extract PDF text: {e}"))?;
            if text.trim().is_empty() {
                return Err("This PDF has no extractable text. Scanned pages need OCR.".into());
            }
            Content::Text(checked_text(text)?)
        }
        "txt" | "md" | "csv" | "tsv" | "json" | "xml" | "html" | "rs" | "py" | "js" | "ts"
        | "toml" | "yaml" | "yml" | "log" => {
            let text =
                String::from_utf8(bytes).map_err(|_| "The selected text file is not UTF-8.")?;
            Content::Text(checked_text(text)?)
        }
        _ => return Err("Choose a PDF, UTF-8 text file, PNG, JPEG, or WebP image.".into()),
    };
    if let Content::Text(text) = &content
        && text.trim().is_empty()
    {
        return Err("This file has no text content.".into());
    }
    Ok(Loaded {
        file: Attachment {
            id: 0,
            name,
            content,
        },
        preview,
    })
}

/// Stop reading as soon as a sibling is rejected or cancellation is requested.
/// This batch stays separate from the live selection until the UI accepts it.
pub fn load_batch(paths: &[PathBuf], cancelled: impl Fn() -> bool) -> Result<Vec<Loaded>, String> {
    check_count(paths.len())?;
    let mut batch = Vec::with_capacity(paths.len());
    for path in paths {
        if cancelled() {
            return Err("Stopped reading files.".into());
        }
        let loaded = load(path).map_err(|reason| {
            let name = path.file_name().unwrap_or_default().to_string_lossy();
            format!("{name}: {reason}")
        })?;
        batch.push(loaded);
        check_limits(batch.iter().map(|loaded| &loaded.file))?;
    }
    Ok(batch)
}

pub fn check_count(count: usize) -> Result<(), String> {
    if count > MAX_FILES {
        return Err(format!(
            "Choose up to {MAX_FILES} files per question, including files already attached."
        ));
    }
    Ok(())
}

fn check_limits<'a>(files: impl Iterator<Item = &'a Attachment>) -> Result<(), String> {
    let (mut count, mut text, mut images) = (0, 0, 0);
    for file in files {
        count += 1;
        match &file.content {
            Content::Text(value) => text += value.len(),
            Content::Image(png) => images += png.len(),
        }
    }
    check_count(count)?;
    if text > MAX_TOTAL_TEXT_BYTES {
        return Err(
            "The selected text files together exceed 96 KiB. Remove one or choose shorter files."
                .into(),
        );
    }
    if images > MAX_TOTAL_IMAGE_BYTES {
        return Err(
            "The selected images together exceed 16 MiB. Remove one or use smaller images.".into(),
        );
    }
    Ok(())
}

/// A texture lives only as long as its file. Clearing, sending, removing or
/// restoring the selection always moves the frozen content and preview together.
#[derive(Clone, Default)]
pub struct Selection {
    items: Vec<Loaded<egui::TextureHandle>>,
    next_id: u32,
    viewed: u32,
}

impl Selection {
    pub fn len(&self) -> usize {
        self.items.len()
    }

    pub fn is_empty(&self) -> bool {
        self.items.is_empty()
    }

    pub fn iter(&self) -> impl Iterator<Item = &Attachment> {
        self.items.iter().map(|item| &item.file)
    }

    pub fn preview(&self, id: u32) -> Option<&egui::TextureHandle> {
        self.items
            .iter()
            .find(|item| item.file.id == id)?
            .preview
            .as_ref()
    }

    pub fn view(&mut self, id: u32) {
        self.viewed = id;
    }

    pub fn viewed(&self) -> Option<&Attachment> {
        self.iter()
            .find(|file| file.id == self.viewed)
            .or_else(|| self.iter().next())
    }

    pub fn remove(&mut self, id: u32) -> Option<Attachment> {
        let index = self.items.iter().position(|item| item.file.id == id)?;
        let removed = self.items.remove(index);
        if id == self.viewed
            && let Some(next) = self.items.get(index).or_else(|| self.items.last())
        {
            self.viewed = next.file.id;
        }
        Some(removed.file)
    }

    fn insert(&mut self, mut file: Attachment, preview: Option<egui::TextureHandle>) {
        file.id = self.next_id;
        self.items.push(Loaded { file, preview });
        self.next_id += 1;
    }

    /// Validate the whole result against the current selection before moving
    /// a single item. A late result never replaces earlier files or restores
    /// a file the person removed while the worker was reading.
    pub fn add_batch(&mut self, ctx: &egui::Context, batch: Vec<Loaded>) -> Result<(), String> {
        check_limits(self.iter().chain(batch.iter().map(|loaded| &loaded.file)))?;
        self.viewed = self.next_id;
        for loaded in batch {
            let preview = loaded.preview.map(|pixels| {
                ctx.load_texture("attachment-preview", pixels, egui::TextureOptions::LINEAR)
            });
            self.insert(loaded.file, preview);
        }
        Ok(())
    }

    pub fn add(&mut self, file: Attachment) -> Result<(), String> {
        self.add_with_preview(file, None)
    }

    pub fn add_with_preview(
        &mut self,
        file: Attachment,
        preview: Option<egui::TextureHandle>,
    ) -> Result<(), String> {
        check_limits(self.iter().chain(std::iter::once(&file)))?;
        self.insert(file, preview);
        Ok(())
    }

    #[cfg(test)]
    fn append(&mut self, path: &Path) -> Result<(), String> {
        self.add_batch(&egui::Context::default(), vec![load(path)?])
    }

    /// All text items, in selection order.
    pub fn texts(&self) -> impl Iterator<Item = &Attachment> {
        self.iter()
            .filter(|item| matches!(item.content, Content::Text(_)))
    }

    /// All image items, in selection order.
    pub fn images(&self) -> impl Iterator<Item = &Attachment> {
        self.iter()
            .filter(|item| matches!(item.content, Content::Image(_)))
    }

    pub fn has_images(&self) -> bool {
        self.iter()
            .any(|item| matches!(item.content, Content::Image(_)))
    }

    #[cfg(test)]
    pub fn from_parts(items: Vec<Attachment>) -> Result<Self, String> {
        let mut selection = Selection::default();
        for item in items {
            selection.add(item)?;
        }
        Ok(selection)
    }
}

fn checked_text(text: String) -> Result<String, String> {
    if text.len() > MAX_TEXT_BYTES {
        return Err("Extracted text exceeds 24 KiB; select a shorter document.".into());
    }
    if text.contains('\0') {
        return Err("This file contains binary data, not plain text.".into());
    }
    Ok(text)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn rejects_excessive_or_binary_text() {
        assert!(checked_text("x".repeat(MAX_TEXT_BYTES + 1)).is_err());
        assert!(checked_text("hello\0world".into()).is_err());
        assert_eq!(checked_text("hello".into()).unwrap(), "hello");
    }
    #[test]
    fn rejects_unknown_file_type() {
        let path =
            std::env::temp_dir().join(format!("james-attachment-{}.exe", std::process::id()));
        std::fs::write(&path, b"test").unwrap();
        assert!(load(&path).is_err());
        std::fs::remove_file(path).unwrap();
    }

    /// One directory shared by this test run, so parallel tests with distinct
    /// file names never collide while the names stay exactly as asserted.
    fn temp_dir() -> std::path::PathBuf {
        let dir = std::env::temp_dir().join(format!("james-selection-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn temp_text(name: &str, text: &str) -> std::path::PathBuf {
        let path = temp_dir().join(name);
        std::fs::write(&path, text).unwrap();
        path
    }

    fn png_bytes(color: [u8; 4]) -> Vec<u8> {
        let mut png = std::io::Cursor::new(Vec::new());
        image::DynamicImage::ImageRgba8(image::RgbaImage::from_pixel(4, 3, image::Rgba(color)))
            .write_to(&mut png, image::ImageFormat::Png)
            .unwrap();
        png.into_inner()
    }

    fn temp_png(name: &str, color: [u8; 4]) -> std::path::PathBuf {
        let path = temp_dir().join(name);
        std::fs::write(&path, png_bytes(color)).unwrap();
        path
    }

    #[test]
    fn selection_accepts_the_bound_and_rejects_one_more() {
        let mut selection = Selection::default();
        for i in 0..MAX_FILES {
            let path = temp_text(&format!("a{i}.txt"), "hello");
            selection.append(&path).unwrap();
            std::fs::remove_file(path).unwrap();
        }
        assert_eq!(selection.len(), MAX_FILES);
        let path = temp_text("extra.txt", "hi");
        assert!(selection.append(&path).is_err());
        std::fs::remove_file(path).unwrap();
        assert_eq!(selection.len(), MAX_FILES, "the rejected extra is not kept");
    }

    #[test]
    fn a_rejected_sibling_preserves_earlier_files() {
        let mut selection = Selection::default();
        let good = temp_text("good.txt", "kept");
        selection.append(&good).unwrap();
        let empty = temp_text("empty.txt", "");
        let error = selection.append(&empty).unwrap_err();
        std::fs::remove_file(good).unwrap();
        std::fs::remove_file(empty).unwrap();
        assert!(error.contains("no text content"), "{error}");
        assert_eq!(selection.len(), 1);
        assert!(selection.texts().next().unwrap().name == "good.txt");
    }

    #[test]
    fn equal_basenames_are_removed_independently() {
        let first = temp_png("one.png", [1, 2, 3, 255]);
        let second = temp_png("two.png", [7, 8, 9, 255]);
        let mut selection = Selection::default();
        selection.append(&first).unwrap();
        selection.append(&second).unwrap();
        std::fs::rename(&first, second.parent().unwrap().join("same.png")).unwrap();
        // The loaded bytes are frozen: the rename does not affect anything.
        // Preserve small images at native size. Re-encoding strips metadata.
        let ids: Vec<u32> = selection.iter().map(|item| item.id).collect();
        assert_eq!(ids.len(), 2);
        let removed = selection.remove(ids[1]).unwrap();
        let Content::Image(bytes) = removed.content else {
            panic!("expected image")
        };
        let decoded = image::load_from_memory(&bytes).unwrap().to_rgba8();
        assert_eq!(decoded.dimensions(), (4, 3));
        assert_eq!(decoded.get_pixel(0, 0).0, [7, 8, 9, 255]);
        assert_eq!(selection.len(), 1);
        assert_eq!(
            selection.iter().next().unwrap().name,
            "one.png",
            "the loaded name is frozen; the disk rename does not reach it"
        );
    }

    #[test]
    fn aggregate_text_bound_is_enforced_across_files() {
        let mut selection = Selection::default();
        // Each file alone is under its own 24 KiB cap; four of them fill the
        // 96 KiB total, and one more byte anywhere is refused.
        let mut paths = Vec::new();
        for name in ["big.txt", "more.txt", "even-more.txt", "last.txt"] {
            let path = temp_text(name, &"x".repeat(MAX_TEXT_BYTES));
            selection.append(&path).unwrap();
            paths.push(path);
        }
        let over = temp_text("over.txt", "z");
        assert!(selection.append(&over).is_err());
        assert_eq!(
            selection
                .texts()
                .map(|file| match &file.content {
                    Content::Text(value) => value.len(),
                    Content::Image(_) => unreachable!(),
                })
                .sum::<usize>(),
            MAX_TOTAL_TEXT_BYTES
        );
        for path in paths {
            std::fs::remove_file(path).unwrap();
        }
        std::fs::remove_file(over).unwrap();
    }

    #[test]
    fn a_batch_crossing_either_budget_never_attaches_a_prefix() {
        let ctx = egui::Context::default();
        for (full, extra, limit) in [
            (
                Content::Text("x".repeat(MAX_TOTAL_TEXT_BYTES)),
                Content::Text("y".into()),
                "96 KiB",
            ),
            (
                Content::Image(vec![0; MAX_TOTAL_IMAGE_BYTES]),
                Content::Image(vec![1]),
                "16 MiB",
            ),
        ] {
            let mut selection = Selection::default();
            selection
                .add(Attachment {
                    id: 0,
                    name: "kept".into(),
                    content: full,
                })
                .unwrap();
            let other = match &extra {
                Content::Text(_) => Content::Image(vec![0]),
                Content::Image(_) => Content::Text("extra".into()),
            };
            let batch = [other, extra]
                .into_iter()
                .map(|content| Loaded {
                    file: Attachment {
                        id: 0,
                        name: "new".into(),
                        content,
                    },
                    preview: None,
                })
                .collect();
            assert!(
                selection
                    .add_batch(&ctx, batch)
                    .unwrap_err()
                    .contains(limit)
            );
            assert_eq!(selection.len(), 1);
            assert_eq!(selection.viewed().unwrap().name, "kept");
            assert_eq!(selection.next_id, 1);
        }
    }

    #[test]
    fn late_batch_appends_to_current_selection_and_keeps_duplicate_names_distinct() {
        let ctx = egui::Context::default();
        let mut selection = Selection::default();
        let path = temp_text("duplicated.txt", "First");
        selection.append(&path).unwrap();
        let batch = load_batch(&[path.clone(), path.clone()], || false).unwrap();
        selection.remove(0);
        std::fs::write(&path, "Changed").unwrap();
        selection.append(&path).unwrap();
        selection.add_batch(&ctx, batch).unwrap();
        std::fs::remove_file(path).unwrap();
        let ids: Vec<_> = selection.iter().map(|item| item.id).collect();
        assert_eq!(ids, [1, 2, 3]);
        assert_eq!(selection.viewed().unwrap().id, 2);
        selection.remove(2);
        assert_eq!(selection.viewed().unwrap().id, 3);
        assert!(
            matches!(&selection.viewed().unwrap().content, Content::Text(text) if text == "First")
        );
        selection.remove(3);
        assert!(
            matches!(&selection.viewed().unwrap().content, Content::Text(text) if text == "Changed")
        );
    }

    #[test]
    fn worker_limits_thumbnail_size_and_stops_between_files() {
        let path = temp_dir().join("wide.png");
        image::RgbImage::from_pixel(3200, 400, image::Rgb([12, 16, 30]))
            .save(&path)
            .unwrap();
        let loaded = load(&path).unwrap();
        let preview = loaded.preview.unwrap();
        assert_eq!(preview.size, [640, 80]);
        assert_eq!(preview.pixels[0], egui::Color32::from_rgb(12, 16, 30));
        let Content::Image(bytes) = loaded.file.content else {
            panic!("expected image")
        };
        let encoded = image::load_from_memory(&bytes).unwrap().into_rgb8();
        assert_eq!(encoded.dimensions(), (1600, 200));
        std::fs::remove_file(path).unwrap();

        let first = temp_text("first.txt", "Read me");
        let second = temp_dir().join("unread.txt");
        let stop = std::cell::Cell::new(false);
        let batch = load_batch(&[first.clone(), second], || stop.replace(true));
        assert!(matches!(batch, Err(reason) if reason.contains("Stopped")));
        std::fs::remove_file(first).unwrap();
    }

    #[test]
    fn extracts_text_from_a_real_pdf() {
        let stream = "BT /F1 18 Tf 72 700 Td (Hello from PDF) Tj ET";
        let objects = [
            "<< /Type /Catalog /Pages 2 0 R >>".to_string(),
            "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_string(),
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 612 792] /Resources << /Font << /F1 4 0 R >> >> /Contents 5 0 R >>".to_string(),
            "<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>".to_string(),
            format!("<< /Length {} >>\nstream\n{}\nendstream", stream.len(), stream),
        ];
        let mut pdf = String::from("%PDF-1.4\n");
        let mut offsets = Vec::new();
        for (i, object) in objects.iter().enumerate() {
            offsets.push(pdf.len());
            pdf.push_str(&format!("{} 0 obj\n{}\nendobj\n", i + 1, object));
        }
        let xref = pdf.len();
        pdf.push_str("xref\n0 6\n0000000000 65535 f \n");
        for offset in offsets {
            pdf.push_str(&format!("{offset:010} 00000 n \n"));
        }
        pdf.push_str(&format!(
            "trailer\n<< /Size 6 /Root 1 0 R >>\nstartxref\n{xref}\n%%EOF\n"
        ));
        let path =
            std::env::temp_dir().join(format!("james-attachment-{}.pdf", std::process::id()));
        std::fs::write(&path, pdf).unwrap();
        let file = load(&path).unwrap().file;
        std::fs::remove_file(path).unwrap();
        let Content::Text(text) = file.content else {
            panic!("expected text")
        };
        assert!(text.contains("Hello from PDF"));
    }
}
