use std::fs;
use std::path::{Path, PathBuf};

use resvg::tiny_skia::{Color, Pixmap, Transform};
use resvg::usvg::{Options, Resolvers, Tree};

fn render_svg_centered(
    tree: &Tree,
    width: u32,
    height: u32,
    fill_fraction: f32,
    backdrop: Option<Color>,
) -> Vec<u8> {
    let mut pixmap = Pixmap::new(width, height).expect("valid pixmap dimensions");
    if let Some(bg) = backdrop {
        pixmap.fill(bg);
    }
    let svg_size = tree.size();
    let target_side = (width.min(height) as f32) * fill_fraction;
    let scale = target_side / svg_size.width().max(svg_size.height());
    let drawn_w = svg_size.width() * scale;
    let drawn_h = svg_size.height() * scale;
    let tx = (width as f32 - drawn_w) * 0.5;
    let ty = (height as f32 - drawn_h) * 0.5;

    let transform = Transform::from_scale(scale, scale).post_translate(tx, ty);
    resvg::render(tree, transform, &mut pixmap.as_mut());
    pixmap.encode_png().expect("encode png")
}

/// Write a modern multi-resolution Windows ICO containing PNG-encoded RGBA frames.
fn write_ico(path: &Path, tree: &Tree, sizes: &[u32]) {
    let mut frames: Vec<(u32, Vec<u8>)> = Vec::with_capacity(sizes.len());
    for &sz in sizes {
        let png = render_svg_centered(tree, sz, sz, 1.0, None);
        frames.push((sz, png));
    }

    let count = frames.len() as u16;
    let header_size = 6u32 + 16u32 * (count as u32);
    let mut out = Vec::new();
    // ICONDIR header: reserved=0, type=1 (ICO), count
    out.extend_from_slice(&0u16.to_le_bytes());
    out.extend_from_slice(&1u16.to_le_bytes());
    out.extend_from_slice(&count.to_le_bytes());

    let mut offset = header_size;
    for (sz, png) in &frames {
        let dim = if *sz >= 256 { 0u8 } else { *sz as u8 };
        out.push(dim); // width
        out.push(dim); // height
        out.push(0); // color count
        out.push(0); // reserved
        out.extend_from_slice(&1u16.to_le_bytes()); // color planes
        out.extend_from_slice(&32u16.to_le_bytes()); // bits per pixel
        out.extend_from_slice(&(png.len() as u32).to_le_bytes());
        out.extend_from_slice(&offset.to_le_bytes());
        offset += png.len() as u32;
    }

    for (_, png) in &frames {
        out.extend_from_slice(png);
    }

    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).expect("create icon parent dir");
    }
    fs::write(path, out).expect("write ico");
}

fn save_asset(dir: &Path, name: &str, tree: &Tree, w: u32, h: u32, fill: f32) {
    let png = render_svg_centered(tree, w, h, fill, None);
    fs::write(dir.join(name), png).expect("write png asset");
}

fn save_store_graphic(
    dir: &Path,
    name: &str,
    tree: &Tree,
    w: u32,
    h: u32,
    fill: f32,
    backdrop: Option<Color>,
) {
    let png = render_svg_centered(tree, w, h, fill, backdrop);
    fs::write(dir.join(name), png).expect("write store logo png");
}

