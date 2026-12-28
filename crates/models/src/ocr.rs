//! Reading a picture of a page with OXR (SoMarkAI/OXR-1.0, int8 ONNX export).
//!
//! A layout model finds the blocks of the page, then a small vision model reads each one, so every
//! piece of text comes with the rectangle it was read from.

use anyhow::{bail, Context};
use image::imageops::{self, FilterType};
use image::{Rgb, RgbImage};
use ort::session::builder::AutoDevicePolicy;
use ort::session::Session;
use ort::value::{DynValue, Tensor};
use rustyrag_core::{Area, Found, Picture, Reader};
use std::path::Path;
use tokenizers::{DecodeOptions, EncodeOptions, Tokenizer};

/// The square the layout model looks at.
const SQUARE: u32 = 960;
const BLOCKS: usize = 300;
const CLASSES: usize = 12;
const WORDS: usize = 3;
const PICTURE: usize = 6;
const TABLE: usize = 8;
const FORMULA: usize = 2;
const CHEMISTRY: usize = 11;
const SURE: f32 = 0.5;
const SAME: f32 = 0.6;

const PATCH: u32 = 16;
/// The side of the square of dots that becomes one token.
const TOKEN: u32 = 32;
const MIN_PIXELS: f64 = 200_704.0;
const MAX_PIXELS: f64 = 921_600.0;

const LAYERS: usize = 28;
const HEADS: usize = 8;
const HEAD: usize = 128;
const HIDDEN: usize = 1024;
const VOCABULARY: usize = 151_936;
const ENDS: [i64; 2] = [151_643, 151_645];
/// Most tokens read from one block.
const MOST: usize = 8192;

const TEXT: &str = "Recognize the content of the image.";
const AS_TABLE: &str = "Recognize the table of the image into html format.";
const AS_FORMULA: &str = "Recognize the formula of the image into KaTex format.";

pub(crate) struct Oxr {
    layout: Session,
    vision: Session,
    head: Session,
    embedding: Session,
    decoder: Session,
    tokenizer: Tokenizer,
}

pub(crate) fn load(folder: &Path) -> anyhow::Result<Box<dyn Reader>> {
    let env = ort::init().with_telemetry(false).build()?;
    // the CPU, as for the search models: the same answers on every computer
    let session = |name: &str| -> anyhow::Result<Session> {
        Session::builder(&env)?
            .with_auto_device(AutoDevicePolicy::PreferCPU)
            .map_err(|e| anyhow::anyhow!("setting up {name}: {e}"))?
            .commit_from_file(folder.join(name))
            .with_context(|| format!("loading {name}"))
    };
    Ok(Box::new(Oxr {
        layout: session("layout.onnx")?,
        vision: session("vision_encoder.onnx")?,
        head: session("visual_head.onnx")?,
        embedding: session("embedding.onnx")?,
        decoder: session("decoder.onnx")?,
        tokenizer: tokenizers::from_file(folder.join("tokenizer.json"))
            .map_err(|e| anyhow::anyhow!("reading tokenizer.json: {e}"))?,
    }))
}

impl Reader for Oxr {
    fn read(
        &mut self,
        page: &Picture,
        go_on: &mut dyn FnMut() -> bool,
    ) -> anyhow::Result<Vec<Found>> {
        let picture = RgbImage::from_raw(page.width, page.height, page.rgb.clone())
            .context("the picture of the page is cut short")?;
        let (w, h) = (page.width as f32, page.height as f32);
        let blocks = self.blocks(&picture)?;
        let mut found = self.read_blocks(&picture, order(blocks), go_on)?;
        if found.is_empty() {
            // nothing told apart, or all of it taken for a picture: read the page as one
            let whole = Block {
                class: WORDS,
                score: 1.0,
                edges: [0.0, 0.0, w, h],
            };
            found = self.read_blocks(&picture, vec![whole], go_on)?;
        }
        Ok(found)
    }
}

