//! Character renders for Discord posts. Blizzard's full-body render is a 1600×1200 PNG with the
//! character small in the middle; in Discord's 80px corner picture that's a figure 30px tall.
//! Cropped to the character it fills the corner.

use std::io::Cursor;

/// Where Blizzard serves renders. Only renders from here are fetched, so a document can't make
/// the server download from anywhere else.
pub const HOST: &str = "https://render.worldofwarcraft.com";

/// The largest render zesquad downloads, in bytes; a real one is about 200 KB.
pub const MAX_BYTES: usize = 4 * 1024 * 1024;

/// The path of a render URL on Blizzard's render host, or nothing for any other URL.
#[must_use]
pub fn path(url: &str) -> Option<&str> {
    let path = url.strip_prefix(HOST)?;
    let ok = path.starts_with('/')
        && !path.contains("..")
        && path
            .bytes()
            .all(|c| c.is_ascii_alphanumeric() || b"/-_.".contains(&c));
    ok.then_some(path)
}

/// The render cut down to the box around everything not fully transparent, with a small
/// margin, as a PNG. Nothing when it isn't a PNG with transparency, or is empty.
#[must_use]
pub fn crop(png_bytes: &[u8]) -> Option<Vec<u8>> {
    let mut decoder = png::Decoder::new(Cursor::new(png_bytes));
    decoder.set_transformations(png::Transformations::normalize_to_color8());
    let mut reader = decoder.read_info().ok()?;
    let mut buf = vec![0; reader.output_buffer_size()?];
    let frame = reader.next_frame(&mut buf).ok()?;
    if frame.color_type != png::ColorType::Rgba {
        return None;
    }
    let (width, height) = (to_usize(frame.width), to_usize(frame.height));
    let pixels = &buf[..frame.buffer_size()];
    let alpha = |x: usize, y: usize| pixels[(y * width + x) * 4 + 3];

    let (mut left, mut top, mut right, mut bottom) = (width, height, 0, 0);
    for y in 0..height {
        for x in 0..width {
            if alpha(x, y) > 0 {
                left = left.min(x);
                right = right.max(x + 1);
                top = top.min(y);
                bottom = bottom.max(y + 1);
            }
        }
    }
    if left >= right {
        return None;
    }
    let margin = (right - left).max(bottom - top) / 25;
    let (left, top) = (left.saturating_sub(margin), top.saturating_sub(margin));
    let (right, bottom) = ((right + margin).min(width), (bottom + margin).min(height));

    let mut cropped = Vec::with_capacity((right - left) * (bottom - top) * 4);
    for y in top..bottom {
        cropped.extend_from_slice(&pixels[(y * width + left) * 4..(y * width + right) * 4]);
    }
    let mut out = Vec::new();
    let mut encoder = png::Encoder::new(
        &mut out,
        u32::try_from(right - left).ok()?,
        u32::try_from(bottom - top).ok()?,
    );
    encoder.set_color(png::ColorType::Rgba);
    encoder.set_depth(png::BitDepth::Eight);
    let mut writer = encoder.write_header().ok()?;
    writer.write_image_data(&cropped).ok()?;
    writer.finish().ok()?;
    Some(out)
}

fn to_usize(n: u32) -> usize {
    usize::try_from(n).unwrap_or(usize::MAX)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fixture() -> Vec<u8> {
        std::fs::read(format!(
            "{}/fixtures/render.png",
            env!("CARGO_MANIFEST_DIR")
        ))
        .unwrap()
    }

    fn size(png_bytes: &[u8]) -> (u32, u32) {
        let info = png::Decoder::new(Cursor::new(png_bytes))
            .read_info()
            .unwrap()
            .info()
            .clone();
        (info.width, info.height)
    }

    #[test]
    fn crops_to_the_character() {
        // A 160×120 picture with a 30×55 figure; the margin is 55/25 = 2 on each side.
        let png = fixture();
        assert_eq!(size(&png), (160, 120));
        assert_eq!(size(&crop(&png).unwrap()), (34, 59));
    }

    #[test]
    fn leaves_what_it_cant_crop() {
        assert_eq!(crop(b"not a png"), None);
        assert_eq!(crop(&[]), None);
        let mut empty = Vec::new();
        let mut encoder = png::Encoder::new(&mut empty, 4, 4);
        encoder.set_color(png::ColorType::Rgba);
        encoder.set_depth(png::BitDepth::Eight);
        let mut writer = encoder.write_header().unwrap();
        writer.write_image_data(&[0; 64]).unwrap();
        writer.finish().unwrap();
        assert_eq!(crop(&empty), None, "fully transparent");
    }

    #[test]
    fn only_blizzards_renders() {
        assert_eq!(
            path("https://render.worldofwarcraft.com/forever-eu/character/78/1-main-raw.png"),
            Some("/forever-eu/character/78/1-main-raw.png")
        );
        for url in [
            "http://render.worldofwarcraft.com/a.png",
            "https://render.worldofwarcraft.com.evil.example/a.png",
            "https://render.worldofwarcraft.com@evil.example/a.png",
            "https://render.worldofwarcraft.com/../a.png",
            "https://render.worldofwarcraft.com/a.png?x=1",
            "https://evil.example/forever-eu/character/1-main-raw.png",
        ] {
            assert_eq!(path(url), None, "{url}");
        }
    }
}
