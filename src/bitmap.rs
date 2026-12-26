//! Uncompressed 24-bit BMP. Rows are bottom-up BGR with 4-byte alignment.
use std::io::{self, Write};

pub fn write_bmp(mut out: impl Write, w: usize, h: usize, pixels: &[u32]) -> io::Result<()> {
    let invalid = || io::Error::new(io::ErrorKind::InvalidInput, "invalid bitmap size");
    if w == 0 || h == 0 || w > i32::MAX as usize || h > i32::MAX as usize
        || w.checked_mul(h) != Some(pixels.len()) {
        return Err(invalid());
    }
    let stride = (w * 3 + 3) & !3;
    let total = stride.checked_mul(h).and_then(|n| n.checked_add(54))
        .and_then(|n| u32::try_from(n).ok()).ok_or_else(invalid)?;
    let mut header = [0u8; 54];
    header[..2].copy_from_slice(b"BM");
    for (offset, value) in [(2, total), (10, 54), (14, 40), (18, w as u32),
                            (22, h as u32), (34, total - 54)] {
        header[offset..offset + 4].copy_from_slice(&value.to_le_bytes());
    }
    header[26] = 1;
    header[28] = 24;
    out.write_all(&header)?;
    let mut row = vec![0; stride];
    for scan in pixels.chunks_exact(w).rev() {
        for (rgb, px) in row.chunks_exact_mut(3).zip(scan) {
            rgb.copy_from_slice(&px.to_le_bytes()[..3]);
        }
        out.write_all(&row)?;
    }
    Ok(())
}
