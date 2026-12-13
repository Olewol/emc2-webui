use std::{collections::HashMap, io::Cursor, ops::Range, sync::Arc};

use emc2_gpui_prototype::reader_model::{Node, Reader, browser_url};
use gpui::{
    AnyElement, FontStyle, FontWeight, HighlightStyle, InteractiveText, ObjectFit, RenderImage,
    StyledText, UnderlineStyle, div, img, prelude::*, px, relative, rgb,
};
use image::{Frame, ImageFormat, ImageReader, Limits};

use crate::theme::{self, MAIL_BODY_SIZE, Palette};
pub type ImageCache = HashMap<String, Arc<RenderImage>>;

pub fn decode_image(mime: &str, bytes: &[u8]) -> Option<Arc<RenderImage>> {
    let format = match mime {
        "image/png" => ImageFormat::Png,
        "image/jpeg" => ImageFormat::Jpeg,
        "image/webp" => ImageFormat::WebP,
        "image/gif" => ImageFormat::Gif,
        "image/bmp" => ImageFormat::Bmp,
        "image/x-icon" | "image/vnd.microsoft.icon" => ImageFormat::Ico,
        _ => return None,
    };
    let make_reader = || {
        ImageReader::new(Cursor::new(bytes))
            .with_guessed_format()
            .ok()
            .filter(|guessed| guessed.format().is_some())
            .unwrap_or_else(|| ImageReader::with_format(Cursor::new(bytes), format))
    };
    let (width, height) = make_reader().into_dimensions().ok()?;
    if width.min(height) <= 2 || u64::from(width) * u64::from(height) > 2_000_000 {
        return None;
    }
    let mut decoder = make_reader();
    let mut limits = Limits::default();
    limits.max_image_width = Some(width);
    limits.max_image_height = Some(height);
    limits.max_alloc = Some(32 * 1024 * 1024);
    decoder.limits(limits);
    let mut pixels = decoder.decode().ok()?.into_rgba8();
    for pixel in pixels.pixels_mut() {
        pixel.0.swap(0, 2);
    }
    Some(Arc::new(RenderImage::new([Frame::new(pixels)])))
}

/// Renders the sanitized reader nodes in `palette`, which is the light palette
/// when the reader shows the email on light paper in dark mode.
pub fn content(
    body: &Reader,
    images: &ImageCache,
    palette: Palette,
) -> (AnyElement, bool) {
    let mut renderer = ReaderView {
        images,
        palette,
        next_link: 0,
        next_button: 0,
    };
    let mut blocks = if body.nodes.is_empty() {
        vec![div().child(body.text.clone()).into_any_element()]
    } else {
        renderer.flow(&body.nodes, InlineStyle::default(), false)
    };
    blocks.extend(renderer.flow(&body.images, InlineStyle::default(), false));
    (
        div()
            .flex()
            .flex_col()
            .text_size(px(MAIL_BODY_SIZE))
            .line_height(relative(1.65))
            .text_color(rgb(palette.body_ink))
            .gap(px(13.))
            .children(blocks)
            .into_any_element(),
        !body.nodes.is_empty(),
    )
}

#[derive(Clone, Copy, Default)]
struct InlineStyle<'a> {
    bold: bool,
    italic: bool,
    href: Option<&'a str>,
}

#[derive(Default)]
struct Line {
    text: String,
    styles: Vec<(Range<usize>, HighlightStyle)>,
    links: Vec<(Range<usize>, String)>,
}

impl Line {
    fn append(&mut self, text: &str, style: InlineStyle<'_>, pre: bool, link: u32) {
        let start = self.text.len();
        if pre {
            self.text.push_str(text);
        } else {
            for c in text.chars() {
                if matches!(c, ' ' | '\t' | '\n' | '\r' | '\u{c}') {
                    if !self.text.is_empty() && !self.text.ends_with(' ') {
                        self.text.push(' ');
                    }
                } else {
                    self.text.push(c);
                }
            }
        }
        let end = self.text.len();
        if end == start {
            return;
        }
        let href = style.href.and_then(browser_url);
        if let Some(url) = &href {
            if let Some((range, existing)) = self.links.last_mut()
                && range.end == start
                && existing == url.as_str()
            {
                range.end = end;
            } else {
                self.links.push((start..end, url.to_string()));
            }
        }
        if style.bold || style.italic || href.is_some() {
            self.styles.push((
                start..end,
                HighlightStyle {
                    font_weight: style.bold.then_some(FontWeight::BOLD),
                    font_style: style.italic.then_some(FontStyle::Italic),
                    color: href.as_ref().map(|_| rgb(link).into()),
                    underline: href.map(|_| UnderlineStyle {
                        thickness: px(1.),
                        ..Default::default()
                    }),
                    ..Default::default()
                },
            ));
        }
    }
}

