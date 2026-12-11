//! Parser for legacy `\maps\extracted_maps\Extracted_Map_%d.map` full-map walkability files.
//!
//! See `docs/evidence/minimap-input-and-fullmap-automove.md` §2 (`0x005f8020`, `0x005f7610`).

use crate::error::NavError;
use crate::obstacle::MapRegionRect;

const HEADER_BYTES: usize = 20;

/// Parsed `\maps\extracted_maps\Extracted_Map_%d.map` grid (`0x005f8020`, `0x005f7610`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExtractedMap {
    pub budget_scale: i32,
    pub bounds: MapRegionRect,
    pub width: i32,
    pub height: i32,
    /// Row/column lookup (`walkable[gx * height + gy] == true` when RLE `val >= 0`).
    pub walkable: Vec<bool>,
}

impl ExtractedMap {
    /// Decodes a 20-byte little-endian header and column-major `i16` RLE walkability stream.
    ///
    /// Trailing region-graph sections after the cell stream are ignored.
    pub fn parse(bytes: &[u8]) -> Result<Self, NavError> {
        if bytes.len() < HEADER_BYTES {
            return Err(NavError::InvalidExtractedMap(format!(
                "buffer too short for 20-byte header: {} bytes",
                bytes.len()
            )));
        }

        let budget_scale = i32::from_le_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]);
        let left = i32::from_le_bytes([bytes[4], bytes[5], bytes[6], bytes[7]]);
        let top = i32::from_le_bytes([bytes[8], bytes[9], bytes[10], bytes[11]]);
        let right = i32::from_le_bytes([bytes[12], bytes[13], bytes[14], bytes[15]]);
        let bottom = i32::from_le_bytes([bytes[16], bytes[17], bytes[18], bytes[19]]);

        let bounds = MapRegionRect::new(left, top, right, bottom);
        let (width, height) = bounds.grid_dimensions().ok_or(NavError::InvalidBounds {
            left,
            top,
            right,
            bottom,
        })?;
        let total_cells =
            (width as usize)
                .checked_mul(height as usize)
                .ok_or(NavError::InvalidBounds {
                    left,
                    top,
                    right,
                    bottom,
                })?;

        let mut walkable = vec![false; total_cells];
        let mut cursor = HEADER_BYTES;
        let mut idx = 0usize;

        while idx < total_cells {
            if cursor + 2 > bytes.len() {
                return Err(NavError::InvalidExtractedMap(format!(
                    "truncated RLE stream at cell {idx}/{total_cells} (byte offset {cursor}/{})",
                    bytes.len()
                )));
            }
            let val = i16::from_le_bytes([bytes[cursor], bytes[cursor + 1]]);
            cursor += 2;

            if val < 0 {
                let skip = (-(val as i32)) as usize;
                idx = idx.saturating_add(skip);
            } else {
                walkable[idx] = true;
                idx += 1;
            }
        }

        Ok(Self {
            budget_scale,
            bounds,
            width,
            height,
            walkable,
        })
    }
}
