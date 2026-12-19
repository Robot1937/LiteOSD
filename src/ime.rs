//! 输入法中英文状态探测：读前台窗口的键盘布局与默认 IME 窗口的状态。
//! 只跨进程向 IME 窗口发 WM_IME_CONTROL，不向本进程加载输入法/TSF。

use core::ffi::c_void;
use core::ptr::null_mut;
use std::sync::OnceLock;

use crate::win::*;

type FnImmGetDefaultIMEWnd = unsafe extern "system" fn(HWND) -> HWND;

static API: OnceLock<Option<FnImmGetDefaultIMEWnd>> = OnceLock::new();

fn default_ime_window(fg: HWND) -> Option<HWND> {
    let f = API.get_or_init(|| unsafe {
        let name = crate::wide("imm32.dll");
        let lib = LoadLibraryW(name.as_ptr());
        if lib.is_null() {
            return None;
        }
        let p = GetProcAddress(lib, b"ImmGetDefaultIMEWnd\0".as_ptr());
        if p.is_null() {
            None
        } else {
            Some(core::mem::transmute::<*const c_void, FnImmGetDefaultIMEWnd>(p))
        }
    });
    let wnd = (*f)?;
    let wnd = unsafe { wnd(fg) };
    if wnd.is_null() {
        None
    } else {
        Some(wnd)
    }
}

/// 当前前台窗口输入法是否中文模式：Some(true)=中文，Some(false)=英文，None=无法判断。
pub fn query_chinese() -> Option<bool> {
    unsafe {
        let fg = GetForegroundWindow();
        if fg.is_null() {
            return None;
        }
        let tid = GetWindowThreadProcessId(fg, null_mut());
        if tid == 0 {
            return None;
        }
        let hkl = GetKeyboardLayout(tid) as usize;
        let lang = (hkl & 0xFFFF) as u16;
        // 非中文键盘布局（英文 / 其他语言）直接视为英文
        if !matches!(lang, 0x0804 | 0x0404 | 0x0C04 | 0x1004) {
            return Some(false);
        }
        let ime = default_ime_window(fg)?;
        let mut result: usize = 0;
        let ok = SendMessageTimeoutW(
            ime,
            WM_IME_CONTROL,
            IMC_GETCONVERSIONMODE,
            0,
            SMTO_ABORTIFHUNG,
            100,
            &mut result,
        );
        if ok == 0 {
            return None;
        }
        // IME_CMODE_NATIVE (0x1)：中文输入
        Some((result & 1) != 0)
    }
}
