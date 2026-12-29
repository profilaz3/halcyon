fn main() {
    // Positive local-build identity. A copied binary is not a verified source
    // installation, and a package beside this build never owns this process.
    let out = std::path::PathBuf::from(std::env::var_os("OUT_DIR").unwrap());
    let profile = out.ancestors().nth(3).unwrap();
    println!(
        "cargo:rustc-env=HALCYON_BUILD_BINARY={}",
        profile.join("halcyon").display()
    );
    println!("cargo:rerun-if-changed=build.rs");
    gallery(&out);
    scenes(&out);
    embed(&out, "resources/looks", "built_in_looks.rs", "");
    embed(&out, "resources/themes", "built_in_themes.rs", "theme-");
}

/// Embeds every `<dir>/<id>.json`: the built-in looks in
/// `resources/looks` and the built-in themes in `resources/themes`. The file
/// name is the record's stable ID (lowercase letters, digits and single
/// hyphens); `prefix` goes in front of it (a theme's ID starts with
/// `theme-`, like the styles' own). The records themselves are checked when
/// the app parses them (and by the tests), so a bad file never ships quietly.
fn embed(out: &std::path::Path, folder: &str, file: &str, prefix: &str) {
    // The checkout cargo runs this for, not the one it was compiled in: a
    // target directory shared between checkouts reuses this script.
    let root = std::env::var_os("CARGO_MANIFEST_DIR").unwrap();
    let dir = std::path::Path::new(&root).join(folder);
    println!("cargo:rerun-if-changed={}", dir.display());
    let mut records = Vec::new();
    if let Ok(entries) = std::fs::read_dir(&dir) {
        for entry in entries.flatten() {
            let path = entry.path();
            let Some(id) = path
                .file_name()
                .and_then(|name| name.to_str())
                .and_then(|name| name.strip_suffix(".json"))
            else {
                continue;
            };
            let valid = !id.is_empty()
                && id.len() <= 48
                && !id.starts_with('-')
                && !id.ends_with('-')
                && !id.contains("--")
                && id
                    .chars()
                    .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-');
            assert!(
                valid,
                "{folder}/{id}.json: a built-in record's file name is its ID: lowercase letters, digits and hyphens"
            );
            println!("cargo:rerun-if-changed={}", path.display());
            records.push((format!("{prefix}{id}"), path));
        }
    }
    records.sort();
    let mut code = String::from("pub const FILES: &[(&str, &str)] = &[\n");
    for (id, path) in records {
        code.push_str(&format!(
            "    ({id:?}, include_str!({:?})),\n",
            path.display().to_string()
        ));
    }
    code.push_str("];\n");
    std::fs::write(out.join(file), code).unwrap();
}

/// The wallpapers behind a shared look's preview, at the size it is drawn.
/// The full pictures are installed beside the program, but a preview must not
/// depend on, or show, whatever files a computer has there.
fn scenes(out: &std::path::Path) {
    use std::{fmt::Write, fs};
    let folder = "assets/wallpapers";
    println!("cargo:rerun-if-changed={folder}");
    let mut names: Vec<String> = fs::read_dir(folder)
        .unwrap()
        .filter_map(|entry| {
            let name = entry.unwrap().file_name().into_string().unwrap();
            name.strip_suffix(".jpg").map(str::to_owned)
        })
        .collect();
    names.sort();
    // A decoded wallpaper takes about 30 MB, so only a few at a time.
    for some in names.chunks(4) {
        std::thread::scope(|threads| {
            for name in some {
                threads.spawn(move || {
                    let path = format!("{folder}/{name}.jpg");
                    let image = image::open(&path).unwrap_or_else(|e| panic!("{path}: {e}"));
                    let mut jpeg = Vec::new();
                    image::codecs::jpeg::JpegEncoder::new_with_quality(&mut jpeg, 90)
                        .encode_image(&image.thumbnail(1280, 720).to_rgb8())
                        .unwrap();
                    fs::write(out.join(format!("scene-{name}.jpg")), jpeg).unwrap();
                });
            }
        });
    }
    let mut code =
        String::from("fn scene(name: &str) -> Option<&'static [u8]> { Some(match name {\n");
    for name in &names {
        writeln!(code, "{name:?} => &include_bytes!(\"scene-{name}.jpg\")[..],").unwrap();
    }
    code.push_str("_ => return None, }) }");
    fs::write(out.join("scenes.rs"), code).unwrap();
}