impl Oxr {
    fn read_blocks(
        &mut self,
        picture: &RgbImage,
        blocks: Vec<Block>,
        go_on: &mut dyn FnMut() -> bool,
    ) -> anyhow::Result<Vec<Found>> {
        let (w, h) = (picture.width() as f32, picture.height() as f32);
        let mut found = Vec::new();
        for block in blocks {
            anyhow::ensure!(go_on(), "stopped");
            let prompt = match block.class {
                PICTURE | CHEMISTRY => continue,
                TABLE => AS_TABLE,
                FORMULA => AS_FORMULA,
                _ => TEXT,
            };
            // a few dots around, so that no letter is cut
            let [x0, y0, x1, y1] = block.edges;
            let left = (x0 - 4.0).max(0.0) as u32;
            let top = (y0 - 4.0).max(0.0) as u32;
            let right = ((x1 + 4.0).min(w)) as u32;
            let bottom = ((y1 + 4.0).min(h)) as u32;
            if right < left + 4 || bottom < top + 4 {
                continue;
            }
            let crop = imageops::crop_imm(picture, left, top, right - left, bottom - top);
            let mut text = self.recognize(&crop.to_image(), prompt, go_on)?;
            if block.class == TABLE {
                text = rows(&text);
            }
            let text = carons(text.trim());
            if !text.is_empty() {
                found.push(Found {
                    area: Area {
                        x0: x0 / w,
                        y0: y0 / h,
                        x1: x1 / w,
                        y1: y1 / h,
                    },
                    text,
                });
            }
        }
        Ok(found)
    }
}

/// A block of the page in dots of the picture: left, top, right, bottom.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Block {
    class: usize,
    score: f32,
    edges: [f32; 4],
}

impl Oxr {
    fn blocks(&mut self, picture: &RgbImage) -> anyhow::Result<Vec<Block>> {
        let (w, h) = picture.dimensions();
        let scale = SQUARE as f32 / w.max(h) as f32;
        let (sw, sh) = (
            ((w as f32 * scale) as u32).clamp(1, SQUARE),
            ((h as f32 * scale) as u32).clamp(1, SQUARE),
        );
        let small = imageops::resize(picture, sw, sh, FilterType::Lanczos3);
        let (left, top) = ((SQUARE - sw) / 2, (SQUARE - sh) / 2);
        let mut square = RgbImage::from_pixel(SQUARE, SQUARE, Rgb([114; 3]));
        imageops::replace(&mut square, &small, left.into(), top.into());
        let side = SQUARE as usize;
        let mut input = vec![0f32; 3 * side * side];
        for (i, dot) in square.pixels().enumerate() {
            for c in 0..3 {
                input[c * side * side + i] = f32::from(dot[c]) / 255.0;
            }
        }
        let outputs = self.layout.run(ort::inputs![
            "page_image" => Tensor::from_array(([1usize, 3, side, side], input))?
        ])?;
        let (_, logits) = outputs["class_logits"].try_extract_tensor::<f32>()?;
        let (_, boxes) = outputs["boxes"].try_extract_tensor::<f32>()?;
        anyhow::ensure!(
            logits.len() == BLOCKS * CLASSES && boxes.len() == BLOCKS * 4,
            "the layout model answered in another shape"
        );
        let mut all = Vec::new();
        let (scores, boxes) = (logits.as_chunks::<CLASSES>().0, boxes.as_chunks::<4>().0);
        for (scores, b) in scores.iter().zip(boxes) {
            for (class, &logit) in scores.iter().enumerate() {
                let score = 1.0 / (1.0 + (-logit).exp());
                if score < SURE {
                    continue;
                }
                let at = |centre: f32, size: f32, side: f32, pad: u32, most: u32| {
                    ((centre + side * size / 2.0) * SQUARE as f32 - pad as f32)
                        .clamp(0.0, most as f32 * scale)
                        / scale
                };
                let edges = [
                    at(b[0], b[2], -1.0, left, w),
                    at(b[1], b[3], -1.0, top, h),
                    at(b[0], b[2], 1.0, left, w),
                    at(b[1], b[3], 1.0, top, h),
                ];
                all.push(Block {
                    class,
                    score,
                    edges,
                });
            }
        }
        Ok(without_doubles(all))
    }

