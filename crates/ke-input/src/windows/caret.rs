//! Win32 caret, window-rect fallback, monitor work-area, and DPI resolution for the Pill.

use std::mem::size_of;

use windows::Win32::Foundation::{HWND, POINT, RECT};
use windows::Win32::Graphics::Gdi::{
    ClientToScreen, GetMonitorInfoW, MonitorFromPoint, MONITORINFO, MONITOR_DEFAULTTONEAREST,
};
use windows::Win32::UI::HiDpi::{GetDpiForMonitor, GetDpiForWindow, MDT_EFFECTIVE_DPI};
use windows::Win32::UI::WindowsAndMessaging::{
    GetGUIThreadInfo, GetWindowRect, GetWindowThreadProcessId, GUITHREADINFO,
};

use crate::caret::{clamp_pill_to_work_area, CaretAnchor, PillPlacement, ScreenPoint, ScreenRect};

const DEFAULT_LINE_HEIGHT_PX: i32 = 20;
const DEFAULT_WORK_AREA: ScreenRect = ScreenRect {
    left: 0,
    top: 0,
    right: 1920,
    bottom: 1040,
};

/// Resolves the screen-space anchor for the Pill overlay near the active caret.
///
/// Strategy:
/// 1. Query `GetGUIThreadInfo` for `hwndCaret` + `rcCaret` and map via `ClientToScreen`.
/// 2. If the control exposes no caret (e.g. Chromium/WebView2/custom editors), fall back
///    to the bottom-left of `focus_hwnd` (or `fg_hwnd`) via `GetWindowRect`.
/// 3. Query `MonitorFromPoint` + `GetMonitorInfoW` (`rcWork`) and `GetDpiForWindow`.
#[must_use]
pub fn resolve_caret_anchor(fg_hwnd: isize, focus_hwnd: isize) -> Option<CaretAnchor> {
    let fg = hwnd_from_raw(fg_hwnd);
    let focus = hwnd_from_raw(focus_hwnd);
    if fg.0.is_null() && focus.0.is_null() {
        return None;
    }

    let primary_target = if focus.0.is_null() { fg } else { focus };
    let mut caret_hwnd = HWND::default();

    let (point, line_height, from_caret) = if let Some((pt, lh, c_hwnd)) =
        try_gui_caret(primary_target).or_else(|| {
            if !fg.0.is_null() && fg != primary_target {
                try_gui_caret(fg)
            } else {
                None
            }
        }) {
        caret_hwnd = c_hwnd;
        (pt, lh, true)
    } else {
        let rect = window_rect(focus).or_else(|| window_rect(fg))?;
        // Bottom-left of the focused control/window serves as the fallback anchor.
        (
            ScreenPoint {
                x: rect.left,
                y: rect.bottom,
            },
            0,
            false,
        )
    };

    let (work_area, monitor_dpi) = monitor_work_area_and_dpi(point);
    let dpi_hwnd = first_non_null(&[caret_hwnd, focus, fg]);
    let dpi_scale = monitor_dpi.unwrap_or_else(|| window_dpi_scale(dpi_hwnd));

    Some(CaretAnchor {
        point,
        line_height,
        work_area,
        dpi_scale,
        from_caret,
    })
}

/// Resolves the caret/window anchor and returns the clamped Pill screen placement.
#[must_use]
pub fn resolve_pill_placement(
    fg_hwnd: isize,
    focus_hwnd: isize,
    pill_size: (i32, i32),
) -> Option<PillPlacement> {
    let anchor = resolve_caret_anchor(fg_hwnd, focus_hwnd)?;
    Some(clamp_pill_to_work_area(
        anchor.point,
        anchor.line_height,
        pill_size,
        anchor.work_area,
        anchor.dpi_scale,
    ))
}

fn hwnd_from_raw(raw: isize) -> HWND {
    HWND(raw as *mut core::ffi::c_void)
}

fn first_non_null(candidates: &[HWND]) -> HWND {
    candidates
        .iter()
        .copied()
        .find(|hwnd| !hwnd.0.is_null())
        .unwrap_or_default()
}

