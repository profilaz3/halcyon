//! File tools work only on the explicit session selection. Keep all slow
//! I/O on the blocking worker, including image decoding and archive work.
use super::{Item, markup};
use image::{DynamicImage, ImageDecoder, ImageFormat};
use std::ffi::CString;
use std::fs::{self, File, OpenOptions};
use std::io::{self, BufReader, BufWriter, Cursor, Write};
use std::os::unix::fs::{DirBuilderExt, MetadataExt, OpenOptionsExt};
use std::path::{Path, PathBuf};
use std::sync::Arc;

const IMAGE_BYTES: u64 = 64 << 20;
const MAX_PIXELS: u64 = 24_000_000;
const MAX_ARCHIVE: u64 = 1024 << 20;
const MAX_ENTRIES: u64 = 20_000;

#[derive(Clone, Debug, PartialEq)]
pub enum Operation {
    Rename(String),
    Compress,
    Extract,
    Convert(ImageFormat),
    Annotate(Vec<markup::Mark>),
    Copy(Vec<markup::Mark>),
}

#[derive(Debug, Clone)]
pub enum Product {
    File(PathBuf),
    Clipboard(Arc<Vec<u8>>),
}

pub(in crate::activity_island) fn picture(path: &Path) -> bool {
    matches!(
        ImageFormat::from_path(path),
        Ok(ImageFormat::Png | ImageFormat::Jpeg | ImageFormat::WebP)
    )
}
pub(super) fn archive_name(path: &Path) -> Option<String> {
    let name = path.file_name()?.to_str()?;
    let lower = name.to_ascii_lowercase();
    [".tar.gz", ".tgz", ".tar", ".zip"]
        .into_iter()
        .find_map(|suffix| {
            lower
                .strip_suffix(suffix)
                .map(|stem| name[..stem.len()].to_owned())
        })
        .filter(|stem| valid_name(stem))
}

pub(super) fn valid_name(name: &str) -> bool {
    !name.trim().is_empty()
        && name != "."
        && name != ".."
        && name.len() <= 255
        && !name.contains('/')
        && !name.chars().any(char::is_control)
}

/// Confirm identity on the worker. A stale selection must never rename a
/// replacement file with the same path, or open a symlink or a pipe.
fn source(item: &Item) -> Result<(&Path, File), String> {
    let path = item
        .path()
        .filter(|p| p.is_absolute() && p.file_name().is_some())
        .ok_or("Choose a file or folder")?;
    let file = regular(path, item.folder)?;
    let meta = file.metadata().map_err(problem)?;
    if item.identity != Some((meta.dev(), meta.ino()))
        || meta.modified().ok() != item.modified
        || (!item.folder && item.size != Some(meta.len()))
    {
        return Err("File changed. Open it again from Shelf.".into());
    }
    Ok((path, file))
}
fn regular(path: &Path, dir: bool) -> Result<File, String> {
    let mode = libc::O_NOFOLLOW | libc::O_NONBLOCK | if dir { libc::O_DIRECTORY } else { 0 };
    let kind = fs::symlink_metadata(path).map_err(problem)?.file_type();
    if !(if dir { kind.is_dir() } else { kind.is_file() }) {
        return Err("Use an ordinary file or folder without links".into());
    }
    let file = OpenOptions::new()
        .read(true)
        .custom_flags(mode)
        .open(path)
        .map_err(problem)?;
    let info = file.metadata().map_err(problem)?;
    if (dir && !info.is_dir()) || (!dir && !info.is_file()) {
        return Err("File type changed".into());
    }
    Ok(file)
}

fn problem(e: io::Error) -> String {
    match e.kind() {
        io::ErrorKind::AlreadyExists => "That name is taken. Choose another.".into(),
        io::ErrorKind::NotFound => "File no longer available".into(),
        io::ErrorKind::PermissionDenied => "No permission to change this folder".into(),
        _ => e.to_string(),
    }
}

