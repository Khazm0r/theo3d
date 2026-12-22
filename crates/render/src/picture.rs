//! Reads a picture from outside, such as a concept or a screenshot, for a
//! comparison. Models and textures never use this path.
use crate::Error;
use std::io::Cursor;

/// Longest side and pixel count of a picture that Theo reads.
pub const MAX_PICTURE_SIDE: u32 = 16_384;
pub const MAX_PICTURE_PIXELS: u64 = 64_000_000;

/// Eight-bit sRGB without transparency, rows from the top.
#[derive(Clone, Debug, PartialEq)]
pub struct Picture {
    pub size: [u32; 2],
    pub rgb: Vec<u8>,
}

fn bad(why: impl std::fmt::Display) -> Error {
    Error::invalid("picture", why.to_string())
}

fn limit(size: [u32; 2]) -> Result<[u32; 2], Error> {
    let area = u64::from(size[0]) * u64::from(size[1]);
    if area == 0 || size[0].max(size[1]) > MAX_PICTURE_SIDE || area > MAX_PICTURE_PIXELS {
        return Err(bad("expected at most 16384 pixels per side and 64 million"));
    }
    Ok(size)
}

impl Picture {
    /// PNG, JPEG or WebP, recognised by content and not by file name.
    pub fn read(bytes: &[u8]) -> Result<Self, Error> {
        if bytes.starts_with(b"\x89PNG\r\n\x1a\n") {
            png(bytes)
        } else if bytes.starts_with(&[0xff, 0xd8, 0xff]) {
            jpeg(bytes)
        } else if bytes.starts_with(b"RIFF") && bytes.get(8..12) == Some(b"WEBP") {
            webp(bytes)
        } else {
            Err(bad("expected a PNG, JPEG or WebP file"))
        }
    }

    /// Transparent areas turn to a middle grey.
    pub fn from_channels(size: [u32; 2], bytes: &[u8], channels: usize) -> Result<Self, Error> {
        limit(size)?;
        let count = size[0] as usize * size[1] as usize;
        if !(1..=4).contains(&channels) || bytes.len() != count * channels {
            return Err(bad("unexpected picture data"));
        }
        let mut rgb = Vec::with_capacity(count * 3);
        for p in bytes.chunks_exact(channels) {
            let color = if channels < 3 {
                [p[0]; 3]
            } else {
                [p[0], p[1], p[2]]
            };
            let alpha = if channels % 2 == 0 {
                p[channels - 1]
            } else {
                255
            };
            rgb.extend(color.map(|c| {
                let a = u32::from(alpha);
                ((u32::from(c) * a + 128 * (255 - a) + 127) / 255) as u8
            }));
        }
        Ok(Self { size, rgb })
    }

    /// Photos store the camera rotation beside the pixels.
    fn turned(self, orientation: u8) -> Self {
        let [w, h] = self.size.map(|n| n as usize);
        let size = if orientation > 4 { [h, w] } else { [w, h] };
        let mut rgb = Vec::with_capacity(self.rgb.len());
        for y in 0..size[1] {
            for x in 0..size[0] {
                let (u, v) = match orientation {
                    2 => (w - 1 - x, y),
                    3 => (w - 1 - x, h - 1 - y),
                    4 => (x, h - 1 - y),
                    5 => (y, x),
                    6 => (y, h - 1 - x),
                    7 => (w - 1 - y, h - 1 - x),
                    8 => (w - 1 - y, x),
                    _ => return self,
                };
                let i = 3 * (v * w + u);
                rgb.extend_from_slice(&self.rgb[i..i + 3]);
            }
        }
        Self {
            size: size.map(|n| n as u32),
            rgb,
        }
    }
}

fn png(bytes: &[u8]) -> Result<Picture, Error> {
    let mut decoder = png::Decoder::new(Cursor::new(bytes));
    decoder.set_transformations(png::Transformations::normalize_to_color8());
    let mut reader = decoder.read_info().map_err(bad)?;
    let size = limit([reader.info().width, reader.info().height])?;
    let length = reader.output_buffer_size();
    let mut data = vec![0; length.ok_or_else(|| bad("picture is too large"))?];
    let frame = reader.next_frame(&mut data).map_err(bad)?;
    data.truncate(frame.buffer_size());
    Picture::from_channels(size, &data, frame.color_type.samples())
}