fn try_gui_caret(target_hwnd: HWND) -> Option<(ScreenPoint, i32, HWND)> {
    if target_hwnd.0.is_null() {
        return None;
    }

    // SAFETY: `GetWindowThreadProcessId` accepts a valid HWND and optional null pid pointer.
    let tid = unsafe { GetWindowThreadProcessId(target_hwnd, None) };
    if tid == 0 {
        return None;
    }

    let mut gui = GUITHREADINFO {
        cbSize: u32::try_from(size_of::<GUITHREADINFO>()).unwrap_or(0),
        ..Default::default()
    };

    // SAFETY: `gui.cbSize` is initialized before calling `GetGUIThreadInfo`.
    if unsafe { GetGUIThreadInfo(tid, &mut gui) }.is_err() {
        return None;
    }

    if gui.hwndCaret.0.is_null() {
        return None;
    }

    let caret_height = gui.rcCaret.bottom.saturating_sub(gui.rcCaret.top);
    let caret_width = gui.rcCaret.right.saturating_sub(gui.rcCaret.left);
    if caret_height <= 0 && caret_width <= 0 {
        return None;
    }

    let mut pt = POINT {
        x: gui.rcCaret.left,
        y: gui.rcCaret.top,
    };

    // SAFETY: `gui.hwndCaret` is non-null and `pt` is a valid stack `POINT`.
    if !unsafe { ClientToScreen(gui.hwndCaret, &mut pt) }.as_bool() {
        return None;
    }

    let line_height = if caret_height > 0 {
        caret_height.clamp(8, 160)
    } else {
        DEFAULT_LINE_HEIGHT_PX
    };

    Some((ScreenPoint { x: pt.x, y: pt.y }, line_height, gui.hwndCaret))
}

fn window_rect(hwnd: HWND) -> Option<RECT> {
    if hwnd.0.is_null() {
        return None;
    }
    let mut rect = RECT::default();
    // SAFETY: `rect` is a valid mutable `RECT` passed to `GetWindowRect`.
    unsafe { GetWindowRect(hwnd, &mut rect) }.ok()?;
    Some(rect)
}

fn monitor_work_area_and_dpi(point: ScreenPoint) -> (ScreenRect, Option<f32>) {
    let pt = POINT {
        x: point.x,
        y: point.y,
    };
    // SAFETY: `MonitorFromPoint` takes a `POINT` by value and returns an `HMONITOR`.
    let hmonitor = unsafe { MonitorFromPoint(pt, MONITOR_DEFAULTTONEAREST) };
    if hmonitor.is_invalid() {
        return (DEFAULT_WORK_AREA, None);
    }

    let mut dpi_x = 0_u32;
    let mut dpi_y = 0_u32;
    // SAFETY: `hmonitor` is validated non-invalid; `dpi_x`/`dpi_y` are valid writable `u32` stack locals.
    let dpi_scale =
        if unsafe { GetDpiForMonitor(hmonitor, MDT_EFFECTIVE_DPI, &mut dpi_x, &mut dpi_y) }.is_ok()
            && dpi_x > 0
        {
            Some((dpi_x as f32 / 96.0).clamp(0.5, 4.0))
        } else {
            None
        };

    let mut mi = MONITORINFO {
        cbSize: u32::try_from(size_of::<MONITORINFO>()).unwrap_or(0),
        ..Default::default()
    };
    // SAFETY: `mi.cbSize` is initialized and `hmonitor` was validated non-invalid above.
    let work_area = if unsafe { GetMonitorInfoW(hmonitor, &mut mi) }.as_bool() {
        ScreenRect {
            left: mi.rcWork.left,
            top: mi.rcWork.top,
            right: mi.rcWork.right,
            bottom: mi.rcWork.bottom,
        }
    } else {
        DEFAULT_WORK_AREA
    };

    (work_area, dpi_scale)
}

fn window_dpi_scale(hwnd: HWND) -> f32 {
    if hwnd.0.is_null() {
        return 1.0;
    }
    // SAFETY: `GetDpiForWindow` returns 0 if `hwnd` is invalid, or the DPI (e.g. 96, 144, 192).
    let dpi = unsafe { GetDpiForWindow(hwnd) };
    if dpi == 0 {
        1.0
    } else {
        (dpi as f32 / 96.0).clamp(0.5, 4.0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use windows::Win32::UI::WindowsAndMessaging::GetDesktopWindow;

    #[test]
    fn null_handles_return_none() {
        assert_eq!(resolve_caret_anchor(0, 0), None);
        assert_eq!(resolve_pill_placement(0, 0, (260, 52)), None);
    }

    #[test]
    fn desktop_window_resolves_fallback_anchor_and_work_area() {
        // SAFETY: `GetDesktopWindow` always returns a valid desktop HWND.
        let desktop = unsafe { GetDesktopWindow() };
        let anchor = resolve_caret_anchor(desktop.0 as isize, 0);
        assert!(anchor.is_some());
        if let Some(a) = anchor {
            assert!(a.work_area.width() > 0);
            assert!(a.work_area.height() > 0);
            assert!(a.dpi_scale >= 0.5 && a.dpi_scale <= 4.0);
        }
    }
}
