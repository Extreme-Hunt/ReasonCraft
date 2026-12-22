//! Images in exports: loaded and embedded once, drawn as they were, and
//! refused when they are too much for one file.

use std::io::Cursor;

use base64::Engine as _;
use eframe::egui::{Color32, Pos2, Rect, vec2};
use image::{DynamicImage, ImageFormat, RgbaImage};
use reasoncraft_core::Assets;
use resvg::usvg;

use super::raster::raster_tree;
use super::svg::{Embed, live_svg};
use super::svg_images::{Copies, Images, href};
use super::*;
use crate::scene::{Scene, Shape};
use crate::theme::Tokens;

/// A PNG with a gradient and a see-through corner.
fn png(w: u32, h: u32, blue: u8) -> Vec<u8> {
    let img = RgbaImage::from_fn(w, h, |x, y| {
        let alpha = if x < w / 3 && y < h / 3 { 90 } else { 255 };
        image::Rgba([(x * 255 / w) as u8, (y * 255 / h) as u8, blue, alpha])
    });
    let mut out = Vec::new();
    DynamicImage::ImageRgba8(img)
        .write_to(&mut Cursor::new(&mut out), ImageFormat::Png)
        .unwrap();
    out
}

/// A scene that shows `images` at the places given, over a coloured card
/// and next to a line of text.
fn scene_of_images(images: &[(&str, Rect)]) -> Scene {
    let bounds = Rect::from_min_size(Pos2::new(-10.0, 5.0), vec2(400.0, 300.0));
    let mut shapes = vec![
        Shape::Rect {
            rect: bounds,
            radius: 4.0,
            fill: Color32::from_rgb(200, 220, 160),
            stroke: None,
        },
        Shape::Text {
            origin: Pos2::new(20.0, 260.0),
            rows: vec!["<image href=\"image:0\"/> is text".into()],
            size: 14.0,
            bold: false,
            color: Color32::BLACK,
            align: eframe::egui::Align::Min,
            line_height: 18.0,
        },
    ];
    shapes.extend(images.iter().map(|(asset, rect)| Shape::Image {
        rect: *rect,
        asset: (*asset).to_owned(),
        missing: "missing".into(),
    }));
    Scene { shapes, bounds }
}

fn at(x: f32, y: f32, w: f32, h: f32) -> Rect {
    Rect::from_min_size(Pos2::new(x, y), vec2(w, h))
}

/// Two images, one of them shown three times at different sizes.
fn sample() -> (Scene, Assets) {
    let mut assets = Assets::default();
    let often = assets.insert("png", png(300, 200, 40));
    let once = assets.insert("png", png(7, 9, 200));
    let scene = scene_of_images(&[
        (&often, at(0.0, 10.0, 150.0, 100.0)),
        (&once, at(160.25, 20.5, 70.0, 90.0)),
        (&often, at(33.333, 120.125, 61.7, 41.1)),
        (&often, at(240.0, 120.0, 120.0, 110.0)),
    ]);
    (scene, assets)
}

/// The SVG the exports were made from before images were shared: every
/// image in full wherever it is drawn.
fn inline_svg(scene: &Scene, assets: &Assets, opts: &SvgOptions) -> String {
    let images = Images::load(scene, assets, Copies::Once, u64::MAX).unwrap();
    let mut svg = live_svg(scene, &images, opts, &bundled_font_family(), Embed::Named);
    for shape in &scene.shapes {
        let Shape::Image { asset, .. } = shape else {
            continue;
        };
        let data = base64::engine::general_purpose::STANDARD.encode(assets.get(asset).unwrap());
        let name = format!("xlink:href=\"{}\"", href(images.index(asset).unwrap()));
        svg = svg.replace(
            &name,
            &format!("xlink:href=\"data:image/png;base64,{data}\""),
        );
    }
    svg
}

fn live(tokens: &Tokens) -> SvgOptions {
    SvgOptions {
        text_as_paths: false,
        ..SvgOptions::new(tokens)
    }
}