    fn recognize(
        &mut self,
        crop: &RgbImage,
        prompt: &str,
        go_on: &mut dyn FnMut() -> bool,
    ) -> anyhow::Result<String> {
        let picture = {
            let (patches, grid) = patches(crop);
            let count = grid[0] as usize * grid[1] as usize;
            let seen = self.vision.run(ort::inputs![
                "patch_pixels" => Tensor::from_array(([count, 768], patches))?,
                "grid_hw" => Tensor::from_array(([2usize], grid.to_vec()))?,
            ])?;
            let tokens = self.head.run(ort::inputs![
                "patch_features" => &seen["patch_features"]
            ])?;
            let (_, picture) = tokens["image_tokens"].try_extract_tensor::<f32>()?;
            picture.to_vec()
        };

        let before = self.ids("<|im_start|>user\n")?;
        let after = self.ids(&format!("{prompt}<|im_end|>\n<|im_start|>assistant\n"))?;
        let ids: Vec<i64> = before.iter().chain(&after).copied().collect();
        let (mut embeds, markers) = self.embed(&ids)?;
        let at = before.len() * HIDDEN;
        let mut image = markers[..HIDDEN].to_vec();
        image.extend_from_slice(&picture);
        image.extend_from_slice(&markers[HIDDEN..]);
        embeds.splice(at..at, image);

        let mut past: Vec<(String, DynValue)> = Vec::with_capacity(LAYERS * 2);
        for layer in 0..LAYERS {
            for half in ["key", "value"] {
                let empty = Tensor::from_array(([1usize, HEADS, 0, HEAD], Vec::<f32>::new()))?;
                past.push((format!("kv.{layer}.{half}"), empty.into_dyn()));
            }
        }

        let mut written: Vec<u32> = Vec::new();
        let mut length = 0;
        while written.len() < MOST {
            anyhow::ensure!(go_on(), "stopped");
            let new = embeds.len() / HIDDEN;
            length += new;
            let mut inputs: Vec<(std::borrow::Cow<str>, ort::session::SessionInputValue)> = vec![
                (
                    "attention_mask".into(),
                    Tensor::from_array(([1usize, length], vec![1i64; length]))?.into(),
                ),
                (
                    "token_embeds".into(),
                    Tensor::from_array(([1usize, new, HIDDEN], embeds))?.into(),
                ),
            ];
            inputs.extend(past.drain(..).map(|(n, v)| (n.into(), v.into())));
            let mut outputs = self.decoder.run(inputs)?;
            let next = {
                let (_, logits) = outputs["logits"].try_extract_tensor::<f32>()?;
                anyhow::ensure!(
                    logits.len() >= VOCABULARY,
                    "the model answered in another shape"
                );
                let last = &logits[logits.len() - VOCABULARY..];
                let mut best = 0;
                for (i, v) in last.iter().enumerate() {
                    if *v > last[best] {
                        best = i;
                    }
                }
                best
            };
            if ENDS.contains(&(next as i64)) {
                break;
            }
            written.push(next as u32);
            if going_round(&written) {
                break;
            }
            for layer in 0..LAYERS {
                for half in ["key", "value"] {
                    let Some(value) = outputs.remove(format!("kv_out.{layer}.{half}")) else {
                        bail!("the model answered without its memory");
                    };
                    past.push((format!("kv.{layer}.{half}"), value));
                }
            }
            drop(outputs);
            embeds = self.embed(&[next as i64])?.0;
        }
        self.tokenizer
            .decode(&written, &DecodeOptions::default())
            .map_err(|e| anyhow::anyhow!("decoding: {e}"))
    }

    fn ids(&self, text: &str) -> anyhow::Result<Vec<i64>> {
        let mut options = EncodeOptions::default().without_truncation();
        options.add_special_tokens = false;
        let found = self
            .tokenizer
            .encode(text, &options)
            .wait()
            .map_err(|e| anyhow::anyhow!("tokenizing: {e}"))?;
        let first = found.first().context("the tokenizer gave nothing")?;
        Ok(first.ids().iter().map(|&i| i.into()).collect())
    }

    /// The vectors of the tokens, and those of the two markers around a picture.
    fn embed(&mut self, ids: &[i64]) -> anyhow::Result<(Vec<f32>, Vec<f32>)> {
        let outputs = self.embedding.run(ort::inputs![
            "token_ids" => Tensor::from_array(([1usize, ids.len()], ids.to_vec()))?
        ])?;
        let (_, tokens) = outputs["token_embeds"].try_extract_tensor::<f32>()?;
        let (_, markers) = outputs["image_markers"].try_extract_tensor::<f32>()?;
        anyhow::ensure!(
            markers.len() == 2 * HIDDEN,
            "the model answered in another shape"
        );
        Ok((tokens.to_vec(), markers.to_vec()))
    }
}

/// Height and width the model takes: whole tokens, and neither too small nor too big.
fn size(height: u32, width: u32) -> (u32, u32) {
    let factor = f64::from(TOKEN);
    let (mut h, mut w) = (f64::from(height.max(1)), f64::from(width.max(1)));
    if h.min(w) < factor {
        if h < w {
            (h, w) = (factor, factor / h * w);
        } else {
            (h, w) = (factor / w * h, factor);
        }
    } else if h.max(w) / h.min(w) > 200.0 {
        if h > w {
            h = 200.0 * w;
        } else {
            w = 200.0 * h;
        }
    }
    let whole = |v: f64, round: fn(f64) -> f64| (round(v / factor) * factor).max(factor);
    let mut sized = (whole(h, f64::round), whole(w, f64::round));
    if sized.0 * sized.1 > MAX_PIXELS {
        let beta = (h * w / MAX_PIXELS).sqrt();
        sized = (whole(h / beta, f64::floor), whole(w / beta, f64::floor));
    } else if sized.0 * sized.1 < MIN_PIXELS {
        let beta = (MIN_PIXELS / (h * w)).sqrt();
        sized = (whole(h * beta, f64::ceil), whole(w * beta, f64::ceil));
    }
    (sized.0 as u32, sized.1 as u32)
}

