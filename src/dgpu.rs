//! 神舟「独显直连」：读写 UEFI 变量 SaSetup（GUID {72C5E28C-7783-43A1-8767-FAD73FCCAFA4}）。
//! 协议同 Control Center 的 SysInfo.dll：
//!   GetVarible()      = 读 SaSetup，返回 byte[0xb1]（1=独显直连 0=混合）
//!   SetDisGraphics()  = 读 → byte[0xb1]=1, byte[0xb7]=0 → 写回（重启生效）
//!   SetInteGraphics() = 读 → byte[0xb1]=0, byte[0xb7]=0 → 写回（重启生效）
//! 需要管理员权限（SeSystemEnvironmentPrivilege）。

use core::mem::size_of;
use core::ptr::null_mut;

use crate::wide;
use crate::win::*;

const VAR_NAME: &str = "SaSetup";
const VAR_GUID: &str = "{72C5E28C-7783-43A1-8767-FAD73FCCAFA4}";
const VAR_SIZE: usize = 3000;
const OFF_MODE: usize = 0xB1;
const OFF_FLAG: usize = 0xB7;

fn enable_firmware_privilege() -> bool {
    unsafe {
        let mut token: HANDLE = null_mut();
        if OpenProcessToken(GetCurrentProcess(), TOKEN_ADJUST_PRIVILEGES | TOKEN_QUERY, &mut token) == 0 {
            return false;
        }
        let name = wide("SeSystemEnvironmentPrivilege");
        let mut luid = LUID { LowPart: 0, HighPart: 0 };
        let mut ok = false;
        if LookupPrivilegeValueW(core::ptr::null(), name.as_ptr(), &mut luid) != 0 {
            let tp = TOKEN_PRIVILEGES {
                PrivilegeCount: 1,
                Privileges: [LUID_AND_ATTRIBUTES { Luid: luid, Attributes: SE_PRIVILEGE_ENABLED }],
            };
            if AdjustTokenPrivileges(token, 0, &tp, 0, null_mut(), null_mut()) != 0 {
                // AdjustTokenPrivileges 返回 TRUE 但并非所有特权都分配成功时 GetLastError 非 0
                ok = GetLastError() == ERROR_SUCCESS;
            }
        }
        CloseHandle(token);
        ok
    }
}

/// 读取 UEFI 变量原始数据；大小超过初始缓冲时自动扩大重试。
fn read_var_raw() -> Option<Vec<u8>> {
    unsafe {
        let name = wide(VAR_NAME);
        let guid = wide(VAR_GUID);
        let mut size = VAR_SIZE;
        for _ in 0..3 {
            let mut buf = vec![0u8; size];
            let n = GetFirmwareEnvironmentVariableW(
                name.as_ptr(),
                guid.as_ptr(),
                buf.as_mut_ptr() as *mut core::ffi::c_void,
                size as u32,
            ) as usize;
            if n > 0 {
                buf.truncate(n);
                return Some(buf);
            }
            if GetLastError() != 122 {
                break;
            }
            size = (size * 2).max(8192);
        }
        None
    }
}

/// 提升当前（应已提权的）进程写入独显直连设置，并回读校验。
pub fn apply(on: bool) -> bool {
    if !enable_firmware_privilege() {
        return false;
    }
    let Some(mut buf) = read_var_raw() else {
        return false;
    };
    if buf.len() <= OFF_FLAG {
        return false;
    }
    buf[OFF_MODE] = if on { 1 } else { 0 };
    buf[OFF_FLAG] = 0;
    unsafe {
        let name = wide(VAR_NAME);
        let guid = wide(VAR_GUID);
        if SetFirmwareEnvironmentVariableW(
            name.as_ptr(),
            guid.as_ptr(),
            buf.as_ptr() as *const core::ffi::c_void,
            buf.len() as u32,
        ) == 0
        {
            return false;
        }
    }
    read_var_raw().map(|b| b.len() > OFF_MODE && (b[OFF_MODE] != 0) == on).unwrap_or(false)
}

fn device_id_contains(dd: &DISPLAY_DEVICEW, pat: &str) -> bool {
    let raw = &dd.DeviceID;
    let len = raw.iter().position(|&c| c == 0).unwrap_or(raw.len());
    let s = String::from_utf16_lossy(&raw[..len]);
    s.to_ascii_uppercase().contains(pat)
}

/// 无管理员权限时的状态推断：当前会话中若枚举到 Intel/AMD 核显适配器则为混合输出，
/// 只有 NVIDIA 适配器驱动显示则为独显直连。
pub fn state_display() -> Option<bool> {
    unsafe {
        let mut has_igpu = false;
        let mut has_nv = false;
        for i in 0..24u32 {
            let mut dd: DISPLAY_DEVICEW = core::mem::zeroed();
            dd.cb = size_of::<DISPLAY_DEVICEW>() as u32;
            if EnumDisplayDevicesW(core::ptr::null(), i, &mut dd, 0) == 0 {
                break;
            }
            // 只统计 PCI 总线上的物理显卡，忽略虚拟显示适配器
            let id = &dd.DeviceID;
            let len = id.iter().position(|&c| c == 0).unwrap_or(id.len());
            let id_str = String::from_utf16_lossy(&id[..len]).to_ascii_uppercase();
            if !id_str.starts_with("PCI\\VEN_") {
                continue;
            }
            if device_id_contains(&dd, "VEN_10DE") {
                has_nv = true;
            } else if device_id_contains(&dd, "VEN_8086") || device_id_contains(&dd, "VEN_1002") {
                has_igpu = true;
            }
        }
        if has_igpu {
            Some(false)
        } else if has_nv {
            Some(true)
        } else {
            None
        }
    }
}
