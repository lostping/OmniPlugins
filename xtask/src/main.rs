//! Development tasks for the workspace.
//!
//! `cargo run -p xtask -- icons` renders every `assets/icons/*.svg` into
//! - `assets/icons/<name>.ico` (16, 24, 32, 48 and 256 px; embedded into the Windows binaries),
//! - `assets/icons/png/<name>-<size>.png` (16, 32 and 256 px, for the overview page),
//! - `assets/icons/index.html` (overview of all icons).
//!
//! `cargo run -p xtask -- dist` builds all checks in release mode for the host and packs them
//! with the documentation into `dist/` (ZIP on Windows, tar.gz elsewhere) plus a `.sha256`
//! file; `--target TRIPLE` cross-compiles. Static Linux packages are built by running the same command inside `rust:1-alpine`.
//!
//! `cargo run -p xtask -- scenarios run|docs|count` runs the check scenarios in
//! `tests/scenarios/` and renders `docs/scenarios/` (see `scenarios.rs`).

mod dist;
mod scenarios;

use std::fmt::Write as _;
use std::fs;
use std::path::{Path, PathBuf};

use anyhow::{Context, bail};
use resvg::{tiny_skia, usvg};

/// Sizes stored in the `.ico` files.
const ICO_SIZES: [u32; 5] = [16, 24, 32, 48, 256];
/// Sizes shown on the overview page.
const PREVIEW_SIZES: [u32; 3] = [16, 32, 256];

fn main() -> anyhow::Result<()> {
    match std::env::args().nth(1).as_deref() {
        Some("icons") => icons(&workspace_root().join("assets/icons")),
        Some("dist") => {
            let args: Vec<String> = std::env::args().skip(2).collect();
            dist::dist(&workspace_root(), &args)
        }
        Some("scenarios") => {
            let args: Vec<String> = std::env::args().skip(2).collect();
            scenarios::main(&scenario_root(), &args)
        }
        Some("helper") => {
            let args: Vec<String> = std::env::args().skip(2).collect();
            scenarios::helper(&args)
        }
        _ => bail!("usage: cargo run -p xtask -- icons|dist|scenarios"),
    }
}

/// Root for the scenarios: `OMNI_ROOT` (a copy of `tests/` and `docs/` on a test machine
/// without the source tree), else the workspace.
fn scenario_root() -> PathBuf {
    std::env::var_os("OMNI_ROOT").map_or_else(workspace_root, PathBuf::from)
}

fn workspace_root() -> PathBuf {
    // xtask lives directly below the workspace root
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .map_or_else(|| PathBuf::from("."), Path::to_path_buf)
}

/// Renders an SVG to PNG bytes of `size` × `size` pixels.
fn render_png(tree: &usvg::Tree, size: u32) -> anyhow::Result<Vec<u8>> {
    let mut pixmap = tiny_skia::Pixmap::new(size, size).context("cannot allocate pixmap")?;
    #[allow(clippy::cast_precision_loss)]
    let scale = size as f32 / tree.size().width();
    resvg::render(
        tree,
        tiny_skia::Transform::from_scale(scale, scale),
        &mut pixmap.as_mut(),
    );
    pixmap.encode_png().context("cannot encode PNG")
}

