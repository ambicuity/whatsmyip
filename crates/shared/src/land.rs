// Made by: Ritesh Rana · Email: contact@riteshrana.engineer
// Version: 0.1.0 · Updated: 2026-12-08
// Copyright © 2026 Ritesh Rana. All rights reserved.
// SPDX-License-Identifier: AGPL-3.0-or-later

//! Land/sea mask for the globe and flat map: 0.5° cells, row 0 at 90°N, column 0 at
//! 180°W. Built once from Natural Earth 110m land (public domain) by `cargo xtask land-mask`.
//! File: `WMIL`, u16 width, u16 height (LE), then each row as alternating run lengths
//! (u16 LE), starting with sea.

/// Width of the shipped mask (0.5° columns).
pub const MASK_W: usize = 720;
/// Height of the shipped mask (0.5° rows).
pub const MASK_H: usize = 360;
const MAGIC: &[u8; 4] = b"WMIL";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LandError {
    /// Not a mask file, or its rows do not add up.
    Format,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LandMask {
    width: usize,
    height: usize,
    cells: Vec<bool>,
}

fn u16_at(b: &[u8], i: usize) -> Option<usize> {
    Some(usize::from(u16::from_le_bytes([
        *b.get(i)?,
        *b.get(i + 1)?,
    ])))
}

impl LandMask {
    /// A mask from row-major cells; `cells.len()` must be `width * height`.
    pub fn from_cells(width: usize, height: usize, cells: Vec<bool>) -> LandMask {
        let mut cells = cells;
        cells.resize(width * height, false);
        LandMask {
            width,
            height,
            cells,
        }
    }

    pub fn width(&self) -> usize {
        self.width
    }

    pub fn height(&self) -> usize {
        self.height
    }

    pub fn decode(bytes: &[u8]) -> Result<LandMask, LandError> {
        if bytes.get(..4) != Some(MAGIC.as_slice()) {
            return Err(LandError::Format);
        }
        let width = u16_at(bytes, 4).ok_or(LandError::Format)?;
        let height = u16_at(bytes, 6).ok_or(LandError::Format)?;
        let (mut cells, mut at) = (Vec::with_capacity(width * height), 8);
        for _ in 0..height {
            let (mut filled, mut land) = (0, false);
            while filled < width {
                let run = u16_at(bytes, at).ok_or(LandError::Format)?;
                at += 2;
                filled += run;
                cells.extend(std::iter::repeat_n(land, run));
                land = !land;
            }
            if filled != width {
                return Err(LandError::Format);
            }
        }
        if at != bytes.len() {
            return Err(LandError::Format);
        }
        Ok(LandMask {
            width,
            height,
            cells,
        })
    }

    pub fn encode(&self) -> Vec<u8> {
        let mut out = MAGIC.to_vec();
        for n in [self.width, self.height] {
            out.extend_from_slice(&u16::try_from(n).unwrap_or(u16::MAX).to_le_bytes());
        }
        for row in self.cells.chunks(self.width.max(1)) {
            let (mut land, mut run) = (false, 0u16);
            for &cell in row {
                if cell != land {
                    out.extend_from_slice(&run.to_le_bytes());
                    (land, run) = (cell, 0);
                }
                run += 1;
            }
            out.extend_from_slice(&run.to_le_bytes());
        }
        out
    }

    /// Whether the cell holding (`lat`, `lon`) is land; longitude wraps, latitude clamps.
    pub fn is_land(&self, lat: f64, lon: f64) -> bool {
        if self.width == 0 || self.height == 0 || !lat.is_finite() || !lon.is_finite() {
            return false;
        }
        let (w, h) = (self.width as f64, self.height as f64);
        let col = ((lon + 180.0) / 360.0 * w).floor().rem_euclid(w) as usize;
        let row = ((90.0 - lat) / 180.0 * h).floor().clamp(0.0, h - 1.0) as usize;
        self.cells
            .get(row * self.width + col.min(self.width - 1))
            .copied()
            .unwrap_or(false)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn small() -> LandMask {
        // 4×2: row 0 = sea, land, land, sea; row 1 = land, sea, sea, sea
        LandMask::from_cells(
            4,
            2,
            vec![false, true, true, false, true, false, false, false],
        )
    }

    #[test]
    fn roundtrip_small_mask() {
        let m = small();
        let back = LandMask::decode(&m.encode()).unwrap();
        assert_eq!(back, m);
    }

    #[test]
    fn decode_rejects_bad_magic_and_short_data() {
        assert_eq!(
            LandMask::decode(b"NOPE\x04\x00\x02\x00"),
            Err(LandError::Format)
        );
        assert_eq!(LandMask::decode(b"WMIL\x04"), Err(LandError::Format));
        // runs that do not add up to the width
        assert_eq!(
            LandMask::decode(b"WMIL\x04\x00\x01\x00\x01\x00\x01\x00"),
            Err(LandError::Format)
        );
    }

    #[test]
    fn wraps_longitude_and_clamps_latitude() {
        let m = small();
        // 4 columns of 90°: column 1 = -90..0 lon, row 0 = 90..0 lat
        assert!(m.is_land(45.0, -45.0));
        assert!(!m.is_land(45.0, -135.0));
        assert_eq!(m.is_land(45.0, 180.0), m.is_land(45.0, -180.0));
        assert_eq!(m.is_land(95.0, -45.0), m.is_land(89.0, -45.0));
        assert_eq!(m.is_land(-95.0, -170.0), m.is_land(-89.0, -170.0));
    }

    #[test]
    fn shipped_mask_knows_the_continents() {
        let m = LandMask::decode(include_bytes!("../../web/assets/land-110m.mask")).unwrap();
        assert_eq!((m.width(), m.height()), (MASK_W, MASK_H));
        for (lat, lon) in [(51.5, -0.12), (23.0, 13.0), (-33.9, 151.2), (40.0, -100.0)] {
            assert!(m.is_land(lat, lon), "land at {lat},{lon}");
        }
        for (lat, lon) in [(0.0, -30.0), (0.0, -150.0), (-60.0, 0.0), (30.0, 150.0)] {
            assert!(!m.is_land(lat, lon), "sea at {lat},{lon}");
        }
    }
}