/// Atomic publication even when two windows choose the same name.
fn publish(from: &Path, to: &Path) -> io::Result<()> {
    let from = CString::new(from.as_os_str().as_encoded_bytes())?;
    let to = CString::new(to.as_os_str().as_encoded_bytes())?;
    // SAFETY: both paths are owned, NUL-terminated strings for this call.
    let result = unsafe {
        libc::renameat2(
            libc::AT_FDCWD,
            from.as_ptr(),
            libc::AT_FDCWD,
            to.as_ptr(),
            libc::RENAME_NOREPLACE,
        )
    };
    if result == 0 {
        Ok(())
    } else {
        Err(io::Error::last_os_error())
    }
}

struct Stage(PathBuf);
impl Drop for Stage {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}
fn sibling(
    path: &Path,
    stem: &str,
    suffix: &str,
    fill: impl FnOnce(&Path) -> Result<(), String>,
) -> Result<Product, String> {
    let parent = path.parent().ok_or("Choose a file inside a folder")?;
    let id = getrandom::u64().map_err(|e| e.to_string())?;
    let stage = parent.join(format!(".halcyon-shelf-{id:016x}"));
    fs::DirBuilder::new()
        .mode(0o700)
        .create(&stage)
        .map_err(problem)?;
    let stage = Stage(stage);
    let temp = stage.0.join("result");
    fill(&temp)?;
    for index in 1..=500 {
        let tail = if index == 1 {
            suffix.to_string()
        } else {
            format!(" ({index}){suffix}")
        };
        let mut end = stem.len().min(255 - tail.len());
        while !stem.is_char_boundary(end) {
            end -= 1;
        }
        let name = format!("{}{tail}", &stem[..end]);
        if !valid_name(&name) {
            return Err("Choose a shorter filename".into());
        }
        let new = parent.join(name);
        match publish(&temp, &new) {
            Ok(()) => return Ok(Product::File(new)),
            Err(e) if e.kind() == io::ErrorKind::AlreadyExists => continue,
            Err(e) => return Err(problem(e)),
        }
    }
    Err("Choose a different filename".into())
}
fn create(path: &Path) -> Result<File, String> {
    OpenOptions::new()
        .write(true)
        .create_new(true)
        .mode(0o600)
        .open(path)
        .map_err(problem)
}

pub(in crate::activity_island) fn image_header(path: &Path) -> bool {
    let Ok(file) = regular(path, false) else {
        return false;
    };
    let mut header = [0u8; 16];
    if io::Read::read_exact(&mut &file, &mut header).is_err() {
        return false;
    }
    matches!(
        image::guess_format(&header),
        Ok(ImageFormat::Png | ImageFormat::Jpeg | ImageFormat::WebP)
    )
}

fn decode(file: File) -> Result<DynamicImage, String> {
    if file.metadata().map_err(problem)?.len() > IMAGE_BYTES {
        return Err("Choose an image under 64 MB".into());
    }
    let mut reader = image::ImageReader::new(BufReader::new(file))
        .with_guessed_format()
        .map_err(problem)?;
    if !matches!(
        reader.format(),
        Some(ImageFormat::Png | ImageFormat::Jpeg | ImageFormat::WebP)
    ) {
        return Err("Choose a PNG, JPEG or WebP image".into());
    }
    let mut limits = image::Limits::default();
    limits.max_image_width = Some(16_384);
    limits.max_image_height = Some(16_384);
    limits.max_alloc = Some(192 << 20);
    reader.limits(limits);
    let mut decoder = reader
        .into_decoder()
        .map_err(|_| "Image could not be read")?;
    let (w, h) = decoder.dimensions();
    if w == 0 || h == 0 || u64::from(w) * u64::from(h) > MAX_PIXELS {
        return Err("Choose an image up to 24 megapixels".into());
    }
    let orientation = decoder.orientation().ok();
    let mut image = DynamicImage::from_decoder(decoder).map_err(|_| "Image could not be read")?;
    if let Some(o) = orientation {
        image.apply_orientation(o);
    }
    Ok(image)
}