fn icons(dir: &Path) -> anyhow::Result<()> {
    let mut svgs: Vec<PathBuf> = fs::read_dir(dir)
        .with_context(|| format!("cannot read {}", dir.display()))?
        .filter_map(Result::ok)
        .map(|e| e.path())
        .filter(|p| p.extension().is_some_and(|e| e == "svg"))
        .collect();
    svgs.sort();
    if svgs.is_empty() {
        bail!("no SVG files in {}", dir.display());
    }
    let png_dir = dir.join("png");
    fs::create_dir_all(&png_dir)?;

    let mut names = Vec::new();
    for svg in &svgs {
        let name = svg
            .file_stem()
            .context("file name")?
            .to_string_lossy()
            .into_owned();
        let data = fs::read(svg)?;
        let tree = usvg::Tree::from_data(&data, &usvg::Options::default())
            .with_context(|| format!("cannot parse {}", svg.display()))?;

        let mut icon = ico::IconDir::new(ico::ResourceType::Icon);
        for size in ICO_SIZES {
            let png = render_png(&tree, size)?;
            let image = ico::IconImage::read_png(std::io::Cursor::new(&png))?;
            icon.add_entry(ico::IconDirEntry::encode(&image)?);
            if PREVIEW_SIZES.contains(&size) {
                fs::write(png_dir.join(format!("{name}-{size}.png")), &png)?;
            }
        }
        let mut file = fs::File::create(dir.join(format!("{name}.ico")))?;
        icon.write(&mut file)?;
        println!("{name}: ico {ICO_SIZES:?}, png {PREVIEW_SIZES:?}");
        names.push((name, title(&data)));
    }
    fs::write(dir.join("index.html"), overview(&names))?;
    println!("overview: {}", dir.join("index.html").display());
    Ok(())
}

/// Text of the `<title>` element (`check_disk – Festplatte mit Füllstand`).
fn title(svg: &[u8]) -> String {
    let text = String::from_utf8_lossy(svg);
    text.split_once("<title>")
        .and_then(|(_, rest)| rest.split_once("</title>"))
        .map(|(t, _)| t.to_owned())
        .unwrap_or_default()
}

fn overview(icons: &[(String, String)]) -> String {
    let mut rows = String::new();
    for (name, title) in icons {
        let description = title.split_once(" – ").map_or("", |(_, d)| d);
        let _ = write!(
            rows,
            r#"
    <figure>
      <div class="sizes">
        <img src="png/{name}-16.png" width="16" height="16" alt="{name} 16 px">
        <img src="png/{name}-32.png" width="32" height="32" alt="{name} 32 px">
        <img src="png/{name}-256.png" width="128" height="128" alt="{name} 256 px">
      </div>
      <figcaption><code>{name}</code><span>{description}</span></figcaption>
    </figure>"#
        );
    }
    format!(
        r#"<!doctype html>
<html lang="de">
<head>
<meta charset="utf-8">
<meta name="viewport" content="width=device-width, initial-scale=1">
<title>OmniPlugins Icons</title>
<style>
  :root {{ --bg: #f4f5f7; --card: #ffffff; --text: #1f2328; --muted: #5b6370; --line: #d8dce2; }}
  @media (prefers-color-scheme: dark) {{
    :root {{ --bg: #16181c; --card: #22252b; --text: #e6e8eb; --muted: #9aa2ad; --line: #353a42; }}
  }}
  body {{ margin: 0; padding: 24px 16px; background: var(--bg); color: var(--text);
         font: 15px/1.5 system-ui, sans-serif; }}
  h1 {{ font-size: 20px; margin: 0 0 4px; }}
  p {{ margin: 0 0 20px; color: var(--muted); }}
  .grid {{ display: grid; grid-template-columns: repeat(auto-fill, minmax(220px, 1fr)); gap: 16px; }}
  figure {{ margin: 0; padding: 16px; background: var(--card); border: 1px solid var(--line); border-radius: 12px; }}
  .sizes {{ display: flex; align-items: flex-end; gap: 16px; }}
  .sizes img:nth-child(-n+2) {{ image-rendering: pixelated; }}
  figcaption {{ margin-top: 12px; display: flex; flex-direction: column; }}
  figcaption span {{ color: var(--muted); font-size: 13px; }}
</style>
</head>
<body>
  <h1>OmniPlugins Icons</h1>
  <p>Je Icon 16 px, 32 px und 256 px (verkleinert auf 128 px). Erzeugt mit <code>cargo run -p xtask -- icons</code>.</p>
  <div class="grid">{rows}
  </div>
</body>
</html>
"#
    )
}
