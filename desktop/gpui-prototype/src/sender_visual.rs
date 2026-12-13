use crate::{reader, theme};
use emc2_gpui_prototype::{mail::Account, sender};
use gpui::{Div, Image, ImageFormat, ObjectFit, RenderImage, div, img, prelude::*, px, rgb};
use std::sync::{Arc, OnceLock};

/// Rasterize the first frame only. SVGs have a fixed output budget and cannot
/// resolve filesystem paths, external images, embedded images or system fonts.
/// Pattern paint servers are unsupported because their intermediate allocation
/// size is not constrained by the output bitmap.
pub fn decode(mime: &str, bytes: &[u8]) -> Option<Arc<RenderImage>> {
    if mime.split(';').next()?.trim() != "image/svg+xml" {
        let decoded = reader::decode_image(mime.split(';').next()?.trim(), bytes)?;
        let size = decoded.size(0);
        let buffer = image::RgbaImage::from_raw(
            size.width.0 as u32,
            size.height.0 as u32,
            decoded.as_bytes(0)?.to_vec(),
        )?;
        let thumbnail = image::imageops::thumbnail(&buffer, 48, 48);
        return Some(Arc::new(RenderImage::new([image::Frame::new(thumbnail)])));
    }
    let mut options = resvg::usvg::Options::default();
    options.image_href_resolver = resvg::usvg::ImageHrefResolver {
        resolve_data: Box::new(|_, _, _| None),
        resolve_string: Box::new(|_, _| None),
    };
    let tree = resvg::usvg::Tree::from_data(bytes, &options).ok()?;
    // Inspect renderable roots directly: usvg's paint-server inventory misses
    // patterns deeper in linked mask/clip chains followed by resvg.
    if !supported_svg(tree.root(), 0, &mut 4096) {
        return None;
    }
    let size = tree.size();
    let scale = 48. / size.width().max(size.height());
    let mut pixels = resvg::tiny_skia::Pixmap::new(48, 48)?;
    resvg::render(
        &tree,
        resvg::tiny_skia::Transform::from_row(
            scale,
            0.,
            0.,
            scale,
            (48. - size.width() * scale) / 2.,
            (48. - size.height() * scale) / 2.,
        ),
        &mut pixels.as_mut(),
    );
    // tiny-skia is premultiplied RGBA; GPUI expects straight BGRA.
    let mut bytes = pixels.take();
    for pixel in bytes.chunks_exact_mut(4) {
        let alpha = pixel[3] as u32;
        if alpha > 0 {
            for color in &mut pixel[..3] {
                *color = ((*color as u32 * 255 / alpha).min(255)) as u8;
            }
        }
        pixel.swap(0, 2);
    }
    let buffer = image::RgbaImage::from_raw(48, 48, bytes)?;
    Some(Arc::new(RenderImage::new([image::Frame::new(buffer)])))
}

/// resvg's pattern tiles are not bounded by the 48px output. Accept ordinary
/// vector/gradient paint, but reject patterns anywhere the renderer can reach.
/// Bound traversal depth/work as well, including shared linked resources.
fn supported_svg(group: &resvg::usvg::Group, depth: usize, budget: &mut usize) -> bool {
    use resvg::usvg::{Node, Paint, filter::Kind};
    if depth > 32 || *budget == 0 {
        return false;
    }
    *budget -= 1;
    for (index, mask) in std::iter::successors(group.mask(), |mask| mask.mask()).enumerate() {
        if !supported_svg(mask.root(), depth + index + 1, budget) {
            return false;
        }
    }
    for (index, clip) in
        std::iter::successors(group.clip_path(), |clip| clip.clip_path()).enumerate()
    {
        if !supported_svg(clip.root(), depth + index + 1, budget) {
            return false;
        }
    }
    for primitive in group
        .filters()
        .iter()
        .flat_map(|filter| filter.primitives())
    {
        if let Kind::Image(image) = primitive.kind()
            && !supported_svg(image.root(), depth + 1, budget)
        {
            return false;
        }
    }
    group.children().iter().all(|node| {
        let Some(remaining) = budget.checked_sub(1) else {
            return false;
        };
        *budget = remaining;
        match node {
            Node::Group(group) => supported_svg(group, depth + 1, budget),
            Node::Path(path) => {
                !path
                    .fill()
                    .is_some_and(|fill| matches!(fill.paint(), Paint::Pattern(_)))
                    && !path
                        .stroke()
                        .is_some_and(|stroke| matches!(stroke.paint(), Paint::Pattern(_)))
            }
            Node::Text(text) => supported_svg(text.flattened(), depth + 1, budget),
            // Embedded/remote images are disabled by the resolver above.
            Node::Image(_) => false,
        }
    })
}