pub(super) fn preview(item: &Item) -> Result<Arc<image::RgbaImage>, String> {
    let (_, file) = source(item)?;
    let image = decode(file)?;
    Ok(Arc::new(
        image.thumbnail(markup::WIDTH, markup::HEIGHT).into_rgba8(),
    ))
}

fn write_image(img: &DynamicImage, path: &Path, format: ImageFormat) -> Result<(), String> {
    let mut writer = BufWriter::new(create(path)?);
    img.write_to(&mut writer, format)
        .map_err(|_| "Could not save image")?;
    writer.flush().map_err(problem)
}

pub(super) fn perform(item: &Item, operation: Operation) -> Result<Product, String> {
    use crate::desktop::icon_packs::archive;
    let (path, file) = source(item)?;
    let stem = path.file_stem().and_then(|s| s.to_str()).unwrap_or("Image");
    match operation {
        Operation::Rename(name) => {
            if !valid_name(&name) {
                return Err("Use a single filename without slashes".into());
            }
            let dest = path.with_file_name(&name);
            if dest == path {
                return Err("Choose a new name".into());
            }
            publish(path, &dest).map_err(problem)?;
            Ok(Product::File(dest))
        }
        Operation::Compress => sibling(path, &item.name, ".tar.gz", |temp| {
            compress(file, path, temp)
        }),
        Operation::Extract if !item.folder => {
            let name = archive_name(path).ok_or("Use a ZIP, TAR or TAR.GZ archive")?;
            if file.metadata().map_err(problem)?.len() > MAX_ARCHIVE {
                return Err("Choose an archive under 1 GB".into());
            }
            sibling(path, &name, "", |temp| {
                fs::DirBuilder::new()
                    .mode(0o700)
                    .create(temp)
                    .map_err(problem)?;
                let limits = archive::Limits {
                    bytes: MAX_ARCHIVE,
                    entries: MAX_ENTRIES,
                };
                let stats = archive::extract_files(file, temp, limits)?;
                if stats.files == 0 {
                    return Err("There are no files in this archive".into());
                }
                Ok(())
            })
        }
        Operation::Convert(format) if !item.folder => {
            let suffix = match format {
                ImageFormat::Png => ".png",
                ImageFormat::Jpeg => ".jpg",
                ImageFormat::WebP => ".webp",
                _ => return Err("Unsupported image format".into()),
            };
            let image = decode(file)?;
            // JPEG has no alpha channel. Composite onto white first.
            let image = if format == ImageFormat::Jpeg && image.color().has_alpha() {
                let mut bg = image::RgbaImage::from_pixel(
                    image.width(),
                    image.height(),
                    image::Rgba([255; 4]),
                );
                image::imageops::overlay(&mut bg, &image, 0, 0);
                DynamicImage::ImageRgba8(bg)
            } else {
                image
            };
            sibling(path, stem, &format!(" – Converted{suffix}"), |dest| {
                write_image(&image, dest, format)
            })
        }
        Operation::Copy(_) | Operation::Annotate(_) if !item.folder => {
            let copy = matches!(operation, Operation::Copy(_));
            let marks = match operation {
                Operation::Copy(m) | Operation::Annotate(m) => m,
                _ => unreachable!(),
            };
            let img = decode(file)?.into_rgba8();
            let img = DynamicImage::ImageRgba8(markup::render(img, &marks)?);
            if copy {
                let mut bytes = Cursor::new(Vec::new());
                img.write_to(&mut bytes, ImageFormat::Png)
                    .map_err(|_| "Could not prepare picture")?;
                Ok(Product::Clipboard(Arc::new(bytes.into_inner())))
            } else {
                sibling(path, stem, " – Edited.png", |dest| {
                    write_image(&img, dest, ImageFormat::Png)
                })
            }
        }
        _ => Err("Choose a supported file".into()),
    }
}

