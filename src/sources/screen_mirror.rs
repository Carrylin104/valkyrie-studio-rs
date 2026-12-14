//! Fast native Windows GDI monitor, window, and custom-region screen mirror capture.

use std::ffi::c_void;
use std::mem::{size_of, zeroed};

use image::{imageops, Rgb, RgbImage};
use serde::Serialize;
use windows::Win32::Foundation::{BOOL, HWND, LPARAM, RECT};
use windows::Win32::Graphics::Gdi::{
    BitBlt, CreateCompatibleBitmap, CreateCompatibleDC, DeleteDC, DeleteObject,
    EnumDisplayMonitors, GetDC, GetDIBits, ReleaseDC, SelectObject, BITMAPINFO, BITMAPINFOHEADER,
    BI_RGB, DIB_RGB_COLORS, HDC, HMONITOR, SRCCOPY,
};
use windows::Win32::UI::WindowsAndMessaging::{
    EnumWindows, GetSystemMetrics, GetWindowRect, GetWindowTextW, IsWindow, IsWindowVisible,
    SM_CXVIRTUALSCREEN, SM_CYVIRTUALSCREEN, SM_XVIRTUALSCREEN, SM_YVIRTUALSCREEN,
};

use super::media_player::{resize_contain, resize_cover};

#[derive(Debug, Clone, Serialize)]
pub struct WindowItem {
    pub hwnd: isize,
    pub title: String,
    pub rect: [i32; 4],
}

#[derive(Debug, Clone, Serialize)]
pub struct MonitorItem {
    pub index: usize,
    pub label: String,
    pub left: i32,
    pub top: i32,
    pub width: i32,
    pub height: i32,
}

unsafe extern "system" fn enum_windows_proc(hwnd: HWND, lparam: LPARAM) -> BOOL {
    let items = &mut *(lparam.0 as *mut Vec<WindowItem>);
    if IsWindowVisible(hwnd).as_bool() {
        let mut buf = [0u16; 256];
        let len = GetWindowTextW(hwnd, &mut buf);
        if len > 0 {
            let title = String::from_utf16_lossy(&buf[..len as usize])
                .trim()
                .to_string();
            if !title.is_empty() {
                let mut rc: RECT = zeroed();
                if GetWindowRect(hwnd, &mut rc).is_ok() {
                    let w = rc.right - rc.left;
                    let h = rc.bottom - rc.top;
                    if w >= 120 && h >= 80 {
                        items.push(WindowItem {
                            hwnd: hwnd.0 as isize,
                            title: title.chars().take(80).collect(),
                            rect: [rc.left, rc.top, w, h],
                        });
                    }
                }
            }
        }
    }
    BOOL(1) // MUST return TRUE to continue enumeration!
}

pub fn list_visible_windows() -> Vec<WindowItem> {
    let mut items: Vec<WindowItem> = Vec::new();
    unsafe {
        let _ = EnumWindows(
            Some(enum_windows_proc),
            LPARAM(&mut items as *mut _ as isize),
        );
    }
    items.truncate(40);
    items
}

unsafe extern "system" fn enum_monitors_proc(
    _hmon: HMONITOR,
    _hdc: HDC,
    rc: *mut RECT,
    lparam: LPARAM,
) -> BOOL {
    if !rc.is_null() {
        let rects = &mut *(lparam.0 as *mut Vec<RECT>);
        rects.push(*rc);
    }
    BOOL(1)
}

pub fn list_monitors() -> Vec<MonitorItem> {
    let mut out = Vec::new();
    unsafe {
        let vx = GetSystemMetrics(SM_XVIRTUALSCREEN);
        let vy = GetSystemMetrics(SM_YVIRTUALSCREEN);
        let vw = GetSystemMetrics(SM_CXVIRTUALSCREEN).max(1);
        let vh = GetSystemMetrics(SM_CYVIRTUALSCREEN).max(1);
        out.push(MonitorItem {
            index: 0,
            label: "全部显示器合并".into(),
            left: vx,
            top: vy,
            width: vw,
            height: vh,
        });

        let mut rects: Vec<RECT> = Vec::new();
        let _ = EnumDisplayMonitors(
            HDC::default(),
            None,
            Some(enum_monitors_proc),
            LPARAM(&mut rects as *mut _ as isize),
        );
        for (i, r) in rects.into_iter().enumerate() {
            let w = (r.right - r.left).max(1);
            let h = (r.bottom - r.top).max(1);
            out.push(MonitorItem {
                index: i + 1,
                label: format!("显示器 {} ({}×{})", i + 1, w, h),
                left: r.left,
                top: r.top,
                width: w,
                height: h,
            });
        }
    }
    out
}