pub fn avatar(
    name: &str,
    address: &str,
    hidden: bool,
    unread: bool,
    logo: Option<Arc<RenderImage>>,
) -> Div {
    let palette = theme::palette();
    div()
        .relative()
        .size(px(24.))
        .flex_none()
        .flex()
        .items_center()
        .justify_center()
        .rounded_full()
        .bg(rgb(if logo.is_some() {
            0xffffff
        } else {
            palette.soft
        }))
        .when(logo.is_some(), |avatar| {
            avatar.border_1().border_color(rgb(palette.rule))
        })
        .text_size(px(12.))
        .font_weight(gpui::FontWeight::MEDIUM)
        .text_color(rgb(if hidden {
            palette.muted
        } else {
            palette.category_ink[sender::tone(address)]
        }))
        .when_some(logo.clone(), |avatar, logo| {
            avatar.child(
                div()
                    .size(px(18.))
                    .rounded_full()
                    .overflow_hidden()
                    .flex()
                    .items_center()
                    .justify_center()
                    .child(img(logo).size(px(18.)).object_fit(ObjectFit::Contain)),
            )
        })
        .when(logo.is_none(), |avatar| {
            avatar.child(if hidden {
                "·".into()
            } else {
                name.chars()
                    .next()
                    .unwrap_or('?')
                    .to_uppercase()
                    .to_string()
            })
        })
        .when(unread, |avatar| {
            avatar.child(
                div()
                    .absolute()
                    .right(px(-2.))
                    .bottom(px(-1.))
                    .size(px(8.))
                    .rounded_full()
                    .border_1()
                    .border_color(rgb(palette.pane))
                    .bg(rgb(palette.accent)),
            )
        })
}

pub fn provider(account: &Account, hidden: bool) -> Div {
    provider_sized(account, hidden, 16.)
}

pub fn provider_sized(account: &Account, hidden: bool, icon_size: f32) -> Div {
    // Provider is account metadata, not guessed from a company sender domain.
    let provider = if hidden {
        ""
    } else {
        account.provider.as_str()
    };
    static GMAIL: OnceLock<Arc<Image>> = OnceLock::new();
    static ICLOUD: OnceLock<Arc<Image>> = OnceLock::new();
    static OUTLOOK: OnceLock<Arc<Image>> = OnceLock::new();
    let mark = match provider {
        "gmail" | "gmail-imap" => Some(
            GMAIL
                .get_or_init(|| {
                    svg_image(
                        "<path fill='#4285F4' d='M2 18.5C2 19.33 2.67 20 3.5 20H6V11.2L2 8.2V18.5Z'/>\
                         <path fill='#34A853' d='M18 20H20.5C21.33 20 22 19.33 22 18.5V8.2L18 11.2V20Z'/>\
                         <path fill='#FBBC04' d='M18 4.7V11.2L22 8.2V6.2C22 4.35 19.89 3.29 18.4 4.4L18 4.7Z'/>\
                         <path fill='#EA4335' d='M6 11.2V4.7L12 9.2L18 4.7V11.2L12 15.7L6 11.2Z'/>\
                         <path fill='#C5221F' d='M2 6.2V8.2L6 11.2V4.7L5.6 4.4C4.11 3.29 2 4.35 2 6.2Z'/>",
                    )
                })
                .clone(),
        ),
        "icloud" => Some(
            ICLOUD
                .get_or_init(|| {
                    svg_image(
                        "<path fill='#369CF4' d='M6.5 19H18C20.21 19 22 17.21 22 15C22 12.96 20.47 11.28 18.49 11.03C17.85 7.6 14.84 5 11.22 5C7.17 5 3.89 8.28 3.89 12.33C3.89 12.56 3.9 12.78 3.93 13C2.8 13.56 2 14.72 2 16.06C2 17.68 3.32 19 4.94 19H6.5Z'/>",
                    )
                })
                .clone(),
        ),
        "microsoft" => Some(
            OUTLOOK
                .get_or_init(|| {
                    svg_image(
                        "<rect x='8' y='4' width='14' height='16' rx='2' fill='#28A8EA'/>\
                         <path fill='#0078D4' d='M8 9.5L15 14L22 9.5V18C22 19.1 21.1 20 20 20H10C8.9 20 8 19.1 8 18V9.5Z'/>\
                         <rect x='2' y='6' width='12' height='12' rx='2' fill='#0364B8'/>\
                         <circle cx='8' cy='12' r='3.2' fill='none' stroke='#FFFFFF' stroke-width='1.8'/>",
                    )
                })
                .clone(),
        ),
        _ => None,
    };
    let cell_size = icon_size + 2.;
    div()
        .size(px(cell_size))
        .flex_none()
        .flex()
        .items_center()
        .justify_center()
        .when_some(mark.clone(), |cell, mark| {
            cell.child(img(mark).size(px(icon_size)).object_fit(ObjectFit::Contain))
        })
        .when(mark.is_none(), |cell| {
            cell.child(theme::icon("read").size(px((icon_size - 1.).max(12.))))
        })
}

