//! Parser for legacy `\maps\extracted_maps\Extracted_Map_%d.map` full-map walkability files.
//!
//! See `docs/evidence/minimap-input-and-fullmap-automove.md` §2 (`0x005f8020`, `0x005f7610`).

use crate::error::NavError;
use crate::obstacle::MapRegionRect;

const HEADER_BYTES: usize = 20;

/// Parsed `\maps\extracted_maps\Extracted_Map_%d.map` grid and region graph (`0x005f8020`, `0x005f7610`, `0x005f9890`, `0x005f8f10`).
/// See docs/evidence/map-search-minimap-controls-dynamic-obstacles-contract.md.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExtractedMap {
    pub budget_scale: i32,
    pub bounds: MapRegionRect,
    pub width: i32,
    pub height: i32,
    /// Column-major lookup (`walkable[gx * height + gy] == true` when RLE `val >= 0`).
    pub walkable: Vec<bool>,
    /// 1-based `(val as u16) >> 4`; `0` if blocked (`0x005f7610`).
    pub region_id: Vec<u16>,
    /// `((val as u8) & 0x0f) + 0x20`; `0` if blocked (`0x005f7610`).
    pub weight: Vec<u8>,
    /// Centroid X in map-local cells (`[i16; n_nodes]`, `0x005f9890`).
    pub region_x: Vec<i16>,
    /// Centroid Y in map-local cells (`[i16; n_nodes]`, `0x005f9890`).
    pub region_y: Vec<i16>,
    /// Row-major next-hop matrix (`[i16; n_mat * n_mat]`, `0x005f8f10`).
    pub next_hop: Vec<i16>,
}

impl ExtractedMap {
    /// Decodes the 20-byte header, column-major `i16` RLE cell stream, and trailing region centroids
    /// and next-hop matrix with strict `0` leftover bytes.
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
        let mut region_id = vec![0u16; total_cells];
        let mut weight = vec![0u8; total_cells];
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
                region_id[idx] = (val as u16) >> 4;
                weight[idx] = ((val as u8) & 0x0f) + 0x20;
                idx += 1;
            }
        }

        let read_i16 = |cur: &mut usize| -> Result<i16, NavError> {
            if *cur + 2 > bytes.len() {
                return Err(NavError::InvalidExtractedMap(format!(
                    "truncated region graph at byte {}",
                    *cur
                )));
            }
            let v = i16::from_le_bytes([bytes[*cur], bytes[*cur + 1]]);
            *cur += 2;
            Ok(v)
        };
        let read_i32 = |cur: &mut usize| -> Result<i32, NavError> {
            if *cur + 4 > bytes.len() {
                return Err(NavError::InvalidExtractedMap(format!(
                    "truncated region matrix header at byte {}",
                    *cur
                )));
            }
            let v = i32::from_le_bytes([
                bytes[*cur],
                bytes[*cur + 1],
                bytes[*cur + 2],
                bytes[*cur + 3],
            ]);
            *cur += 4;
            Ok(v)
        };

        let n_nodes_raw = read_i16(&mut cursor)?;
        if n_nodes_raw < 0 {
            return Err(NavError::InvalidExtractedMap(format!(
                "negative n_nodes: {n_nodes_raw}"
            )));
        }
        let n_nodes = n_nodes_raw as usize;
        let mut region_x = Vec::with_capacity(n_nodes);
        for _ in 0..n_nodes {
            region_x.push(read_i16(&mut cursor)?);
        }
        let mut region_y = Vec::with_capacity(n_nodes);
        for _ in 0..n_nodes {
            region_y.push(read_i16(&mut cursor)?);
        }
        let n_mat_raw = read_i32(&mut cursor)?;
        if n_mat_raw < 0 || n_mat_raw as usize != n_nodes {
            return Err(NavError::InvalidExtractedMap(format!(
                "region matrix size mismatch: n_mat={n_mat_raw}, n_nodes={n_nodes}"
            )));
        }
        let mat_len = n_nodes
            .checked_mul(n_nodes)
            .ok_or_else(|| NavError::InvalidExtractedMap("next_hop overflow".into()))?;
        let mut next_hop = Vec::with_capacity(mat_len);
        for _ in 0..mat_len {
            next_hop.push(read_i16(&mut cursor)?);
        }
        if cursor != bytes.len() {
            return Err(NavError::InvalidExtractedMap(format!(
                "unexpected trailing bytes: {} leftover",
                bytes.len() - cursor
            )));
        }

        Ok(Self {
            budget_scale,
            bounds,
            width,
            height,
            walkable,
            region_id,
            weight,
            region_x,
            region_y,
            next_hop,
        })
    }

    #[inline]
    #[must_use]
    pub fn cell_index(&self, gx: i32, gy: i32) -> Option<usize> {
        ((0..self.width).contains(&gx) && (0..self.height).contains(&gy))
            .then(|| (gx as usize) * (self.height as usize) + (gy as usize))
    }

    #[inline]
    #[must_use]
    pub fn cell_region_id(&self, gx: i32, gy: i32) -> u16 {
        self.cell_index(gx, gy).map_or(0, |i| self.region_id[i])
    }

    #[inline]
    #[must_use]
    pub fn cell_weight(&self, gx: i32, gy: i32) -> u8 {
        self.cell_index(gx, gy).map_or(0, |i| self.weight[i])
    }

    #[inline]
    #[must_use]
    pub fn region_count(&self) -> usize {
        self.region_x.len()
    }

    /// Queries `0x005f9830(src - 1, dst - 1) + 1`; `None` when unreachable (`<= 0`) or out of range.
    #[must_use]
    pub fn next_hop_region(&self, src_region: u16, dst_region: u16) -> Option<u16> {
        let n = self.region_x.len();
        if src_region == 0 || dst_region == 0 {
            return None;
        }
        let (s, d) = (usize::from(src_region - 1), usize::from(dst_region - 1));
        if s >= n || d >= n {
            return None;
        }
        let next = i32::from(*self.next_hop.get(s * n + d)?) + 1;
        (next > 0 && (next as usize) <= n)
            .then(|| u16::try_from(next).ok())
            .flatten()
    }

    /// Returns map-local cell centroid `(x, y)` for a 1-based region id (`0x005f97f0`).
    #[must_use]
    pub fn region_centroid(&self, region: u16) -> Option<(i16, i16)> {
        let idx = usize::from(region.checked_sub(1)?);
        Some((*self.region_x.get(idx)?, *self.region_y.get(idx)?))
    }
}
