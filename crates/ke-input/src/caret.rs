//! OS-independent screen geometry, DPI scaling, and work-area clamping for the Pill overlay.

/// Screen-space coordinate in physical pixels (may be negative on secondary monitors).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ScreenPoint {
    pub x: i32,
    pub y: i32,
}

/// Screen-space rectangle in physical pixels (`right > left`, `bottom > top`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ScreenRect {
    pub left: i32,
    pub top: i32,
    pub right: i32,
    pub bottom: i32,
}

impl ScreenRect {
    /// Width of the rectangle, clamped to non-negative.
    #[must_use]
    pub const fn width(self) -> i32 {
        let w = self.right.saturating_sub(self.left);
        if w < 0 {
            0
        } else {
            w
        }
    }

    /// Height of the rectangle, clamped to non-negative.
    #[must_use]
    pub const fn height(self) -> i32 {
        let h = self.bottom.saturating_sub(self.top);
        if h < 0 {
            0
        } else {
            h
        }
    }
}

/// Computed screen coordinates for the floating Pill window.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PillPlacement {
    pub x: i32,
    pub y: i32,
    pub placed_above: bool,
}

/// Resolved caret or window fallback anchor together with monitor work area and DPI scale.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CaretAnchor {
    pub point: ScreenPoint,
    pub line_height: i32,
    pub work_area: ScreenRect,
    pub dpi_scale: f32,
    pub from_caret: bool,
}

/// Clamps and positions the floating Pill relative to `anchor` within `work_area`.
///
/// `pill_size` is specified in logical DIPs (e.g. `(260, 52)`) and scaled by `dpi_scale`
/// (`1.0` = 100%, `1.5` = 150%, `2.0` = 200%). By default the Pill is placed below the
/// caret line; if doing so clips the bottom edge of `work_area`, it flips above `anchor.y`.
#[must_use]
pub fn clamp_pill_to_work_area(
    anchor: ScreenPoint,
    line_height: i32,
    pill_size: (i32, i32),
    work_area: ScreenRect,
    dpi_scale: f32,
) -> PillPlacement {
    const BASE_GAP_DIPS: f32 = 6.0;

    let scale = if dpi_scale.is_finite() && dpi_scale > 0.0 {
        dpi_scale.clamp(0.5, 4.0)
    } else {
        1.0
    };

    let pill_w = scale_dip(pill_size.0.max(0), scale);
    let pill_h = scale_dip(pill_size.1.max(0), scale);
    let gap = (BASE_GAP_DIPS * scale).round() as i32;
    let caret_h = line_height.max(0);

    let max_x = work_area.right.saturating_sub(pill_w).max(work_area.left);
    let x = anchor.x.clamp(work_area.left, max_x);

    let max_y = work_area.bottom.saturating_sub(pill_h).max(work_area.top);
    let below_y = anchor.y.saturating_add(caret_h).saturating_add(gap);

    if below_y.saturating_add(pill_h) > work_area.bottom {
        let above_y = anchor.y.saturating_sub(pill_h).saturating_sub(gap);
        PillPlacement {
            x,
            y: above_y.clamp(work_area.top, max_y),
            placed_above: true,
        }
    } else {
        PillPlacement {
            x,
            y: below_y.clamp(work_area.top, max_y),
            placed_above: false,
        }
    }
}

