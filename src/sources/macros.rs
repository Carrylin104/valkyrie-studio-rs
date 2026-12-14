//! Windows macro executor (hotkeys, lock screen, URLs, apps) and sanctioned UAC Myth.Cool closer.

use std::path::Path;
use std::thread;
use std::time::Duration;

use windows::core::PCWSTR;
use windows::Win32::Foundation::HWND;
use windows::Win32::System::Shutdown::LockWorkStation;
use windows::Win32::UI::Input::KeyboardAndMouse::{keybd_event, KEYEVENTF_KEYUP};
use windows::Win32::UI::Shell::ShellExecuteW;
use windows::Win32::UI::WindowsAndMessaging::{SW_HIDE, SW_SHOWNORMAL};

use crate::driver::hid_io::to_wide_null;

fn vk_for_token(tok: &str) -> Option<u8> {
    let code = match tok {
        "ctrl" | "control" => 0x11,
        "shift" => 0x10,
        "alt" => 0x12,
        "win" | "lwin" => 0x5B,
        "tab" => 0x09,
        "enter" => 0x0D,
        "esc" => 0x1B,
        "space" => 0x20,
        "left" => 0x25,
        "up" => 0x26,
        "right" => 0x27,
        "down" => 0x28,
        "prtsc" | "printscreen" => 0x2C,
        "f1" => 0x70,
        "f2" => 0x71,
        "f3" => 0x72,
        "f4" => 0x73,
        "f5" => 0x74,
        "f6" => 0x75,
        "f7" => 0x76,
        "f8" => 0x77,
        "f9" => 0x78,
        "f10" => 0x79,
        "f11" => 0x7A,
        "f12" => 0x7B,
        s if s.len() == 1 => {
            let b = s.as_bytes()[0].to_ascii_uppercase();
            if b.is_ascii_alphanumeric() {
                b
            } else {
                return None;
            }
        }
        _ => return None,
    };
    Some(code)
}

pub fn send_hotkey(combo: &str) -> bool {
    let mut codes = Vec::new();
    for part in combo.split('+') {
        let t = part.trim().to_ascii_lowercase();
        if t.is_empty() {
            continue;
        }
        match vk_for_token(&t) {
            Some(c) => codes.push(c),
            None => return false,
        }
    }
    if codes.is_empty() {
        return false;
    }
    unsafe {
        for &c in &codes {
            keybd_event(c, 0, Default::default(), 0);
            thread::sleep(Duration::from_millis(15));
        }
        for &c in codes.iter().rev() {
            keybd_event(c, 0, KEYEVENTF_KEYUP, 0);
            thread::sleep(Duration::from_millis(15));
        }
    }
    true
}

pub fn shell_open(verb: &str, file: &str, params: Option<&str>, hidden: bool) -> bool {
    let w_verb = to_wide_null(verb);
    let w_file = to_wide_null(file);
    let w_params = params.map(to_wide_null);
    let p_ptr = w_params
        .as_ref()
        .map(|v| PCWSTR(v.as_ptr()))
        .unwrap_or(PCWSTR::null());
    let ret = unsafe {
        ShellExecuteW(
            HWND::default(),
            PCWSTR(w_verb.as_ptr()),
            PCWSTR(w_file.as_ptr()),
            p_ptr,
            PCWSTR::null(),
            if hidden { SW_HIDE } else { SW_SHOWNORMAL },
        )
    };
    (ret.0 as isize) > 32
}

pub fn execute_macro_action(action: &str) -> String {
    if let Some(combo) = action.strip_prefix("hotkey:") {
        let combo = combo.trim();
        if combo.eq_ignore_ascii_case("win+l") {
            let ok = unsafe { LockWorkStation().is_ok() };
            return if ok {
                "已锁屏".into()
            } else {
                "锁屏失败".into()
            };
        }
        return if send_hotkey(combo) {
            format!("已触发快捷键 {combo}")
        } else {
            format!("无效快捷键 {combo}")
        };
    }

    if let Some(url) = action.strip_prefix("url:") {
        let url = url.trim();
        if url.starts_with("http://") || url.starts_with("https://") {
            shell_open("open", url, None, false);
            return "已打开网址".into();
        }
        return "无效网址".into();
    }

    if let Some(target) = action.strip_prefix("app:") {
        let target = target.trim().trim_matches('"');
        if target.is_empty() {
            return "应用路径为空".into();
        }
        let ok = shell_open("open", target, None, false);
        let name = Path::new(target)
            .file_name()
            .and_then(|s| s.to_str())
            .unwrap_or(target);
        return if ok {
            format!("已启动 {name}")
        } else {
            format!("启动失败: {name}")
        };
    }

    String::new()
}