/// The picture as rows of 16 by 16 patches, four of one token next to each other, and the number
/// of patches down and across.
fn patches(picture: &RgbImage) -> (Vec<f32>, [i64; 2]) {
    let (h, w) = size(picture.height(), picture.width());
    let sized = imageops::resize(picture, w, h, FilterType::Triangle);
    let (down, across) = (h / PATCH, w / PATCH);
    let mut out = Vec::with_capacity((down * across * PATCH * PATCH * 3) as usize);
    for block_y in 0..down / 2 {
        for block_x in 0..across / 2 {
            for inner in 0..4 {
                let (x, y) = (block_x * 2 + inner % 2, block_y * 2 + inner / 2);
                for c in 0..3 {
                    for dy in 0..PATCH {
                        for dx in 0..PATCH {
                            let v = sized.get_pixel(x * PATCH + dx, y * PATCH + dy)[c];
                            out.push(f32::from(v) / 127.5 - 1.0);
                        }
                    }
                }
            }
        }
    }
    (out, [down.into(), across.into()])
}

fn area([x0, y0, x1, y1]: [f32; 4]) -> f32 {
    (x1 - x0).max(0.0) * (y1 - y0).max(0.0)
}

fn shared(a: [f32; 4], b: [f32; 4]) -> f32 {
    area([
        a[0].max(b[0]),
        a[1].max(b[1]),
        a[2].min(b[2]),
        a[3].min(b[3]),
    ])
}

/// Keeps the surest of blocks that cover the same place, so that no text is read twice.
fn without_doubles(mut blocks: Vec<Block>) -> Vec<Block> {
    blocks.sort_by(|a, b| b.score.total_cmp(&a.score));
    let mut kept: Vec<Block> = Vec::new();
    for b in blocks {
        let double = kept.iter().any(|k| {
            let both = shared(k.edges, b.edges);
            let either = area(k.edges) + area(b.edges) - both;
            both > SAME * either || both > 0.9 * area(b.edges)
        });
        if !double && area(b.edges) > 0.0 {
            kept.push(b);
        }
    }
    kept
}

/// The order a person reads in: columns one after the other, else from the top down.
fn order(blocks: Vec<Block>) -> Vec<Block> {
    if blocks.len() < 2 {
        return blocks;
    }
    // columns first; then the widest empty band across
    for axis in [0, 1] {
        let mut sorted = blocks.clone();
        sorted.sort_by(|a, b| a.edges[axis].total_cmp(&b.edges[axis]));
        let mut end = sorted[0].edges[axis + 2];
        let mut cut: Option<(f32, usize)> = None;
        for (i, b) in sorted.iter().enumerate().skip(1) {
            let gap = b.edges[axis] - end;
            if gap > 0.0 && cut.is_none_or(|c| gap > c.0) {
                cut = Some((gap, i));
            }
            end = end.max(b.edges[axis + 2]);
        }
        if let Some((_, i)) = cut {
            let rest = sorted.split_off(i);
            let mut out = order(sorted);
            out.extend(order(rest));
            return out;
        }
    }
    let mut sorted = blocks;
    sorted.sort_by(|a, b| {
        (a.edges[1], a.edges[0])
            .partial_cmp(&(b.edges[1], b.edges[0]))
            .unwrap_or(std::cmp::Ordering::Equal)
    });
    sorted
}

/// Whether the model has started to repeat itself without end.
fn going_round(written: &[u32]) -> bool {
    (1..=40).any(|period| {
        let span = (period * 6).max(30);
        written.len() >= span && {
            let tail = &written[written.len() - span..];
            tail.iter().zip(&tail[period..]).all(|(a, b)| a == b)
        }
    })
}