/// Resize the curated Settings gallery once per build. Referencing the static
/// byte slices lets the OS page each preview in when a widget first shows it.
fn gallery(out: &std::path::Path) {
    use std::{fmt::Write, fs, path::Path};
    let mut files = Vec::new();
    for folder in ["assets/looks", "assets/previews"] {
        println!("cargo:rerun-if-changed={folder}");
        for entry in fs::read_dir(folder).unwrap() {
            let path = entry.unwrap().path();
            let name = path.file_name().unwrap().to_str().unwrap();
            let spec = if folder == "assets/looks" {
                name.strip_suffix("-wallpaper.jpg")
                    .map(|id| ("wallpaper", id, (640, 360)))
            } else {
                name.strip_suffix("-thumb.png")
                    .map(|id| ("bundled", id, (320, 180)))
                    .or_else(|| {
                        name.strip_suffix("-cover.jpg")
                            .map(|id| ("cover", id, (384, 216)))
                    })
            };
            if let Some((kind, id, bounds)) = spec {
                files.push((kind, id.to_owned(), bounds, path));
            }
        }
    }
    let ridge = Path::new("assets/wallpapers/halcyon-ridge.png");
    println!("cargo:rerun-if-changed={}", ridge.display());
    files.push(("bundled", "halcyon-ridge".into(), (320, 180), ridge.into()));
    files.sort();
    let mut code =
        String::from("fn compiled(kind: &str, id: &str) -> Option<Handle> { match (kind, id) {\n");
    let mut total = 0;
    for (kind, id, (w, h), path) in files {
        let image = image::open(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
        let pixels = if image.width() > w || image.height() > h {
            image.thumbnail(w, h).to_rgba8()
        } else {
            image.to_rgba8()
        };
        total += pixels.len();
        assert!(total <= 16 * 1024 * 1024, "compiled gallery exceeds 16 MiB");
        let (width, height) = pixels.dimensions();
        let filename = format!("{kind}-{id}.rgba");
        fs::write(out.join(&filename), pixels.as_raw()).unwrap();
        writeln!(code, "({kind:?}, {id:?}) => {{ static IMAGE: OnceLock<Handle> = OnceLock::new(); Some(IMAGE.get_or_init(|| Handle::from_rgba({width}, {height}, &include_bytes!({filename:?})[..])).clone()) }},").unwrap();
    }
    // A full-width comparison needs a sharper picture than a gallery tile.
    // Keep the large stills compressed and let the renderer load only the
    // selected one, without a runtime wallpaper read or a full 4K decode.
    for id in [
        "eclipse",
        "halcyon-night",
        "treeline",
        "sunwake",
        "b-side",
        "lemon-coast",
    ] {
        let path = format!("assets/wallpapers/{id}.jpg");
        println!("cargo:rerun-if-changed={path}");
        let image = image::open(&path).unwrap_or_else(|e| panic!("{path}: {e}"));
        let pixels = image.thumbnail(1152, 648).to_rgb8();
        let mut jpeg = Vec::new();
        image::codecs::jpeg::JpegEncoder::new_with_quality(&mut jpeg, 92)
            .encode_image(&pixels)
            .unwrap();
        let filename = format!("compare-{id}.jpg");
        fs::write(out.join(&filename), jpeg).unwrap();
        writeln!(code, "(\"compare\", {id:?}) => {{ static IMAGE: OnceLock<Handle> = OnceLock::new(); Some(IMAGE.get_or_init(|| Handle::from_bytes(&include_bytes!({filename:?})[..])).clone()) }},").unwrap();
    }
    code.push_str("_ => None, } }");
    fs::write(out.join("gallery.rs"), code).unwrap();
}
