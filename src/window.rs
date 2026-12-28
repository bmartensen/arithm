use crate::storage::WindowState;

pub const DEFAULT_WINDOW_WIDTH: f32 = 740.0;
pub const DEFAULT_WINDOW_HEIGHT: f32 = 500.0;
pub const MIN_WINDOW_WIDTH: f32 = 520.0;
pub const MIN_WINDOW_HEIGHT: f32 = 360.0;

/// Work area of a display monitor in physical desktop pixels (excluding taskbar).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MonitorWorkArea {
    pub left: i32,
    pub top: i32,
    pub right: i32,
    pub bottom: i32,
    pub is_primary: bool,
}

impl MonitorWorkArea {
    pub const fn width(&self) -> i32 {
        self.right - self.left
    }

    pub const fn height(&self) -> i32 {
        self.bottom - self.top
    }
}

/// Validated initial window geometry ready to apply directly to `ViewportBuilder`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ResolvedViewport {
    pub position_logical: [f32; 2],
    pub inner_size: [f32; 2],
    pub maximized: bool,
}

/// Resolve saved window geometry against currently connected monitors, falling back to
/// a centered position on the primary monitor when absent or off-screen.
pub fn resolve_viewport(
    saved: Option<&WindowState>,
    monitors: &[MonitorWorkArea],
    scale_factor: f32,
) -> ResolvedViewport {
    let scale = if scale_factor.is_finite() && scale_factor > 0.25 {
        scale_factor
    } else {
        1.0
    };

    if let Some(st) = saved
        && st.width.is_finite()
        && st.height.is_finite()
        && st.width >= MIN_WINDOW_WIDTH
        && st.height >= MIN_WINDOW_HEIGHT
    {
        let win_w_px = (st.width * scale).round() as i32;
        let win_h_px = (st.height * scale).round() as i32;
        let titlebar_h_px = (40.0 * scale).round() as i32;

        if let Some(mon) =
            find_containing_monitor(monitors, st.x_px, st.y_px, win_w_px, titlebar_h_px)
        {
            let max_w = ((mon.width() as f32) / scale).max(MIN_WINDOW_WIDTH);
            let max_h =
                (((mon.height() - titlebar_h_px).max(120) as f32) / scale).max(MIN_WINDOW_HEIGHT);
            let width = st.width.clamp(MIN_WINDOW_WIDTH, max_w);
            let height = st.height.clamp(MIN_WINDOW_HEIGHT, max_h);

            // Ensure the window is still reasonably reachable even if slightly overhanging.
            let _ = win_h_px;
            return ResolvedViewport {
                position_logical: [st.x_px as f32 / scale, st.y_px as f32 / scale],
                inner_size: [width, height],
                maximized: st.maximized,
            };
        }
    }

    let primary = monitors
        .iter()
        .find(|m| m.is_primary)
        .or_else(|| monitors.first())
        .copied()
        .unwrap_or(MonitorWorkArea {
            left: 0,
            top: 0,
            right: (1920.0 * scale) as i32,
            bottom: (1080.0 * scale) as i32,
            is_primary: true,
        });

    let titlebar_px = (32.0 * scale).round() as i32;
    let max_w = ((primary.width() as f32) / scale).max(MIN_WINDOW_WIDTH);
    let max_h = (((primary.height() - titlebar_px).max(120) as f32) / scale).max(MIN_WINDOW_HEIGHT);
    let width = DEFAULT_WINDOW_WIDTH.min(max_w);
    let height = DEFAULT_WINDOW_HEIGHT.min(max_h);

    let outer_w_px = (width * scale).round() as i32;
    let outer_h_px = (height * scale).round() as i32 + titlebar_px;
    let cx_px = primary.left + ((primary.width() - outer_w_px) / 2).max(0);
    let cy_px = primary.top + ((primary.height() - outer_h_px) / 2).max(0);

    ResolvedViewport {
        position_logical: [cx_px as f32 / scale, cy_px as f32 / scale],
        inner_size: [width, height],
        maximized: false,
    }
}

fn find_containing_monitor(
    monitors: &[MonitorWorkArea],
    x_px: i32,
    y_px: i32,
    win_w_px: i32,
    titlebar_h_px: i32,
) -> Option<MonitorWorkArea> {
    let min_visible_w = 120.min(win_w_px / 2).max(40);
    let min_visible_h = 24;

    let mut best: Option<(i64, MonitorWorkArea)> = None;
    for &mon in monitors {
        // Titlebar top must not be hidden above the monitor's top edge.
        if y_px < mon.top - 8 {
            continue;
        }
        let overlap_w = (x_px + win_w_px).min(mon.right) - x_px.max(mon.left);
        let overlap_h = (y_px + titlebar_h_px).min(mon.bottom) - y_px.max(mon.top);
        if overlap_w >= min_visible_w && overlap_h >= min_visible_h {
            let area = i64::from(overlap_w) * i64::from(overlap_h);
            if best.is_none_or(|(best_area, _)| area > best_area) {
                best = Some((area, mon));
            }
        }
    }
    best.map(|(_, mon)| mon)
}

