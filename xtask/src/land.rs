// Made by: Ritesh Rana · Email: contact@riteshrana.engineer
// Version: 0.1.0 · Updated: 2026-12-08
// Copyright © 2026 Ritesh Rana. All rights reserved.
// SPDX-License-Identifier: AGPL-3.0-or-later

//! `cargo xtask land-mask <ne_110m_land.geojson> <out>`: rasterises Natural Earth land
//! polygons into the 0.5° mask the site ships (`shared::land`).

use serde_json::Value;
use shared::land::{LandMask, MASK_H, MASK_W};
use std::path::Path;

/// One polygon: its rings (outer first, then holes) as (lon, lat) points.
type Polygon = Vec<Vec<(f64, f64)>>;

fn ring(v: &Value) -> Option<Vec<(f64, f64)>> {
    v.as_array()?
        .iter()
        .map(|p| Some((p.get(0)?.as_f64()?, p.get(1)?.as_f64()?)))
        .collect()
}

fn polygon(v: &Value) -> Option<Polygon> {
    v.as_array()?.iter().map(ring).collect()
}

/// Every Polygon and MultiPolygon in a GeoJSON FeatureCollection.
pub fn polygons(geojson: &Value) -> Result<Vec<Polygon>, String> {
    let features = geojson
        .get("features")
        .and_then(Value::as_array)
        .ok_or("no features")?;
    let mut out = Vec::new();
    for f in features {
        let geometry = f.get("geometry").ok_or("feature without geometry")?;
        let coords = geometry
            .get("coordinates")
            .ok_or("geometry without coordinates")?;
        match geometry.get("type").and_then(Value::as_str) {
            Some("Polygon") => out.push(polygon(coords).ok_or("bad polygon")?),
            Some("MultiPolygon") => {
                for p in coords.as_array().ok_or("bad multipolygon")? {
                    out.push(polygon(p).ok_or("bad polygon")?);
                }
            }
            other => return Err(format!("unsupported geometry {other:?}")),
        }
    }
    Ok(out)
}

/// Even-odd test over all rings, so holes are respected.
fn contains(poly: &Polygon, lon: f64, lat: f64) -> bool {
    let mut inside = false;
    for ring in poly {
        for (i, &(x1, y1)) in ring.iter().enumerate() {
            let (x2, y2) = ring[(i + 1) % ring.len()];
            if (y1 > lat) != (y2 > lat) && lon < x1 + (lat - y1) / (y2 - y1) * (x2 - x1) {
                inside = !inside;
            }
        }
    }
    inside
}

/// A `width`×`height` mask; a cell is land when its centre is inside any polygon.
pub fn rasterise(polys: &[Polygon], width: usize, height: usize) -> LandMask {
    let (cw, ch) = (360.0 / width as f64, 180.0 / height as f64);
    let cells = (0..height)
        .flat_map(|row| (0..width).map(move |col| (row, col)))
        .map(|(row, col)| {
            let (lat, lon) = (
                90.0 - (row as f64 + 0.5) * ch,
                -180.0 + (col as f64 + 0.5) * cw,
            );
            polys.iter().any(|p| contains(p, lon, lat))
        })
        .collect();
    LandMask::from_cells(width, height, cells)
}

pub fn land_mask(input: &Path, output: &Path) -> Result<(), String> {
    let text = std::fs::read_to_string(input).map_err(|e| format!("{}: {e}", input.display()))?;
    let json: Value =
        serde_json::from_str(&text).map_err(|e| format!("{}: {e}", input.display()))?;
    let mask = rasterise(&polygons(&json)?, MASK_W, MASK_H);
    let bytes = mask.encode();
    std::fs::write(output, &bytes).map_err(|e| format!("{}: {e}", output.display()))?;
    println!("wrote {} ({} bytes)", output.display(), bytes.len());
    Ok(())
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)]
mod tests {
    use super::*;
    use serde_json::json;

    fn square(lo: f64, hi: f64) -> Vec<(f64, f64)> {
        vec![(lo, lo), (hi, lo), (hi, hi), (lo, hi), (lo, lo)]
    }

    #[test]
    fn rasterises_square_polygon() {
        // 36×18 grid of 10° cells; a 0..20° square covers exactly 2×2 cell centres
        let m = rasterise(&[vec![square(0.0, 20.0)]], 36, 18);
        let land = (0..18)
            .flat_map(|r| (0..36).map(move |c| (r, c)))
            .filter(|&(r, c)| {
                m.is_land(
                    90.0 - (r as f64 + 0.5) * 10.0,
                    -180.0 + (c as f64 + 0.5) * 10.0,
                )
            });
        assert_eq!(land.count(), 4);
    }

    #[test]
    fn respects_holes() {
        let poly = vec![square(0.0, 40.0), square(10.0, 30.0)];
        assert!(contains(&poly, 5.0, 5.0));
        assert!(!contains(&poly, 20.0, 20.0));
    }

    #[test]
    fn reads_polygon_and_multipolygon_features() {
        let g = json!({"features": [
            {"geometry": {"type": "Polygon", "coordinates": [[[0, 0], [1, 0], [1, 1], [0, 0]]]}},
            {"geometry": {"type": "MultiPolygon", "coordinates": [[[[0, 0], [1, 0], [1, 1], [0, 0]]], [[[2, 2], [3, 2], [3, 3], [2, 2]]]]}}
        ]});
        assert_eq!(polygons(&g).unwrap().len(), 3);
        assert!(
            polygons(
                &json!({"features": [{"geometry": {"type": "Point", "coordinates": [0, 0]}}]})
            )
            .is_err()
        );
    }
}