fn main() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let svg_path = root.join("media").join("Arithm.svg");
    let svg_bytes = fs::read(&svg_path).expect("read media/Arithm.svg");
    let tree = Tree::from_data(&svg_bytes, &Options::default(), &Resolvers::default())
        .expect("parse media/Arithm.svg");

    // 1. Multi-resolution Windows ICO
    let ico_path = root.join("media").join("Arithm.ico");
    write_ico(&ico_path, &tree, &[16, 24, 32, 48, 64, 128, 256]);
    println!("Wrote {}", ico_path.display());

    // 2. MSIX Store tile & logo PNGs
    let assets_dir = root.join("packaging").join("msix").join("assets");
    fs::create_dir_all(&assets_dir).expect("create assets dir");

    for &(w, h, name) in &[
        (50, 50, "StoreLogo.scale-100.png"),
        (63, 63, "StoreLogo.scale-125.png"),
        (75, 75, "StoreLogo.scale-150.png"),
        (100, 100, "StoreLogo.scale-200.png"),
        (200, 200, "StoreLogo.scale-400.png"),
    ] {
        save_asset(&assets_dir, name, &tree, w, h, 0.90);
    }

    for &(w, h, name) in &[
        (44, 44, "Square44x44Logo.scale-100.png"),
        (55, 55, "Square44x44Logo.scale-125.png"),
        (66, 66, "Square44x44Logo.scale-150.png"),
        (88, 88, "Square44x44Logo.scale-200.png"),
        (176, 176, "Square44x44Logo.scale-400.png"),
    ] {
        save_asset(&assets_dir, name, &tree, w, h, 0.88);
    }
    for &sz in &[16u32, 24, 32, 48, 256] {
        save_asset(
            &assets_dir,
            &format!("Square44x44Logo.targetsize-{sz}.png"),
            &tree,
            sz,
            sz,
            0.94,
        );
        save_asset(
            &assets_dir,
            &format!("Square44x44Logo.targetsize-{sz}_altform-unplated.png"),
            &tree,
            sz,
            sz,
            0.94,
        );
        save_asset(
            &assets_dir,
            &format!("Square44x44Logo.targetsize-{sz}_altform-lightunplated.png"),
            &tree,
            sz,
            sz,
            0.94,
        );
    }

    for &(w, h, name) in &[
        (150, 150, "Square150x150Logo.scale-100.png"),
        (188, 188, "Square150x150Logo.scale-125.png"),
        (225, 225, "Square150x150Logo.scale-150.png"),
        (300, 300, "Square150x150Logo.scale-200.png"),
        (600, 600, "Square150x150Logo.scale-400.png"),
    ] {
        save_asset(&assets_dir, name, &tree, w, h, 0.64);
    }

    for &(w, h, name) in &[
        (310, 150, "Wide310x150Logo.scale-100.png"),
        (388, 188, "Wide310x150Logo.scale-125.png"),
        (465, 225, "Wide310x150Logo.scale-150.png"),
        (620, 300, "Wide310x150Logo.scale-200.png"),
    ] {
        save_asset(&assets_dir, name, &tree, w, h, 0.70);
    }

    // 3. Partner Center Store listing graphics (media/store-logos/)
    let store_dir = root.join("media").join("store-logos");
    fs::create_dir_all(&store_dir).expect("create media/store-logos");
    let soft_backdrop = Some(Color::from_rgba8(238, 243, 250, 255));
    save_store_graphic(
        &store_dir,
        "poster-720x1080.png",
        &tree,
        720,
        1080,
        0.58,
        soft_backdrop,
    );
    save_store_graphic(
        &store_dir,
        "boxart-1080x1080.png",
        &tree,
        1080,
        1080,
        0.62,
        soft_backdrop,
    );
    save_store_graphic(&store_dir, "tile-300x300.png", &tree, 300, 300, 0.86, None);
    save_store_graphic(&store_dir, "tile-150x150.png", &tree, 150, 150, 0.86, None);
    save_store_graphic(&store_dir, "tile-71x71.png", &tree, 71, 71, 0.86, None);

    // Optional preview path for visual inspection when passed as CLI argument.
    if let Some(preview_arg) = std::env::args().nth(1) {
        let preview_path = PathBuf::from(preview_arg);
        if let Some(parent) = preview_path.parent() {
            fs::create_dir_all(parent).expect("create preview dir");
        }
        let png = render_svg_centered(&tree, 512, 512, 1.0, None);
        fs::write(&preview_path, png).expect("write preview png");
        println!("Wrote preview {}", preview_path.display());
    }

    println!(
        "Generated 34 MSIX assets in {} and 5 Store logos in {}",
        assets_dir.display(),
        store_dir.display()
    );
}