/// Query connected Windows monitor work areas and primary DPI scale factor prior to window creation.
#[cfg(target_os = "windows")]
pub fn query_monitors_and_scale() -> (Vec<MonitorWorkArea>, f32) {
    use std::ffi::c_void;

    #[repr(C)]
    #[derive(Default, Clone, Copy)]
    struct Rect {
        left: i32,
        top: i32,
        right: i32,
        bottom: i32,
    }

    #[repr(C)]
    struct MonitorInfo {
        cb_size: u32,
        rc_monitor: Rect,
        rc_work: Rect,
        dw_flags: u32,
    }

    const MONITORINFOF_PRIMARY: u32 = 1;
    // DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2 = (DPI_AWARENESS_CONTEXT)-4
    const PER_MONITOR_AWARE_V2: isize = -4;

    #[link(name = "user32")]
    unsafe extern "system" {
        fn SetProcessDpiAwarenessContext(value: isize) -> i32;
        fn GetDpiForSystem() -> u32;
        fn EnumDisplayMonitors(
            hdc: *mut c_void,
            lprc_clip: *const Rect,
            lpfn_enum: unsafe extern "system" fn(*mut c_void, *mut c_void, *mut Rect, isize) -> i32,
            dw_data: isize,
        ) -> i32;
        fn GetMonitorInfoW(hmonitor: *mut c_void, lpmi: *mut MonitorInfo) -> i32;
    }

    unsafe extern "system" fn enum_cb(
        hmonitor: *mut c_void,
        _hdc: *mut c_void,
        _rect: *mut Rect,
        dw_data: isize,
    ) -> i32 {
        let monitors = unsafe { &mut *(dw_data as *mut Vec<MonitorWorkArea>) };
        let mut info = MonitorInfo {
            cb_size: std::mem::size_of::<MonitorInfo>() as u32,
            rc_monitor: Rect::default(),
            rc_work: Rect::default(),
            dw_flags: 0,
        };
        if unsafe { GetMonitorInfoW(hmonitor, &mut info) } != 0 {
            monitors.push(MonitorWorkArea {
                left: info.rc_work.left,
                top: info.rc_work.top,
                right: info.rc_work.right,
                bottom: info.rc_work.bottom,
                is_primary: (info.dw_flags & MONITORINFOF_PRIMARY) != 0,
            });
        }
        1
    }

    let mut monitors: Vec<MonitorWorkArea> = Vec::new();
    let scale = unsafe {
        let _ = SetProcessDpiAwarenessContext(PER_MONITOR_AWARE_V2);
        let dpi = GetDpiForSystem();
        let ptr = (&mut monitors as *mut Vec<MonitorWorkArea>) as isize;
        let _ = EnumDisplayMonitors(std::ptr::null_mut(), std::ptr::null(), enum_cb, ptr);
        if dpi >= 48 { dpi as f32 / 96.0 } else { 1.0 }
    };

    (monitors, scale)
}

#[cfg(not(target_os = "windows"))]
pub fn query_monitors_and_scale() -> (Vec<MonitorWorkArea>, f32) {
    (Vec::new(), 1.0)
}

/// Configure `wgpu` for reliable Windows 10/11 live resizing (including hybrid-GPU laptops
/// and headless/VM WARP environments): use native DirectX 12, prefer the display-attached
/// integrated GPU (`LowPower`), use low-latency surface queueing, and recover cleanly from
/// `Outdated` or `Timeout` swapchain states.
pub fn windows_wgpu_configuration() -> eframe::WgpuConfiguration {
    use std::sync::Arc;

    use eframe::egui_wgpu::{SurfaceConfig, SurfaceErrorAction, WgpuSetup, WgpuSetupCreateNew};
    use eframe::wgpu;

    let mut create_new = WgpuSetupCreateNew::without_display_handle();
    if cfg!(target_os = "windows") {
        create_new.instance_descriptor.backends =
            wgpu::Backends::from_env().unwrap_or(wgpu::Backends::DX12);
    }
    create_new.power_preference =
        wgpu::PowerPreference::from_env().unwrap_or(wgpu::PowerPreference::LowPower);

    eframe::WgpuConfiguration {
        surface: SurfaceConfig::LOW_LATENCY,
        wgpu_setup: WgpuSetup::CreateNew(create_new),
        on_surface_status: Arc::new(|status| match status {
            wgpu::CurrentSurfaceTexture::Outdated | wgpu::CurrentSurfaceTexture::Timeout => {
                SurfaceErrorAction::Reconfigure
            }
            wgpu::CurrentSurfaceTexture::Lost => SurfaceErrorAction::RecreateSurface,
            wgpu::CurrentSurfaceTexture::Occluded => SurfaceErrorAction::SkipFrame,
            _ => SurfaceErrorAction::SkipFrame,
        }),
    }
}