fn compress(file: File, path: &Path, temp: &Path) -> Result<(), String> {
    let writer = BufWriter::new(create(temp)?);
    let mut tar = tar::Builder::new(flate2::write::GzEncoder::new(
        writer,
        flate2::Compression::fast(),
    ));
    let root = Path::new(path.file_name().ok_or("Choose a file")?);
    let mut counts = (0, 0);
    append(&mut tar, file, root, &mut counts)?;
    let mut writer = tar
        .into_inner()
        .map_err(problem)?
        .finish()
        .map_err(problem)?;
    writer.flush().map_err(problem)
}

fn append<W: Write>(
    builder: &mut tar::Builder<W>,
    file: File,
    path: &Path,
    counts: &mut (u64, u64),
) -> Result<(), String> {
    use std::os::fd::AsRawFd;
    let meta = file.metadata().map_err(problem)?;
    counts.0 += 1;
    if counts.0 > MAX_ENTRIES || path.components().count() > 48 {
        return Err("Choose a smaller folder".into());
    }
    if meta.is_file() {
        counts.1 = counts.1.saturating_add(meta.len());
    }
    if counts.1 > MAX_ARCHIVE {
        return Err("Choose a file or folder under 1 GB".into());
    }
    let mut header = tar::Header::new_gnu();
    header.set_metadata_in_mode(&meta, tar::HeaderMode::Deterministic);
    header.set_mtime(meta.mtime().max(0) as u64);
    if meta.is_dir() {
        header.set_size(0);
        builder
            .append_data(&mut header, path, io::empty())
            .map_err(problem)?;
        // Enumerate from the open directory, including if it was renamed.
        let anchor = PathBuf::from(format!("/proc/self/fd/{}", file.as_raw_fd()));
        for entry in fs::read_dir(&anchor).map_err(problem)? {
            let entry = entry.map_err(problem)?;
            let kind = entry.file_type().map_err(problem)?;
            if !kind.is_file() && !kind.is_dir() {
                return Err("Folders with links or special files cannot be packed".into());
            }
            let data = regular(&entry.path(), kind.is_dir())?;
            append(builder, data, &path.join(entry.file_name()), counts)?;
        }
    } else {
        use std::io::Read;
        let mut contents = file.take(meta.len());
        builder
            .append_data(&mut header, path, &mut contents)
            .map_err(problem)?;
        if contents.limit() != 0
            || contents
                .get_ref()
                .metadata()
                .map_err(problem)?
                .modified()
                .ok()
                != meta.modified().ok()
        {
            return Err("A file changed while packing".into());
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::super::Target;
    use super::*;
    struct Directory(PathBuf);
    impl Directory {
        fn new() -> Self {
            let p = std::env::temp_dir().join(format!(
                "halcyon-shelf-test-{:x}",
                getrandom::u64().unwrap()
            ));
            fs::DirBuilder::new().mode(0o700).create(&p).unwrap();
            Self(p)
        }
    }
    impl Drop for Directory {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }
    fn selected(path: &Path) -> Item {
        let mut item = Item::new(Target::Path(path.into()));
        assert!(item.stat());
        item
    }
    fn output(path: &Path, action: Operation) -> PathBuf {
        let Product::File(result) = perform(&selected(path), action).unwrap() else {
            panic!("expected a file")
        };
        assert!(result.starts_with(path.parent().unwrap()));
        result
    }
    #[test]
    fn a_folder_round_trip_leaves_existing_files_untouched() {
        let root = Directory::new();
        let dir = root.0.join("Review");
        fs::create_dir_all(dir.join("Nested")).unwrap();
        let data = b"private sample";
        fs::write(dir.join("Nested/demo.md"), data).unwrap();
        let archive = output(&dir, Operation::Compress);
        assert_eq!(archive, root.0.join("Review.tar.gz"));
        let extracted = output(&archive, Operation::Extract);
        assert_eq!(extracted, root.0.join("Review (2)"));
        assert_eq!(
            fs::read(extracted.join("Review/Nested/demo.md")).unwrap(),
            data
        );
        assert_eq!(fs::read(dir.join("Nested/demo.md")).unwrap(), data);
        let next = output(&dir, Operation::Compress);
        assert_eq!(next, root.0.join("Review (2).tar.gz"));
        assert_eq!(fs::read_dir(&root.0).unwrap().count(), 4);
    }

    #[test]
    fn rename_has_one_component_no_clobber_and_a_fresh_selection() {
        let root = Directory::new();
        let p = root.0.join("memo");
        fs::write(&p, b"original").unwrap();
        let item = selected(&p);
        fs::write(root.0.join("taken"), b"untouched").unwrap();
        for bad in [
            "",
            "..",
            ".",
            "/etc",
            "../outside",
            "sub/file",
            "taken",
            "memo",
            "a\nb",
        ] {
            assert!(perform(&item, Operation::Rename(bad.into())).is_err());
            assert_eq!(fs::read(&p).unwrap(), b"original");
        }
        assert_eq!(fs::read(root.0.join("taken")).unwrap(), b"untouched");
        let new = output(&p, Operation::Rename("Málaga notes".into()));
        assert!(!p.exists());
        assert_eq!(fs::read(new).unwrap(), b"original");
        fs::write(&p, b"another!").unwrap();
        assert!(perform(&item, Operation::Rename("stale".into())).is_err());
        assert!(p.exists());
        assert!(!root.0.join("stale").exists());
    }

    #[test]
    fn links_and_bad_archives_leave_no_partial_output() {
        let root = Directory::new();
        let dir = root.0.join("links");
        fs::create_dir(&dir).unwrap();
        fs::write(root.0.join("target"), b"example").unwrap();
        std::os::unix::fs::symlink("../target", dir.join("alias")).unwrap();
        assert!(perform(&selected(&dir), Operation::Compress).is_err());
        assert!(perform(&selected(&dir.join("alias")), Operation::Compress).is_err());
        let broken = root.0.join("broken.zip");
        fs::write(&broken, b"PK\x03\x04").unwrap();
        assert!(perform(&selected(&broken), Operation::Extract).is_err());
        let tar = root.0.join("links.tar");
        let mut writer = tar::Builder::new(File::create(&tar).unwrap());
        let mut header = tar::Header::new_gnu();
        header.set_entry_type(tar::EntryType::Symlink);
        header.set_size(0);
        writer.append_link(&mut header, "alias", "target").unwrap();
        writer.finish().unwrap();
        assert!(perform(&selected(&tar), Operation::Extract).is_err());
        assert_eq!(fs::read_dir(&root.0).unwrap().count(), 4);
    }

    #[test]
    fn picture_actions_keep_resolution_and_preserve_the_original() {
        let root = Directory::new();
        let png = root.0.join("Screenshot.png");
        let pixels = image::RgbaImage::from_pixel(800, 488, image::Rgba([10, 255, 0, 40]));
        pixels.save(&png).unwrap();
        let bytes = fs::read(&png).unwrap();
        let item = selected(&png);
        assert!(preview(&item).unwrap().width() <= markup::WIDTH);
        for format in [ImageFormat::Png, ImageFormat::WebP, ImageFormat::Jpeg] {
            let saved = output(&png, Operation::Convert(format));
            assert_ne!(saved, png);
            let converted = image::open(saved).unwrap();
            assert_eq!(converted.width(), 800);
            if format == ImageFormat::Jpeg {
                assert!(converted.to_rgb8().get_pixel(1, 1)[0] > 205);
            }
        }
        let marks = vec![markup::Mark {
            tool: markup::Tool::Cover,
            from: [0.15, 0.2],
            to: [0.7, 0.7],
            color: [0; 3],
        }];
        let annotated = output(&png, Operation::Annotate(marks.clone()));
        let Product::Clipboard(copy) = perform(&item, Operation::Copy(marks)).unwrap() else {
            panic!()
        };
        let result = image::open(annotated).unwrap().to_rgba8();
        assert_eq!(result.get_pixel(300, 200).0, [16, 17, 21, 255]);
        assert_eq!(image::load_from_memory(&copy).unwrap().to_rgba8(), result);
        assert_eq!(fs::read(&png).unwrap(), bytes);
    }
}