fn svg_image(markup: &str) -> Arc<Image> {
    Arc::new(Image::from_bytes(ImageFormat::Svg, format!("<svg xmlns='http://www.w3.org/2000/svg' width='24' height='24' viewBox='0 0 24 24'>{markup}</svg>").into_bytes()))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn svg_falls_back_for_excessive_layers_or_render_work() {
        let deep = format!(
            "<svg xmlns='http://www.w3.org/2000/svg' width='1' height='1'>{}<rect width='1' height='1'/>{}</svg>",
            "<g opacity='.9'>".repeat(40),
            "</g>".repeat(40),
        );
        assert!(decode("image/svg+xml", deep.as_bytes()).is_none());
        let wide = format!(
            "<svg xmlns='http://www.w3.org/2000/svg' width='1' height='1'>{}</svg>",
            "<rect width='1' height='1'/>".repeat(5000),
        );
        assert!(decode("image/svg+xml", wide.as_bytes()).is_none());
    }

    #[test]
    fn svg_rejects_pattern_in_full_linked_mask_chain() {
        let svg = b"<svg xmlns='http://www.w3.org/2000/svg' width='1' height='1'><defs><pattern id='p' patternUnits='userSpaceOnUse' width='2' height='2'><rect width='2' height='2' fill='red'/></pattern><mask id='deep'><rect width='1' height='1' fill='url(#p)'/></mask><mask id='middle' mask='url(#deep)'><rect width='1' height='1' fill='white'/></mask><mask id='outer' mask='url(#middle)'><rect width='1' height='1' fill='white'/></mask></defs><rect width='1' height='1' fill='red' mask='url(#outer)'/></svg>";
        assert!(decode("image/svg+xml", svg).is_none());
        let ordinary = std::str::from_utf8(svg)
            .unwrap()
            .replace("fill='url(#p)'", "fill='white'");
        assert!(decode("image/svg+xml", ordinary.as_bytes()).is_some());
        let large = std::str::from_utf8(svg).unwrap().replace("'2'", "'100000'");
        assert!(decode("image/svg+xml", large.as_bytes()).is_none());
    }

    #[test]
    fn svg_pattern_paint_is_rejected_before_rasterization() {
        // Small tile: safely reproduces the extra allocation without exhausting
        // memory in the regression test before the guard is installed.
        let svg = b"<svg xmlns='http://www.w3.org/2000/svg' width='1' height='1'><defs><pattern id='tile' patternUnits='userSpaceOnUse' width='2' height='2'><rect width='2' height='2' fill='red'/></pattern></defs><rect width='1' height='1' fill='url(#tile)'/></svg>";
        assert!(decode("image/svg+xml", svg).is_none());
        let svg = std::str::from_utf8(svg).unwrap();
        // These must be rejected before resvg can allocate huge tile buffers.
        for dimensions in ["1000", "100000"] {
            let oversized = svg.replace("'2'", &format!("'{dimensions}'"));
            assert!(decode("image/svg+xml", oversized.as_bytes()).is_none());
        }
        let stroke = svg.replace("fill='url(#tile)'", "fill='none' stroke='url(#tile)'");
        assert!(decode("image/svg+xml", stroke.as_bytes()).is_none());
        let masked = svg.replace(
            "<rect width='1' height='1' fill='url(#tile)'/>",
            "<mask id='m'><rect width='1' height='1' fill='url(#tile)'/></mask><rect width='1' height='1' mask='url(#m)'/>",
        );
        assert!(decode("image/svg+xml", masked.as_bytes()).is_none());

        let gradient = b"<svg xmlns='http://www.w3.org/2000/svg' width='24' height='24'><defs><linearGradient id='g'><stop stop-color='red'/><stop offset='1' stop-color='blue'/></linearGradient></defs><rect width='24' height='24' fill='url(#g)'/></svg>";
        assert!(decode("image/svg+xml", gradient).is_some());
    }

    #[test]
    fn ico_favicons_decode_for_service_mime_types() {
        use image::{ExtendedColorType, ImageEncoder, codecs::ico::IcoEncoder};
        let mut bytes = Vec::new();
        IcoEncoder::new(&mut bytes)
            .write_image(
                &[255, 0, 0, 255].repeat(16 * 16),
                16,
                16,
                ExtendedColorType::Rgba8,
            )
            .unwrap();
        for mime in ["image/x-icon", "image/vnd.microsoft.icon"] {
            let logo = decode(mime, &bytes)
                .expect("service favicon should render, not fall back to initials");
            assert_eq!(&logo.as_bytes(0).unwrap()[..4], &[0, 0, 255, 255]);
        }
    }

    #[test]
    fn svg_logo_has_fixed_raster_budget_and_rejects_invalid_data() {
        let logo = decode("image/svg+xml", b"<svg xmlns='http://www.w3.org/2000/svg' width='100000' height='100000'><rect width='100000' height='100000' fill='red'/></svg>").unwrap();
        assert_eq!(logo.as_bytes(0).unwrap().len(), 48 * 48 * 4);
        assert!(decode("image/svg+xml", b"not an svg").is_none());
        assert!(decode("text/html", b"<script/>").is_none());
    }
}