struct ReaderView<'a> {
    images: &'a ImageCache,
    palette: Palette,
    next_link: usize,
    next_button: usize,
}

fn plain_text(nodes: &[Node], out: &mut String) {
    for node in nodes {
        match node {
            Node::Text { text } => out.push_str(text),
            Node::Element { children, .. } => plain_text(children, out),
            Node::Image { .. } => {}
        }
    }
}

/// A block whose only content is one short bold link is a sender's call to
/// action, such as "Review payment"; it reads as a button, not inline text.
fn call_to_action(children: &[Node]) -> Option<(String, String)> {
    let mut content = children
        .iter()
        .filter(|node| !matches!(node, Node::Text { text } if text.trim().is_empty()));
    let (
        Some(Node::Element {
            tag,
            children,
            href: Some(href),
            bold,
            ..
        }),
        None,
    ) = (content.next(), content.next())
    else {
        return None;
    };
    let strong = *bold
        || children.iter().any(|child| {
            matches!(child, Node::Element { tag, bold, .. } if *bold || matches!(tag.as_str(), "b" | "strong"))
        });
    let url = browser_url(href)?;
    let mut label = String::new();
    plain_text(children, &mut label);
    let label = label.split_whitespace().collect::<Vec<_>>().join(" ");
    (tag == "a" && strong && !label.is_empty() && label.chars().count() <= 40)
        .then(|| (label, url.to_string()))
}