/// The model often writes the Slovak and Czech soft letters as a letter and an apostrophe, which
/// splits the word for search. Only text that is plainly Slovak or Czech is mended.
fn carons(text: &str) -> String {
    if !text.contains(['č', 'š', 'ž', 'ň', 'ř', 'ě', 'ů', 'Č', 'Š', 'Ž']) {
        return text.to_string();
    }
    let mut out = String::with_capacity(text.len());
    for c in text.chars() {
        let soft = match (out.chars().last(), c) {
            (Some('l'), '\'' | '’') => Some('ľ'),
            (Some('L'), '\'' | '’') => Some('Ľ'),
            (Some('d'), '\'' | '’') => Some('ď'),
            (Some('t'), '\'' | '’') => Some('ť'),
            _ => None,
        };
        match soft {
            Some(soft) => {
                out.pop();
                out.push(soft);
            }
            None => out.push(c),
        }
    }
    out
}

/// An HTML table as plain lines, one row each, cells set apart by semicolons. Text that is not a
/// table comes back as it is.
fn rows(html: &str) -> String {
    let mut out = String::new();
    let mut rest = html;
    let mut cells = 0;
    while let Some(open) = rest.find('<') {
        out.push_str(&rest[..open]);
        // a "<" in the text itself: no tag starts like that
        if !rest[open + 1..].starts_with(|c: char| c == '/' || c.is_ascii_alphabetic()) {
            out.push('<');
            rest = &rest[open + 1..];
            continue;
        }
        let Some(close) = rest[open..].find('>') else {
            rest = &rest[open..];
            break;
        };
        let tag = &rest[open + 1..open + close];
        let name = tag
            .trim_start_matches('/')
            .split(|c: char| !c.is_ascii_alphanumeric())
            .next()
            .unwrap_or_default()
            .to_ascii_lowercase();
        let closing = tag.starts_with('/');
        match name.as_str() {
            "td" | "th" if !closing => {
                if cells > 0 {
                    out.push_str("; ");
                }
                cells += 1;
            }
            "tr" if closing => {
                out.push('\n');
                cells = 0;
            }
            "br" => out.push(' '),
            "table" | "tbody" | "thead" | "tfoot" | "tr" | "td" | "th" | "b" | "i" | "sup"
            | "sub" => {}
            // not a tag of a table: a "<" in the text itself
            _ => out.push_str(&rest[open..open + close + 1]),
        }
        rest = &rest[open + close + 1..];
    }
    out.push_str(rest);
    out.replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&amp;", "&")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn block(x0: f32, y0: f32, x1: f32, y1: f32, score: f32) -> Block {
        Block {
            class: 3,
            score,
            edges: [x0, y0, x1, y1],
        }
    }

    #[test]
    fn sizes_are_whole_tokens_within_bounds() {
        for (h, w) in [(1, 1), (20, 900), (3000, 2000), (448, 448), (50, 9000)] {
            let (h, w) = size(h, w);
            assert!(h % TOKEN == 0 && w % TOKEN == 0 && h > 0 && w > 0);
        }
        assert_eq!(size(480, 640), (480, 640));
        let big = size(3000, 2000);
        assert!(f64::from(big.0 * big.1) <= MAX_PIXELS);
    }

    #[test]
    fn a_title_then_two_columns() {
        let title = block(0.0, 0.0, 100.0, 10.0, 0.9);
        let left = [
            block(0.0, 20.0, 45.0, 40.0, 0.9),
            block(0.0, 45.0, 45.0, 60.0, 0.9),
        ];
        let right = [
            block(55.0, 20.0, 100.0, 50.0, 0.9),
            block(55.0, 55.0, 100.0, 60.0, 0.9),
        ];
        let read = order(vec![right[1], left[1], right[0], title, left[0]]);
        assert_eq!(read, [title, left[0], left[1], right[0], right[1]]);
    }

    #[test]
    fn doubles_go_and_tables_become_lines() {
        let one = block(0.0, 0.0, 100.0, 10.0, 0.9);
        let same = block(1.0, 0.0, 100.0, 10.0, 0.6);
        assert_eq!(without_doubles(vec![same, one]), [one]);
        let html = "<table><tr><th>Položka</th><th>Suma</th></tr>\
                    <tr><td colspan=\"1\">Nájom &amp; voda</td><td>a < b</td></tr></table>";
        assert_eq!(rows(html), "Položka; Suma\nNájom & voda; a < b\n");
        assert_eq!(
            carons("Vrátil d'atl'ov a L'ubošov kľúč"),
            "Vrátil ďatľov a Ľubošov kľúč"
        );
        assert_eq!(carons("l'été"), "l'été");
        assert_eq!(carons("prenajímatel’ovi č. 2"), "prenajímateľovi č. 2");
        assert!(going_round(&[7; 30]) && !going_round(&(0..99).collect::<Vec<_>>()));
    }
}