/// Capture any screen box (`x, y, w, h`) via Win32 GDI `BitBlt` into an `RgbImage`.
fn capture_gdi_box(x: i32, y: i32, w: i32, h: i32) -> Option<RgbImage> {
    if w <= 0 || h <= 0 || w > 16384 || h > 16384 || i64::from(w) * i64::from(h) > 40_000_000 {
        return None;
    }
    unsafe {
        let screen_dc = GetDC(HWND::default());
        if screen_dc.is_invalid() {
            return None;
        }
        let mem_dc = CreateCompatibleDC(screen_dc);
        if mem_dc.is_invalid() {
            let _ = ReleaseDC(HWND::default(), screen_dc);
            return None;
        }
        let bmp = CreateCompatibleBitmap(screen_dc, w, h);
        if bmp.is_invalid() {
            let _ = DeleteDC(mem_dc);
            let _ = ReleaseDC(HWND::default(), screen_dc);
            return None;
        }
        let old = SelectObject(mem_dc, bmp);
        let ok = BitBlt(mem_dc, 0, 0, w, h, screen_dc, x, y, SRCCOPY).is_ok();

        let mut img_opt = None;
        if ok {
            let mut bmi: BITMAPINFO = zeroed();
            bmi.bmiHeader.biSize = size_of::<BITMAPINFOHEADER>() as u32;
            bmi.bmiHeader.biWidth = w;
            bmi.bmiHeader.biHeight = -h; // top-down DIB
            bmi.bmiHeader.biPlanes = 1;
            bmi.bmiHeader.biBitCount = 32;
            bmi.bmiHeader.biCompression = BI_RGB.0;

            let mut bgra = vec![0u8; (w as usize) * (h as usize) * 4];
            let lines = GetDIBits(
                mem_dc,
                bmp,
                0,
                h as u32,
                Some(bgra.as_mut_ptr() as *mut c_void),
                &mut bmi,
                DIB_RGB_COLORS,
            );
            if lines > 0 {
                let mut rgb = vec![0u8; (w as usize) * (h as usize) * 3];
                for (src, dst) in bgra.chunks_exact(4).zip(rgb.chunks_exact_mut(3)) {
                    dst[0] = src[2]; // R
                    dst[1] = src[1]; // G
                    dst[2] = src[0]; // B
                }
                img_opt = RgbImage::from_raw(w as u32, h as u32, rgb);
            }
        }

        let _ = SelectObject(mem_dc, old);
        let _ = DeleteObject(bmp);
        let _ = DeleteDC(mem_dc);
        let _ = ReleaseDC(HWND::default(), screen_dc);
        img_opt
    }
}

pub fn grab_screen_frame(
    target_w: u32,
    target_h: u32,
    hwnd: isize,
    monitor_idx: usize,
    region: &[i32],
    fit_mode: &str,
) -> Option<RgbImage> {
    let mons = list_monitors();
    if mons.is_empty() {
        return None;
    }
    let m = mons.get(monitor_idx)?;
    let (mut x, mut y, mut w, mut h) = (m.left, m.top, m.width, m.height);

    if hwnd != 0 {
        let h_win = HWND(hwnd as *mut _);
        let mut found = false;
        unsafe {
            if IsWindow(h_win).as_bool() && IsWindowVisible(h_win).as_bool() {
                let mut rc: RECT = zeroed();
                if GetWindowRect(h_win, &mut rc).is_ok() {
                    let ww = rc.right - rc.left;
                    let hh = rc.bottom - rc.top;
                    if ww >= 40 && hh >= 40 {
                        found = true;
                        x = rc.left;
                        y = rc.top;
                        w = ww;
                        h = hh;
                    }
                }
            }
        }
        if !found {
            return None;
        }
    } else if region.len() == 4 && region[2] >= 40 && region[3] >= 40 {
        x = region[0];
        y = region[1];
        w = region[2];
        h = region[3];
    }

    let captured = capture_gdi_box(x, y, w, h)?;
    Some(match fit_mode {
        "contain" => {
            let mut canvas = RgbImage::from_pixel(target_w, target_h, Rgb([8, 10, 16]));
            let fg = resize_contain(&captured, target_w, target_h);
            let ox = ((target_w - fg.width()) / 2) as i64;
            let oy = ((target_h - fg.height()) / 2) as i64;
            imageops::overlay(&mut canvas, &fg, ox, oy);
            canvas
        }
        "stretch" => imageops::resize(
            &captured,
            target_w,
            target_h,
            imageops::FilterType::Triangle,
        ),
        _ => resize_cover(&captured, target_w, target_h),
    })
}
