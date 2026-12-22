//! Pictures for image tiles: binary PGM files (P5, 8-bit gray), shrunk to fit their tile.
//! Make one with ImageMagick: `magick car.png -colorspace Gray -trim +repage -resize 640x -depth 8 car.pgm`.

/// 8-bit gray image, row by row.
#[derive(Debug, Clone, PartialEq)]
pub struct Gray {
    pub w: usize,
    pub h: usize,
    pub px: Vec<u8>,
}

/// Parses a binary PGM (P5, maxval 255): "P5", width, height, maxval, one whitespace, then the pixels.
/// `#` comments in the header are skipped.
pub fn parse_pgm(b: &[u8]) -> Option<Gray> {
    let mut i = 0;
    let mut fields = vec![];
    while fields.len() < 4 {
        while i < b.len() && (b[i].is_ascii_whitespace() || b[i] == b'#') {
            if b[i] == b'#' {
                while i < b.len() && b[i] != b'\n' {
                    i += 1;
                }
            } else {
                i += 1;
            }
        }
        let start = i;
        while i < b.len() && !b[i].is_ascii_whitespace() {
            i += 1;
        }
        if start == i {
            return None;
        }
        fields.push(std::str::from_utf8(&b[start..i]).ok()?.to_string());
    }
    let (w, h, max): (usize, usize, usize) = (fields[1].parse().ok()?, fields[2].parse().ok()?, fields[3].parse().ok()?);
    if fields[0] != "P5" || max != 255 || w == 0 || h == 0 {
        return None;
    }
    let px = b.get(i + 1..i + 1 + w * h)?.to_vec();
    Some(Gray { w, h, px })
}

/// Shrinks the image to fit in `w` × `h`, keeping its proportions (never enlarged).
pub fn fit(img: &Gray, w: usize, h: usize) -> Gray {
    let k = (w as f32 / img.w as f32).min(h as f32 / img.h as f32).min(1.0);
    let (nw, nh) = (((img.w as f32 * k) as usize).max(1), ((img.h as f32 * k) as usize).max(1));
    if (nw, nh) == (img.w, img.h) {
        return img.clone();
    }
    Gray { w: nw, h: nh, px: kindle_ui::display::downscale(img.w, img.h, &img.px, nw, nh) }
}

/// Reads a PGM file: an absolute path, or a path relative to the app folder.
pub fn load(dir: &str, path: &str) -> Option<Gray> {
    let full = if path.starts_with('/') { path.to_string() } else { format!("{}/{}", dir, path) };
    match std::fs::read(&full).ok().and_then(|b| parse_pgm(&b)) {
        Some(g) => Some(g),
        None => {
            eprintln!("tiles: image {}: missing or not a binary 8-bit PGM", full);
            None
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_pgm_and_shrinks_it() {
        let mut b = b"P5\n# made by hand\n4 2\n255\n".to_vec();
        b.extend_from_slice(&[0, 0, 255, 255, 0, 0, 255, 255]);
        let g = parse_pgm(&b).unwrap();
        assert_eq!((g.w, g.h), (4, 2));
        let small = fit(&g, 2, 10);
        assert_eq!((small.w, small.h, small.px.clone()), (2, 1, vec![0, 255]));
        assert_eq!(fit(&g, 100, 100), g);
        assert!(parse_pgm(b"P2\n1 1\n255\n0").is_none());
        assert!(parse_pgm(b"P5\n4 4\n255\n\x00").is_none());
    }
}
