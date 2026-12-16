//! App icons: turns the pixels Windows draws an icon into a PNG the UI can
//! show as an `<img>`.
//!
//! Even small icons add up across a whole launcher or tray. Use fast
//! lossless deflate before the PNG is copied into IPC and image URLs.

use base64::Engine as _;
use base64::engine::general_purpose::STANDARD;
use miniz_oxide::deflate::compress_to_vec_zlib;

/// Largest icon edge accepted, in pixels.
pub const MAX_ICON_SIZE: u32 = 256;

/// An icon as RGBA pixels with straight (not premultiplied) alpha.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct IconPixels {
    width: u32,
    height: u32,
    rgba: Vec<u8>,
}

impl IconPixels {
    /// Converts top-down BGRA pixels, as Windows draws 32-bit bitmaps, into
    /// straight RGBA.
    ///
    /// Windows usually hands out premultiplied alpha, but not always: if
    /// any colour channel is brighter than its alpha, which premultiplied
    /// pixels never are, the pixels are taken as straight alpha. Older
    /// icons have no alpha channel and leave it at zero everywhere; those
    /// are treated as fully opaque. If the colours are zero everywhere too,
    /// nothing was drawn, and the icon stays blank.
    ///
    /// Returns `None` if the size is zero, larger than [`MAX_ICON_SIZE`], or
    /// does not match `bgra`.
    #[must_use]
    pub fn from_bgra(width: u32, height: u32, bgra: &[u8]) -> Option<Self> {
        if width == 0 || height == 0 || width > MAX_ICON_SIZE || height > MAX_ICON_SIZE {
            return None;
        }
        let len = usize::try_from(width.checked_mul(height)?.checked_mul(4)?).ok()?;
        if bgra.len() != len {
            return None;
        }
        let (pixels, _) = bgra.as_chunks::<4>();
        let opaque = pixels.iter().all(|px| px[3] == 0) && bgra.iter().any(|&byte| byte != 0);
        let straight = pixels.iter().any(|&[b, g, r, a]| b.max(g).max(r) > a);
        let rgba = pixels
            .iter()
            .flat_map(|&[b, g, r, a]| {
                if opaque {
                    [r, g, b, 255]
                } else if straight {
                    [r, g, b, a]
                } else {
                    [
                        unpremultiply(r, a),
                        unpremultiply(g, a),
                        unpremultiply(b, a),
                        a,
                    ]
                }
            })
            .collect();
        Some(Self {
            width,
            height,
            rgba,
        })
    }

    #[must_use]
    pub fn width(&self) -> u32 {
        self.width
    }

    #[must_use]
    pub fn height(&self) -> u32 {
        self.height
    }

    /// Whether every pixel is fully transparent, as for an icon that
    /// failed to draw.
    #[must_use]
    pub fn is_blank(&self) -> bool {
        self.rgba.as_chunks::<4>().0.iter().all(|px| px[3] == 0)
    }

    /// The icon as a PNG file.
    #[must_use]
    pub fn to_png(&self) -> Vec<u8> {
        let row = self.width as usize * 4;
        // Every scanline starts with filter type 0 (none).
        let mut raw = Vec::with_capacity((row + 1) * self.height as usize);
        for line in self.rgba.chunks_exact(row) {
            raw.push(0);
            raw.extend_from_slice(line);
        }

        let mut ihdr = Vec::with_capacity(13);
        ihdr.extend_from_slice(&self.width.to_be_bytes());
        ihdr.extend_from_slice(&self.height.to_be_bytes());
        // 8 bits per channel, RGBA, deflate, no filter, no interlace.
        ihdr.extend_from_slice(&[8, 6, 0, 0, 0]);

        let mut png = b"\x89PNG\r\n\x1a\n".to_vec();
        chunk(&mut png, b"IHDR", &ihdr);
        chunk(&mut png, b"IDAT", &compress_to_vec_zlib(&raw, 1));
        chunk(&mut png, b"IEND", &[]);
        png
    }

    /// The icon as a `data:` URL the UI can use as an `<img>` source.
    #[must_use]
    pub fn data_url(&self) -> String {
        format!("data:image/png;base64,{}", STANDARD.encode(self.to_png()))
    }
}

fn unpremultiply(channel: u8, alpha: u8) -> u8 {
    if alpha == 0 {
        return 0;
    }
    let value = (u32::from(channel) * 255 + u32::from(alpha) / 2) / u32::from(alpha);
    u8::try_from(value.min(255)).unwrap_or(u8::MAX)
}

