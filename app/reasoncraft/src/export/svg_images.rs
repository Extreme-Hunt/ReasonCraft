//! The images of an export: each loaded once, however many boxes show it.
//!
//! The SVG a PNG or a PDF is made from only names them (`image:0`), and
//! usvg takes the bytes from here. An SVG file defines each once, in
//! `<defs>`, and places it with `<use>`.

use std::collections::HashMap;
use std::fmt::Write as _;
use std::sync::Arc;

use base64::Engine as _;
use base64::engine::general_purpose::STANDARD as BASE64;
use reasoncraft_core::Assets;
use resvg::usvg::{self, fontdb};

use super::ExportError;
use super::assets::export_png_bytes;
use crate::canvas::images::MAX_STORED_SIDE;
use crate::scene::{Scene, Shape};

/// The most bytes the images in one export may take together.
pub const MAX_IMAGE_BYTES: u64 = 512 * 1024 * 1024;

pub(super) const PNG_SIGNATURE: &[u8] = b"\x89PNG\r\n\x1a\n";
/// Where the size in a PNG's header ends.
const PNG_SIZE_END: usize = 24;

/// How often an export holds an image that several boxes show.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Copies {
    Once,
    /// svg2pdf writes the image again at each place it is drawn.
    EachUse,
}

struct Image {
    png: Arc<Vec<u8>>,
    size: (u32, u32),
}

/// The images a scene shows, as PNG.
pub(super) struct Images {
    list: Vec<Image>,
    /// The place in `list` of each asset the scene names; `None` for one
    /// that is missing or that the canvas refuses to draw.
    by_asset: HashMap<String, Option<usize>>,
}

impl Images {
    /// The images of `scene`, or `ImagesTooLarge` as soon as they would
    /// take more than `limit` bytes in an export that holds `copies`.
    pub fn load(
        scene: &Scene,
        assets: &Assets,
        copies: Copies,
        limit: u64,
    ) -> Result<Self, ExportError> {
        let mut images = Self {
            list: Vec::new(),
            by_asset: HashMap::new(),
        };
        let mut total = 0;
        for shape in &scene.shapes {
            let Shape::Image { asset, .. } = shape else {
                continue;
            };
            let known = images.by_asset.get(asset).copied();
            let index = known.unwrap_or_else(|| {
                let index = load(assets, asset).map(|image| {
                    images.list.push(image);
                    images.list.len() - 1
                });
                images.by_asset.insert(asset.clone(), index);
                index
            });
            if let Some(index) = index
                && (known.is_none() || copies == Copies::EachUse)
            {
                total += images.list[index].png.len() as u64;
            }
            if total > limit {
                return Err(ExportError::ImagesTooLarge);
            }
        }
        Ok(images)
    }

    /// The image of `asset`, unless it is drawn as missing.
    pub fn index(&self, asset: &str) -> Option<usize> {
        self.by_asset.get(asset).copied().flatten()
    }

    /// Image `index`'s width and height in pixels.
    pub fn size(&self, index: usize) -> (u32, u32) {
        self.list[index].size
    }

    /// The images as an SVG file defines them, each in its own size.
    pub fn definitions(&self) -> String {
        let mut out = String::new();
        if self.list.is_empty() {
            return out;
        }
        out.push_str("<defs>\n");
        for (index, image) in self.list.iter().enumerate() {
            let (w, h) = image.size;
            let _ = write!(
                out,
                "<image id=\"{}\" width=\"{w}\" height=\"{h}\" \
                 xlink:href=\"data:image/png;base64,",
                id(index)
            );
            BASE64.encode_string(image.png.as_slice(), &mut out);
            out.push_str("\"/>\n");
        }
        out.push_str("</defs>\n");
        out
    }

    /// `svg`, which names its images by [`href`], read with their bytes.
    pub fn tree(&self, svg: &str, fonts: Arc<fontdb::Database>) -> Result<usvg::Tree, usvg::Error> {
        parse(svg, fonts, |index| Some(self.list.get(index)?.png.clone()))
    }

