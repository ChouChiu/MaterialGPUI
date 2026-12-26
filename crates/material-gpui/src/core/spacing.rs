//! Spacing scale tokens (`md.sys.measurement.space*`)
//!
//! Spec: <https://m3.material.io/styles/spacing/tokens>
//!
//! Re-exports the generated Compose Material 3 `MeasurementTokens` scale (`SPACE0` through
//! `SPACE900`) in logical dp, anchored at [`SPACE100`] (`8.0` dp). Prefer these constants over
//! ad-hoc spacing literals when laying out screens and component groups:
//!
//! | Token | Value (dp) |
//! | :--- | ---: |
//! | [`SPACE0`] | 0 |
//! | [`SPACE25`] | 2 |
//! | [`SPACE50`] | 4 |
//! | [`SPACE75`] | 6 |
//! | [`SPACE100`] | 8 |
//! | [`SPACE125`] | 10 |
//! | [`SPACE150`] | 12 |
//! | [`SPACE175`] | 14 |
//! | [`SPACE200`] | 16 |
//! | [`SPACE250`] | 20 |
//! | [`SPACE300`] | 24 |
//! | [`SPACE400`] | 32 |
//! | [`SPACE450`] | 36 |
//! | [`SPACE500`] | 40 |
//! | [`SPACE600`] | 48 |
//! | [`SPACE700`] | 56 |
//! | [`SPACE800`] | 64 |
//! | [`SPACE900`] | 72 |

pub use super::tokens::measurement::*;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn spacing_scale_is_strictly_increasing() {
        let scale = [
            SPACE0, SPACE25, SPACE50, SPACE75, SPACE100, SPACE125, SPACE150, SPACE175, SPACE200, SPACE250, SPACE300, SPACE400, SPACE450,
            SPACE500, SPACE600, SPACE700, SPACE800, SPACE900,
        ];
        assert_eq!(SPACE0, 0.0);
        assert_eq!(SPACE100, 8.0);
        assert_eq!(SPACE200, 16.0);
        assert_eq!(SPACE900, 72.0);
        assert!(scale.windows(2).all(|w| w[0] < w[1]));
    }
}