fn jpeg(bytes: &[u8]) -> Result<Picture, Error> {
    use zune_jpeg::zune_core::{
        bytestream::ZCursor, colorspace::ColorSpace, options::DecoderOptions,
    };
    let options = DecoderOptions::default()
        .set_max_width(MAX_PICTURE_SIDE as usize)
        .set_max_height(MAX_PICTURE_SIDE as usize)
        .jpeg_set_out_colorspace(ColorSpace::RGB);
    let mut decoder = zune_jpeg::JpegDecoder::new_with_options(ZCursor::new(bytes), options);
    decoder.decode_headers().map_err(bad)?;
    let (w, h) = decoder.dimensions().ok_or_else(|| bad("missing size"))?;
    let size = limit([w as u32, h as u32])?;
    let turn = decoder.exif().map_or(1, |e| orientation(e).unwrap_or(1));
    let data = decoder.decode().map_err(bad)?;
    Ok(Picture::from_channels(size, &data, 3)?.turned(turn))
}

/// The orientation entry in the first directory of an EXIF block.
fn orientation(exif: &[u8]) -> Option<u8> {
    let exif = exif.strip_prefix(b"Exif\0\0").unwrap_or(exif);
    let little = exif.starts_with(b"II");
    let short = |at: usize| {
        let b: [u8; 2] = exif.get(at..at.checked_add(2)?)?.try_into().ok()?;
        Some(if little {
            u16::from_le_bytes(b)
        } else {
            u16::from_be_bytes(b)
        })
    };
    let b: [u8; 4] = exif.get(4..8)?.try_into().ok()?;
    let start = if little {
        u32::from_le_bytes(b)
    } else {
        u32::from_be_bytes(b)
    } as usize;
    (0..usize::from(short(start)?))
        .map(|i| start + 2 + 12 * i)
        .find(|&at| short(at) == Some(0x0112))
        .and_then(|at| short(at + 8))
        .and_then(|n| u8::try_from(n).ok())
}

fn webp(bytes: &[u8]) -> Result<Picture, Error> {
    let mut decoder = image_webp::WebPDecoder::new(Cursor::new(bytes)).map_err(bad)?;
    let (w, h) = decoder.dimensions();
    let size = limit([w, h])?;
    let length = decoder.output_buffer_size();
    let mut data = vec![0; length.ok_or_else(|| bad("picture is too large"))?];
    decoder.read_image(&mut data).map_err(bad)?;
    let channels = if decoder.has_alpha() { 4 } else { 3 };
    Picture::from_channels(size, &data, channels)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn formats_transparency_and_damage() {
        let mut file = vec![];
        crate::write_rgba([2, 1], &[255, 0, 0, 255, 9, 9, 9, 0], &mut file).unwrap();
        let picture = Picture::read(&file).unwrap();
        assert_eq!(picture.size, [2, 1]);
        assert_eq!(picture.rgb, [255, 0, 0, 128, 128, 128]);
        assert!(Picture::read(&file[..file.len() / 2]).is_err());
        for junk in [
            &b""[..],
            b"GIF89a",
            b"\xff\xd8\xff\xe0",
            b"RIFF\0\0\0\0WEBP",
        ] {
            assert!(Picture::read(junk).is_err());
        }
        assert!(limit([MAX_PICTURE_SIDE + 1, 1]).is_err());
        assert!(limit([16_000, 16_000]).is_err());
    }

    #[test]
    fn photos_are_turned_upright() {
        let picture = Picture::from_channels([3, 2], &[1, 2, 3, 4, 5, 6], 1).unwrap();
        let shown = |turn| {
            let p = picture.clone().turned(turn);
            (p.size, p.rgb.iter().step_by(3).copied().collect::<Vec<_>>())
        };
        assert_eq!(shown(1), ([3, 2], vec![1, 2, 3, 4, 5, 6]));
        assert_eq!(shown(3), ([3, 2], vec![6, 5, 4, 3, 2, 1]));
        assert_eq!(shown(6), ([2, 3], vec![4, 1, 5, 2, 6, 3]));
        assert_eq!(shown(8), ([2, 3], vec![3, 6, 2, 5, 1, 4]));
        let exif = b"Exif\0\0MM\0\x2a\0\0\0\x08\0\x01\x01\x12\0\x03\0\0\0\x01\0\x06\0\0";
        assert_eq!(orientation(exif), Some(6));
        assert_eq!(orientation(&exif[..18]), None);
    }
}