fn scale_dip(dip: i32, scale: f32) -> i32 {
    let scaled = (f64::from(dip) * f64::from(scale)).round();
    if scaled >= f64::from(i32::MAX) {
        i32::MAX
    } else if scaled <= 0.0 {
        0
    } else {
        scaled as i32
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const HD_WORK_AREA: ScreenRect = ScreenRect {
        left: 0,
        top: 0,
        right: 1920,
        bottom: 1040,
    };

    #[test]
    fn places_below_caret_at_100_percent_dpi() {
        let placement = clamp_pill_to_work_area(
            ScreenPoint { x: 400, y: 300 },
            20,
            (260, 52),
            HD_WORK_AREA,
            1.0,
        );
        assert_eq!(
            placement,
            PillPlacement {
                x: 400,
                y: 326,
                placed_above: false,
            }
        );
    }

    #[test]
    fn clamps_right_and_left_edges_across_150_and_200_dpi() {
        // 150% DPI: pill_w = 390, pill_h = 78, gap = 9
        let right_150 = clamp_pill_to_work_area(
            ScreenPoint { x: 1800, y: 200 },
            24,
            (260, 52),
            HD_WORK_AREA,
            1.5,
        );
        assert_eq!(right_150.x, 1920 - 390);
        assert_eq!(right_150.y, 200 + 24 + 9);
        assert!(!right_150.placed_above);

        // 200% DPI: pill_w = 520, pill_h = 104, gap = 12
        let right_200 = clamp_pill_to_work_area(
            ScreenPoint { x: 1800, y: 200 },
            32,
            (260, 52),
            HD_WORK_AREA,
            2.0,
        );
        assert_eq!(right_200.x, 1920 - 520);
        assert_eq!(right_200.y, 200 + 32 + 12);
        assert!(!right_200.placed_above);

        let left_clamped = clamp_pill_to_work_area(
            ScreenPoint { x: -20, y: -10 },
            20,
            (260, 52),
            HD_WORK_AREA,
            1.0,
        );
        assert_eq!(left_clamped.x, 0);
        assert_eq!(left_clamped.y, 16);
        assert!(!left_clamped.placed_above);
    }

    #[test]
    fn flips_above_caret_when_bottom_edge_clipped() {
        // below_y = 980 + 20 + 6 = 1006; 1006 + 52 = 1058 > 1040 -> flip above
        let flipped_100 = clamp_pill_to_work_area(
            ScreenPoint { x: 500, y: 980 },
            20,
            (260, 52),
            HD_WORK_AREA,
            1.0,
        );
        assert_eq!(
            flipped_100,
            PillPlacement {
                x: 500,
                y: 980 - 52 - 6,
                placed_above: true,
            }
        );

        // 150% DPI: pill_h = 78, gap = 9 -> below_y = 950 + 24 + 9 = 983; 983 + 78 = 1061 > 1040
        let flipped_150 = clamp_pill_to_work_area(
            ScreenPoint { x: 500, y: 950 },
            24,
            (260, 52),
            HD_WORK_AREA,
            1.5,
        );
        assert_eq!(
            flipped_150,
            PillPlacement {
                x: 500,
                y: 950 - 78 - 9,
                placed_above: true,
            }
        );

        // 200% DPI: pill_h = 104, gap = 12
        let flipped_200 = clamp_pill_to_work_area(
            ScreenPoint { x: 500, y: 930 },
            32,
            (260, 52),
            HD_WORK_AREA,
            2.0,
        );
        assert_eq!(
            flipped_200,
            PillPlacement {
                x: 500,
                y: 930 - 104 - 12,
                placed_above: true,
            }
        );
    }

    #[test]
    fn supports_negative_secondary_monitor_coordinates() {
        // Secondary monitor to the left and slightly above the primary monitor.
        let left_monitor = ScreenRect {
            left: -1920,
            top: -120,
            right: 0,
            bottom: 920,
        };

        // Right-edge clamping within negative X coordinates.
        let near_right = clamp_pill_to_work_area(
            ScreenPoint { x: -100, y: 100 },
            20,
            (260, 52),
            left_monitor,
            1.0,
        );
        assert_eq!(near_right.x, -260);
        assert_eq!(near_right.y, 126);
        assert!(!near_right.placed_above);

        // Left-edge clamping within negative X coordinates.
        let past_left = clamp_pill_to_work_area(
            ScreenPoint { x: -2000, y: -150 },
            20,
            (260, 52),
            left_monitor,
            1.0,
        );
        assert_eq!(past_left.x, -1920);
        assert_eq!(past_left.y, -120);
        assert!(!past_left.placed_above);

        // Bottom flip-above in negative Y monitor.
        let top_monitor = ScreenRect {
            left: 0,
            top: -1080,
            right: 1920,
            bottom: -40,
        };
        let flipped = clamp_pill_to_work_area(
            ScreenPoint { x: 300, y: -80 },
            20,
            (260, 52),
            top_monitor,
            1.0,
        );
        assert_eq!(flipped.x, 300);
        assert_eq!(flipped.y, -80 - 52 - 6);
        assert!(flipped.placed_above);
    }

    #[test]
    fn invalid_dpi_falls_back_safely_to_unity() {
        for bad_dpi in [0.0_f32, -1.5, f32::NAN, f32::INFINITY] {
            let placement = clamp_pill_to_work_area(
                ScreenPoint { x: 100, y: 100 },
                18,
                (260, 52),
                HD_WORK_AREA,
                bad_dpi,
            );
            assert_eq!(
                placement,
                PillPlacement {
                    x: 100,
                    y: 124,
                    placed_above: false,
                }
            );
        }
    }
}