#[test]
fn an_svg_file_holds_each_image_once_and_draws_the_same() {
    let (scene, assets) = sample();
    let tokens = Tokens::light();
    let fonts = bundled_fontdb();
    let opts = PngOptions::default();
    let family = bundled_font_family();
    for text_as_paths in [false, true] {
        let svg_opts = SvgOptions {
            text_as_paths,
            ..live(&tokens)
        };
        let svg = scene_to_svg(&scene, &assets, &svg_opts, &family).unwrap();
        assert_eq!(svg.matches("base64,").count(), 2, "two images, four uses");
        assert_eq!(svg.matches("<use ").count(), 4);
        assert!(!svg.contains("href=\"image:"), "no name only the app knows");
        let (w, h, got) = svg_to_rgba(&svg, &opts, &fonts).unwrap();
        // Compared with the same text form, so only the images can differ.
        let mut before = inline_svg(&scene, &assets, &live(&tokens));
        if text_as_paths {
            let read = usvg::Options {
                fontdb: shared_fontdb(),
                ..Default::default()
            };
            let tree = usvg::Tree::from_str(&before, &read).unwrap();
            before = tree.to_string(&usvg::WriteOptions::default());
        }
        let (w2, h2, want) = svg_to_rgba(&before, &opts, &fonts).unwrap();
        assert_eq!((w, h), (w2, h2));
        let off = got.iter().zip(&want).map(|(a, b)| a.abs_diff(*b)).max();
        assert!(
            off <= Some(2),
            "differs by {off:?} (paths: {text_as_paths})"
        );
    }
}

#[test]
fn png_and_pdf_are_what_they_were_with_every_image_in_full() {
    let (scene, assets) = sample();
    let tokens = Tokens::light();
    let fonts = bundled_fontdb();
    let opts = PngOptions::default();
    let before = inline_svg(&scene, &assets, &live(&tokens));
    let png = scene_to_png(&scene, &assets, &tokens, &opts, &fonts).unwrap();
    assert!(png == svg_to_png(&before, &opts, &fonts).unwrap());

    let setup = PageSetup::default();
    let before = inline_svg(&scene, &assets, &SvgOptions::for_pdf(&tokens));
    let images = |pdf: &[u8]| {
        let key = b"/Subtype /Image";
        pdf.windows(key.len()).filter(|w| w == key).count()
    };
    let pdf = scene_to_pdf(&scene, &assets, &tokens, &setup, &fonts).unwrap();
    let old = svg_to_pdf(&before, &setup, &fonts).unwrap();
    // The order of a PDF's names is not fixed, its size and images are.
    assert_eq!(pdf.len(), old.len());
    // Four, and a mask for each: svg2pdf repeats an image at each use,
    // which is why a PDF counts every use against the limit.
    assert_eq!((images(&pdf), images(&old)), (8, 8));
}

/// One image of 1 MiB in 513 boxes: past the limit in a PDF, which holds
/// it 513 times, and fine in an SVG, which holds it once. Nothing near
/// the limit is allocated.
#[test]
fn images_past_the_limit_are_refused_before_anything_is_made() {
    let mut bytes = png(8, 8, 0);
    bytes.resize(1024 * 1024, 0);
    let mut assets = Assets::default();
    let key = assets.insert("png", bytes);
    let uses = |n: usize| scene_of_images(&vec![(key.as_str(), at(0.0, 0.0, 10.0, 10.0)); n]);
    let tokens = Tokens::light();
    let limit = |n| Images::load(&uses(n), &assets, Copies::EachUse, MAX_IMAGE_BYTES).err();
    assert!(limit(512).is_none(), "exactly 512 MiB is allowed");
    assert_eq!(limit(513).unwrap().key(), "export-error-images_too_large");
    let (setup, fonts) = (PageSetup::default(), bundled_fontdb());
    let err = scene_to_pdf(&uses(513), &assets, &tokens, &setup, &fonts).unwrap_err();
    assert_eq!(err.key(), "export-error-images_too_large");
    let svg = scene_to_svg(&uses(513), &assets, &live(&tokens), "x").unwrap();
    assert!(svg.len() < 2 * 1024 * 1024, "{} bytes", svg.len());
    // Different images count once each, in an SVG too.
    let (scene, assets) = sample();
    let total: usize = (scene.shapes.iter())
        .filter_map(|s| match s {
            Shape::Image { asset, .. } => Some(asset),
            _ => None,
        })
        .collect::<std::collections::BTreeSet<_>>()
        .into_iter()
        .map(|asset| assets.get(asset).unwrap().len())
        .sum();
    let load = |limit| Images::load(&scene, &assets, Copies::Once, limit);
    assert!(load(total as u64).is_ok());
    assert!(matches!(
        load(total as u64 - 1),
        Err(ExportError::ImagesTooLarge)
    ));
}

/// The pixel size is checked first, before any image is loaded: with no
/// room for images at all, a PNG too large still says that.
#[test]
fn a_png_too_large_is_refused_before_its_images_are_loaded() {
    let (mut scene, assets) = sample();
    let tree = |scene: &Scene| {
        let (tokens, opts) = (Tokens::light(), PngOptions::default());
        raster_tree(scene, &assets, &tokens, &opts, &bundled_fontdb(), 0).unwrap_err()
    };
    assert_eq!(tree(&scene).key(), "export-error-images_too_large");
    scene.bounds = at(0.0, 0.0, 9000.0, 100.0);
    assert_eq!(tree(&scene).key(), "export-error-too_large");
}