/// Extract a Win32 HWND (as `isize`) from a `raw_window_handle::HasWindowHandle` implementor.
#[cfg(target_os = "windows")]
pub fn win32_hwnd(provider: &impl raw_window_handle::HasWindowHandle) -> Option<isize> {
    let handle = provider.window_handle().ok()?;
    match handle.as_raw() {
        raw_window_handle::RawWindowHandle::Win32(h) => Some(h.hwnd.get()),
        _ => None,
    }
}

#[cfg(not(target_os = "windows"))]
pub fn win32_hwnd(_provider: &impl raw_window_handle::HasWindowHandle) -> Option<isize> {
    None
}

/// Toggle `DWMWA_CLOAK` on Windows so DWM does not composite the window until initial
/// placement, DPI scaling, titlebar theme, and the first GPU frame have settled.
#[cfg(target_os = "windows")]
pub fn set_window_cloaked(hwnd: isize, cloaked: bool) -> bool {
    use std::ffi::c_void;

    const DWMWA_CLOAK: u32 = 13;

    #[link(name = "dwmapi")]
    unsafe extern "system" {
        fn DwmSetWindowAttribute(
            hwnd: *mut c_void,
            dw_attribute: u32,
            pv_attribute: *const c_void,
            cb_attribute: u32,
        ) -> i32;
    }

    let val: i32 = i32::from(cloaked);
    unsafe {
        DwmSetWindowAttribute(
            hwnd as *mut c_void,
            DWMWA_CLOAK,
            (&raw const val).cast::<c_void>(),
            std::mem::size_of::<i32>() as u32,
        ) >= 0
    }
}

#[cfg(not(target_os = "windows"))]
pub fn set_window_cloaked(_hwnd: isize, _cloaked: bool) -> bool {
    false
}

#[cfg(test)]
mod tests {
    use super::*;

    fn dual_monitors() -> Vec<MonitorWorkArea> {
        vec![
            MonitorWorkArea {
                left: -1920,
                top: 0,
                right: 0,
                bottom: 1040,
                is_primary: false,
            },
            MonitorWorkArea {
                left: 0,
                top: 0,
                right: 1920,
                bottom: 1040,
                is_primary: true,
            },
        ]
    }

    #[test]
    fn first_launch_centers_on_primary_monitor() {
        let mons = dual_monitors();
        let res = resolve_viewport(None, &mons, 1.0);
        assert!(!res.maximized);
        assert_eq!(
            res.inner_size,
            [DEFAULT_WINDOW_WIDTH, DEFAULT_WINDOW_HEIGHT]
        );
        assert_eq!(res.position_logical[0], (1920.0 - 740.0) / 2.0);
        assert!(res.position_logical[1] > 100.0 && res.position_logical[1] < 400.0);
    }

    #[test]
    fn valid_saved_state_on_secondary_negative_monitor_is_restored() {
        let mons = dual_monitors();
        let saved = WindowState {
            x_px: -1200,
            y_px: 140,
            width: 960.0,
            height: 620.0,
            maximized: true,
        };
        let res = resolve_viewport(Some(&saved), &mons, 1.25);
        assert!(res.maximized);
        assert_eq!(res.inner_size, [960.0, 620.0]);
        assert!((res.position_logical[0] - (-1200.0 / 1.25)).abs() < 1e-3);
        assert!((res.position_logical[1] - (140.0 / 1.25)).abs() < 1e-3);
    }

    #[test]
    fn disconnected_monitor_position_falls_back_to_primary_center() {
        let single = vec![MonitorWorkArea {
            left: 0,
            top: 0,
            right: 1920,
            bottom: 1040,
            is_primary: true,
        }];
        let offscreen = WindowState {
            x_px: 2600,
            y_px: 200,
            width: 900.0,
            height: 600.0,
            maximized: false,
        };
        let res = resolve_viewport(Some(&offscreen), &single, 1.0);
        assert_eq!(
            res.inner_size,
            [DEFAULT_WINDOW_WIDTH, DEFAULT_WINDOW_HEIGHT]
        );
        assert_eq!(res.position_logical[0], (1920.0 - 740.0) / 2.0);
    }
}