fn chunk(png: &mut Vec<u8>, kind: &[u8; 4], data: &[u8]) {
    let len = u32::try_from(data.len()).unwrap_or(u32::MAX);
    png.extend_from_slice(&len.to_be_bytes());
    let start = png.len();
    png.extend_from_slice(kind);
    png.extend_from_slice(data);
    let crc = crc32(&png[start..]);
    png.extend_from_slice(&crc.to_be_bytes());
}

fn crc32(data: &[u8]) -> u32 {
    let mut crc = 0xFFFF_FFFF_u32;
    for &byte in data {
        crc ^= u32::from(byte);
        for _ in 0..8 {
            let mask = (crc & 1).wrapping_neg();
            crc = (crc >> 1) ^ (0xEDB8_8320 & mask);
        }
    }
    !crc
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn checksums_match_known_values() {
        assert_eq!(crc32(b"123456789"), 0xCBF4_3926);
        assert_eq!(crc32(b"IEND"), 0xAE42_6082);
    }

    #[test]
    fn unpremultiplies_colours() {
        // Half-transparent pure red, premultiplied, in BGRA.
        let icon = IconPixels::from_bgra(1, 1, &[0, 0, 128, 128]).expect("icon");
        assert_eq!(icon.rgba, vec![255, 0, 0, 128]);
        let clear = IconPixels::from_bgra(2, 1, &[0, 0, 0, 0, 0, 0, 255, 255]).expect("icon");
        assert_eq!(clear.rgba, vec![0, 0, 0, 0, 255, 0, 0, 255]);
    }

    #[test]
    fn keeps_straight_alpha_as_it_is() {
        // Red brighter than its alpha cannot be premultiplied.
        let icon = IconPixels::from_bgra(2, 1, &[0, 0, 128, 128, 0, 0, 255, 64]).expect("icon");
        assert_eq!(icon.rgba, vec![128, 0, 0, 128, 255, 0, 0, 64]);
    }

    #[test]
    fn treats_icons_without_alpha_as_opaque() {
        let icon = IconPixels::from_bgra(1, 1, &[1, 2, 3, 0]).expect("icon");
        assert_eq!(icon.rgba, vec![3, 2, 1, 255]);
        assert!(!icon.is_blank());
    }

    #[test]
    fn rejects_bad_sizes() {
        assert_eq!(IconPixels::from_bgra(0, 1, &[]), None);
        assert_eq!(IconPixels::from_bgra(2, 2, &[0; 12]), None);
        let big = MAX_ICON_SIZE + 1;
        assert_eq!(
            IconPixels::from_bgra(big, 1, &vec![0; big as usize * 4]),
            None
        );
    }

    #[test]
    fn writes_a_valid_png() {
        let icon = IconPixels::from_bgra(2, 1, &[0, 0, 255, 255, 255, 0, 0, 255]).expect("icon");
        let png = icon.to_png();
        assert!(png.starts_with(b"\x89PNG\r\n\x1a\n"));
        assert_eq!(&png[12..16], b"IHDR");
        assert_eq!(&png[16..24], &[0, 0, 0, 2, 0, 0, 0, 1]);
        assert!(png.ends_with(&[0, 0, 0, 0, b'I', b'E', b'N', b'D', 0xAE, 0x42, 0x60, 0x82]));

        let idat = &png[33..];
        assert_eq!(&idat[4..8], b"IDAT");
        let size = u32::from_be_bytes(idat[..4].try_into().expect("chunk size")) as usize;
        let raw = miniz_oxide::inflate::decompress_to_vec_zlib(&idat[8..8 + size]).expect("zlib");
        assert_eq!(raw, [0, 255, 0, 0, 255, 0, 0, 255, 255]);
        assert!(
            icon.data_url()
                .starts_with("data:image/png;base64,iVBORw0KGgo")
        );
    }

    #[test]
    fn compresses_solid_icons() {
        let icon = IconPixels::from_bgra(64, 64, &vec![255; 64 * 64 * 4]).expect("icon");
        assert!(icon.to_png().len() < 1024);
    }

    #[test]
    fn spots_blank_icons() {
        let icon = IconPixels::from_bgra(1, 2, &[0, 0, 0, 0, 5, 5, 5, 0]).expect("icon");
        // Without any alpha it counts as an old opaque icon, not blank.
        assert!(!icon.is_blank());
        let blank = IconPixels::from_bgra(1, 2, &[0; 8]).expect("icon");
        assert!(blank.is_blank(), "nothing was drawn, not a black icon");
    }
}
