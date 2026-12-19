//! 持久化设置：HKCU\Software\LiteOSD

use core::ffi::c_void;
use core::ptr::null_mut;

use crate::wide;
use crate::win::*;

const KEY: &str = "Software\\LiteOSD";
const V_LAST_HASEE: &str = "LastHaseeMode";
const V_LAST_MODE_LEGACY: &str = "LastMode";
const V_LAST_LENOVO: &str = "LastLenovoMode";
const V_LAST_OC: &str = "LastOc";
const V_LAST_FAN_FULL: &str = "LastFanFull";
const V_LANG: &str = "Lang";

fn get_dword(value_name: &str) -> Option<u32> {
    unsafe {
        let key = wide(KEY);
        let name = wide(value_name);
        let mut value: u32 = 0;
        let mut size = 4u32;
        let mut kind = 0u32;
        let status = RegGetValueW(
            HKEY_CURRENT_USER,
            key.as_ptr(),
            name.as_ptr(),
            RRF_RT_REG_DWORD,
            &mut kind,
            &mut value as *mut u32 as *mut c_void,
            &mut size,
        );
        if status == ERROR_SUCCESS {
            Some(value)
        } else {
            None
        }
    }
}

fn set_dword(value_name: &str, value: u32) {
    unsafe {
        let key = wide(KEY);
        let name = wide(value_name);
        let mut hkey: HANDLE = null_mut();
        let status = RegCreateKeyExW(
            HKEY_CURRENT_USER,
            key.as_ptr(),
            0,
            core::ptr::null(),
            0,
            KEY_SET_VALUE,
            core::ptr::null(),
            &mut hkey,
            null_mut(),
        );
        if status != ERROR_SUCCESS {
            return;
        }
        RegSetValueExW(hkey, name.as_ptr(), 0, REG_DWORD, &value as *const u32 as *const u8, 4);
        RegCloseKey(hkey);
    }
}

/// 神舟性能模式（1=办公 2=游戏 3=狂暴），兼容 1.2.0 的 LastMode。
pub fn load_hasee_mode() -> Option<u8> {
    let v = get_dword(V_LAST_HASEE).or_else(|| get_dword(V_LAST_MODE_LEGACY))?;
    if (1..=3).contains(&v) {
        Some(v as u8)
    } else {
        None
    }
}

pub fn save_hasee_mode(mode: u8) {
    if (1..=3).contains(&mode) {
        set_dword(V_LAST_HASEE, mode as u32);
    }
}

/// 联想性能模式（1=安静 2=均衡 3=性能 4=自定义）。
pub fn load_lenovo_mode() -> Option<u8> {
    let v = get_dword(V_LAST_LENOVO)?;
    if (1..=4).contains(&v) {
        Some(v as u8)
    } else {
        None
    }
}

pub fn save_lenovo_mode(mode: u8) {
    if (1..=4).contains(&mode) {
        set_dword(V_LAST_LENOVO, mode as u32);
    }
}

pub fn load_oc() -> Option<bool> {
    get_dword(V_LAST_OC).map(|v| v != 0)
}

pub fn save_oc(on: bool) {
    set_dword(V_LAST_OC, if on { 1 } else { 0 });
}

/// 风扇全速（极客模式的一部分）。
pub fn load_fan_full() -> Option<bool> {
    get_dword(V_LAST_FAN_FULL).map(|v| v != 0)
}

pub fn save_fan_full(on: bool) {
    set_dword(V_LAST_FAN_FULL, if on { 1 } else { 0 });
}

/// 界面语言：false=中文（默认），true=English。
pub fn load_lang() -> Option<bool> {
    get_dword(V_LANG).map(|v| v != 0)
}

pub fn save_lang(en: bool) {
    set_dword(V_LANG, if en { 1 } else { 0 });
}