impl ReaderView<'_> {
    fn finish_line(&mut self, output: &mut Vec<AnyElement>, line: &mut Line) {
        let Line {
            text,
            styles,
            links,
        } = std::mem::take(line);
        if text.is_empty() {
            return;
        }
        let styled = StyledText::new(text).with_highlights(styles);
        if links.is_empty() {
            output.push(div().child(styled).into_any_element());
        } else {
            let (ranges, destinations): (Vec<_>, Vec<_>) = links.into_iter().unzip();
            let id = self.next_link;
            self.next_link += 1;
            output.push(
                div()
                    .child(
                        InteractiveText::new(("reader-link", id), styled)
                            .on_click(ranges, move |index, _, cx| {
                                cx.open_url(&destinations[index])
                            }),
                    )
                    .into_any_element(),
            );
        }
    }

    fn flow(&mut self, nodes: &[Node], style: InlineStyle<'_>, pre: bool) -> Vec<AnyElement> {
        let mut output = Vec::new();
        let mut line = Line::default();
        self.visit(nodes, style, pre, &mut output, &mut line);
        self.finish_line(&mut output, &mut line);
        output
    }

    fn visit(
        &mut self,
        nodes: &[Node],
        style: InlineStyle<'_>,
        pre: bool,
        output: &mut Vec<AnyElement>,
        line: &mut Line,
    ) {
        for node in nodes {
            match node {
                Node::Text { text } => line.append(text, style, pre, self.palette.link),
                Node::Image { tiny: true, .. } => {}
                Node::Image {
                    source,
                    alt,
                    width,
                    height,
                    ..
                } => {
                    self.finish_line(output, line);
                    if let Some(image) = source.as_ref().and_then(|url| self.images.get(url)) {
                        let natural = image.size(0);
                        let natural_width = u32::from(natural.width) as f32;
                        let ratio = natural_width / u32::from(natural.height) as f32;
                        let width = width
                            .or_else(|| height.map(|height| height * ratio))
                            .unwrap_or(natural_width)
                            .min(620.);
                        let height = (width / ratio).min(500.);
                        output.push(
                            img(image.clone())
                                .w(px(width))
                                .max_w_full()
                                .h(px(height))
                                .object_fit(ObjectFit::Contain)
                                .into_any_element(),
                        );
                    } else if source.is_none() && !alt.is_empty() {
                        output.push(
                            div()
                                .text_color(rgb(self.palette.muted))
                                .child(alt.clone())
                                .into_any_element(),
                        );
                    }
                }
                Node::Element {
                    tag,
                    children,
                    href,
                    bold,
                    italic,
                } => {
                    let style = InlineStyle {
                        bold: style.bold || *bold || matches!(tag.as_str(), "b" | "strong"),
                        italic: style.italic || *italic || matches!(tag.as_str(), "i" | "em"),
                        href: if tag == "a" {
                            href.as_deref()
                        } else {
                            style.href
                        },
                    };
                    let block =
                        match tag.as_str() {
                            "br" => {
                                if line.text.is_empty() {
                                    output.push(div().h(px(13.)).into_any_element());
                                }
                                self.finish_line(output, line);
                                continue;
                            }
                            "hr" => div().h(px(1.)).bg(rgb(self.palette.rule)),
                            "h1" | "h2" | "h3" | "h4" | "h5" | "h6" => div()
                                .text_size(px(match tag.as_str() {
                                    "h1" => 22.,
                                    "h2" => 19.,
                                    "h3" => 17.,
                                    _ => MAIL_BODY_SIZE,
                                }))
                                .line_height(relative(1.3))
                                .text_color(rgb(self.palette.ink))
                                .font_weight(FontWeight::SEMIBOLD)
                                .children(self.flow(children, style, pre)),
                            "p" | "div" | "center" | "caption"
                                if let Some((label, url)) = call_to_action(children) =>
                            {
                                let id = self.next_button;
                                self.next_button += 1;
                                div()
                                    .flex()
                                    .when(tag == "center", |row| row.justify_center())
                                    .child(
                                        div()
                                            .id(("reader-button", id))
                                            .px_4()
                                            .py_2()
                                            .rounded(px(theme::CONTROL_RADIUS))
                                            .bg(rgb(self.palette.accent))
                                            .text_color(rgb(self.palette.primary_ink))
                                            .font_weight(FontWeight::SEMIBOLD)
                                            .line_height(relative(1.3))
                                            .cursor_pointer()
                                            .hover(|button| button.opacity(0.9))
                                            .child(label)
                                            .on_click(move |_, _, cx| cx.open_url(&url)),
                                    )
                            }
                            "p" | "div" | "center" | "li" | "caption" => {
                                div().children(self.flow(children, style, pre))
                            }
                            "blockquote" => div()
                                .border_l_2()
                                .border_color(rgb(theme::mix(
                                    self.palette.accent,
                                    self.palette.rule,
                                    0.45,
                                )))
                                .pl(px(14.))
                                .text_color(rgb(self.palette.muted))
                                .children(self.flow(children, style, pre)),
                            "pre" => div()
                                .bg(rgb(self.palette.soft))
                                .rounded(px(theme::CARD_RADIUS))
                                .px_3()
                                .py_2()
                                .text_size(px(13.))
                                .font_family(theme::META_FONT)
                                .children(self.flow(children, style, true)),
                            "ul" | "ol" => {
                                let mut index = 0;
                                div().flex().flex_col().gap_2().children(
                                    children.iter().filter_map(|node| match node {
                                        Node::Element {
                                            tag: item,
                                            children,
                                            ..
                                        } if item == "li" => {
                                            index += 1;
                                            Some(
                                                div()
                                                    .flex()
                                                    .gap_2()
                                                    .child(if tag == "ol" {
                                                        format!("{index}.")
                                                    } else {
                                                        "•".into()
                                                    })
                                                    .child(
                                                        div().min_w_0().children(
                                                            self.flow(children, style, pre),
                                                        ),
                                                    ),
                                            )
                                        }
                                        _ => None,
                                    }),
                                )
                            }
                            "table" => div()
                                .border_1()
                                .border_color(rgb(self.palette.rule))
                                .rounded(px(theme::CARD_RADIUS))
                                .overflow_hidden()
                                .children(self.flow(children, style, pre)),
                            "thead" | "tbody" | "tfoot" => {
                                div().children(self.flow(children, style, pre))
                            }
                            "tr" => div()
                                .flex()
                                .border_b_1()
                                .border_color(rgb(self.palette.rule))
                                .children(children.iter().filter_map(|node| {
                                    match node {
                                        Node::Element { tag, children, .. }
                                            if matches!(tag.as_str(), "td" | "th") =>
                                        {
                                            Some(
                                                div()
                                                    .flex_1()
                                                    .min_w_0()
                                                    .px_3()
                                                    .py_2()
                                                    .when(tag == "th", |cell| {
                                                        cell.bg(rgb(self.palette.soft))
                                                            .font_weight(FontWeight::SEMIBOLD)
                                                    })
                                                    .children(self.flow(children, style, pre)),
                                            )
                                        }
                                        _ => None,
                                    }
                                })),
                            _ => {
                                self.visit(children, style, pre, output, line);
                                continue;
                            }
                        };
                    self.finish_line(output, line);
                    output.push(block.into_any_element());
                }
            }
        }
    }
}
