//! 开机自启：HKCU\Software\Microsoft\Windows\CurrentVersion\Run

use core::ptr::null_mut;

use crate::wide;
use crate::win::*;

const VALUE_NAME: &str = "LiteOSD";
const RUN_KEY: &str = "Software\\Microsoft\\Windows\\CurrentVersion\\Run";

pub fn is_enabled() -> bool {
    unsafe {
        let key = wide(RUN_KEY);
        let name = wide(VALUE_NAME);
        let status = RegGetValueW(
            HKEY_CURRENT_USER,
            key.as_ptr(),
            name.as_ptr(),
            RRF_RT_REG_SZ,
            null_mut(),
            null_mut(),
            null_mut(),
        );
        status == ERROR_SUCCESS
    }
}

pub fn set_enabled(enable: bool) -> bool {
    unsafe {
        let key = wide(RUN_KEY);
        let name = wide(VALUE_NAME);
        let mut hkey: HANDLE = null_mut();
        if RegOpenKeyExW(HKEY_CURRENT_USER, key.as_ptr(), 0, KEY_SET_VALUE, &mut hkey) != ERROR_SUCCESS {
            return false;
        }
        let ok = if enable {
            let mut buf = [0u16; 1024];
            let n = GetModuleFileNameW(null_mut(), buf.as_mut_ptr(), buf.len() as u32) as usize;
            if n == 0 || n >= buf.len() {
                false
            } else {
                let path = String::from_utf16_lossy(&buf[..n]);
                let data: Vec<u16> = format!("\"{path}\"").encode_utf16().chain(core::iter::once(0)).collect();
                RegSetValueExW(
                    hkey,
                    name.as_ptr(),
                    0,
                    REG_SZ,
                    data.as_ptr() as *const u8,
                    (data.len() * 2) as u32,
                ) == ERROR_SUCCESS
            }
        } else {
            let status = RegDeleteValueW(hkey, name.as_ptr());
            status == ERROR_SUCCESS || status == ERROR_FILE_NOT_FOUND
        };
        RegCloseKey(hkey);
        ok
    }
}
