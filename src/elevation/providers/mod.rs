pub mod aws_terrain;
pub mod mapterhorn;
mod mapterhorn_coverage;
pub mod planetary;
mod tile_math;

/// Set for a run whose rows are laid out in Web Mercator (One World): providers then sample
/// row `gy` at equal Mercator steps between the bbox's top and bottom, so with one row per
/// block every row is a block centre of the world, whatever the run's extent. Without it rows
/// are at equal latitude steps and the caller re-spaces them.
pub static MERCATOR_ROWS: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

pub fn mercator_rows() -> bool {
    MERCATOR_ROWS.load(std::sync::atomic::Ordering::Relaxed)
}

/// Latitude of grid row `gy` of `rows` between `top` and `bottom`.
pub fn row_lat(top: f64, bottom: f64, gy: usize, rows: usize) -> f64 {
    let t = gy as f64 / (rows - 1).max(1) as f64;
    if mercator_rows() {
        use crate::projection::web_mercator::{mercator_lat_deg, mercator_y_m};
        let (a, b) = (mercator_y_m(top), mercator_y_m(bottom));
        mercator_lat_deg(a + (b - a) * t)
    } else {
        top - t * (top - bottom)
    }
}