    /// `svg`, which names its images by [`href`], as an SVG file with its
    /// text turned into paths. `None` if usvg does not read it, or writes
    /// its images in a way this does not know.
    pub fn outlined(&self, svg: &str, fonts: Arc<fontdb::Database>) -> Option<String> {
        // usvg writes an image's bytes at each place it is drawn, so it
        // gets a stand-in: a PNG's start, for the size, and a number.
        let stand_ins: Vec<Arc<Vec<u8>>> = (0u32..)
            .zip(&self.list)
            .map(|(n, image)| {
                let mut bytes = image.png[..PNG_SIZE_END].to_vec();
                bytes.extend(n.to_be_bytes());
                Arc::new(bytes)
            })
            .collect();
        let tree = parse(svg, fonts, |index| stand_ins.get(index).cloned()).ok()?;
        let outlined = tree.to_string(&usvg::WriteOptions::default());
        if !outlined.contains("<image ") {
            return Some(outlined);
        }
        let by_data: HashMap<String, usize> = (stand_ins.iter().enumerate())
            .map(|(index, bytes)| (BASE64.encode(bytes.as_slice()), index))
            .collect();
        let root = outlined.find("<svg")?;
        let body = root + outlined[root..].find('>')? + 1;
        let mut out = outlined[..body].to_owned();
        out.push('\n');
        out.push_str(&self.definitions());
        let mut pieces = outlined[body..].split("<image ");
        out.push_str(pieces.next()?);
        for piece in pieces {
            let (element, rest) = piece.split_once("/>")?;
            let (_, data) = element.split_once(";base64,")?;
            let index = by_data.get(data.split('"').next()?.trim())?;
            let _ = write!(out, "<use xlink:href=\"#{}\"/>", id(*index));
            out.push_str(rest);
        }
        Some(out)
    }
}

/// The element that defines image `index` in an SVG file.
pub(super) fn id(index: usize) -> String {
    format!("image-{index}")
}

/// How an SVG that is not a file of its own names image `index`.
pub(super) fn href(index: usize) -> String {
    format!("image:{index}")
}

/// `svg` read by usvg, with the PNG of each image it names from `png`.
fn parse(
    svg: &str,
    fonts: Arc<fontdb::Database>,
    png: impl Fn(usize) -> Option<Arc<Vec<u8>>> + Send + Sync,
) -> Result<usvg::Tree, usvg::Error> {
    let options = usvg::Options {
        fontdb: fonts,
        image_href_resolver: usvg::ImageHrefResolver {
            resolve_string: Box::new(move |href, _| {
                let index = href.strip_prefix("image:")?.parse().ok()?;
                Some(usvg::ImageKind::PNG(png(index)?))
            }),
            ..Default::default()
        },
        ..Default::default()
    };
    usvg::Tree::from_str(svg, &options)
}

/// `asset` as a PNG the canvas would draw (see [`MAX_STORED_SIDE`]).
fn load(assets: &Assets, asset: &str) -> Option<Image> {
    let stored = assets.get(asset)?;
    let png = export_png_bytes(&stored)?;
    let size @ (w, h) = png_size(&png)?;
    (w.min(h) > 0 && w.max(h) <= MAX_STORED_SIDE).then(|| Image {
        png: Arc::new(png.into_owned()),
        size,
    })
}

/// The width and height in a PNG's header (`IHDR`, the first chunk);
/// `None` when `bytes` do not start like a PNG.
fn png_size(bytes: &[u8]) -> Option<(u32, u32)> {
    let header = bytes.get(..PNG_SIZE_END)?.strip_prefix(PNG_SIGNATURE)?;
    if &header[4..8] != b"IHDR" {
        return None;
    }
    let be = |b: &[u8]| u32::from_be_bytes([b[0], b[1], b[2], b[3]]);
    Some((be(&header[8..12]), be(&header[12..16])))
}
