//! 联想 ITS 性能模式（LenovoProcessManagement 调度服务，ThinkBook / IdeaPad / YOGA 等非拯救者机型）：
//! 读取：HKLM\SYSTEM\CurrentControlSet\Services\LenovoProcessManagement\Performance\PowerSlider
//!       （Version ≥ 8192 时看 ITS_FN_Capability bit 0x10 选择 ITS_CurrentSettingV / ITS_CurrentSetting）
//! 写入：向 LenovoProcessManagement 服务发送自定义控制码（需管理员，走提权辅助进程）。
//! 内部档位与拯救者 WMI 保持同一套编号：1=安静 2=智能(自动)/均衡 3=性能 4=极客。

use core::ffi::c_void;
use core::ptr::null_mut;
use std::time::Duration;

use crate::wide;
use crate::win::*;

const SVC_NAME: &str = "LenovoProcessManagement";
const KEY: &str = "SYSTEM\\CurrentControlSet\\Services\\LenovoProcessManagement\\Performance\\PowerSlider";
const V_VERSION: &str = "Version";
const V_FN_CAP: &str = "ITS_FN_Capability";
const V_CUR: &str = "ITS_CurrentSetting";
const V_CUR_V: &str = "ITS_CurrentSettingV";
const DISPATCHER_VERSION_3: u32 = 8192;
const FN_CAP_VERSIONED: u32 = 0x10;

// 服务控制码（对照 LLT ITSModeServiceControlMessage）
const CMD_AUTO: u32 = 163;
const CMD_COOL: u32 = 164;
const CMD_PERF: u32 = 165;
const CMD_GEEK: u32 = 172;

fn read_dword(name: &str) -> Option<u32> {
    unsafe {
        let sub = wide(KEY);
        let val = wide(name);
        let mut out: u32 = 0;
        let mut size = 4u32;
        let st = RegGetValueW(
            HKEY_LOCAL_MACHINE,
            sub.as_ptr(),
            val.as_ptr(),
            RRF_RT_REG_DWORD,
            null_mut(),
            &mut out as *mut u32 as *mut c_void,
            &mut size,
        );
        if st == ERROR_SUCCESS {
            Some(out)
        } else {
            None
        }
    }
}

fn service_running() -> bool {
    unsafe {
        let scm = OpenSCManagerW(null_mut(), null_mut(), SC_MANAGER_CONNECT);
        if scm.is_null() {
            return false;
        }
        let name = wide(SVC_NAME);
        let svc = OpenServiceW(scm, name.as_ptr(), SERVICE_QUERY_STATUS);
        let mut running = false;
        if !svc.is_null() {
            let mut st: SERVICE_STATUS = core::mem::zeroed();
            running = QueryServiceStatus(svc, &mut st) != 0 && st.dwCurrentState == SERVICE_RUNNING;
            CloseServiceHandle(svc);
        }
        CloseServiceHandle(scm);
        running
    }
}

/// 本机是否走联想 ITS 调度服务（非拯救者机型）。
pub fn available() -> bool {
    let Some(ver) = read_dword(V_VERSION) else {
        return false;
    };
    ver >= DISPATCHER_VERSION_3 && read_dword(V_FN_CAP).is_some() && service_running()
}

fn map_raw(raw: u32) -> Option<u8> {
    match raw {
        0 => Some(2),
        1 => Some(1),
        3 => Some(3),
        4 => Some(4),
        _ => None,
    }
}

fn control_code(mode: u8) -> Option<u32> {
    match mode {
        1 => Some(CMD_COOL),
        2 => Some(CMD_AUTO),
        3 => Some(CMD_PERF),
        4 => Some(CMD_GEEK),
        _ => None,
    }
}

/// 读取当前 ITS 模式（内部编号 1..4）。
pub fn get_mode() -> Option<u8> {
    let cap = read_dword(V_FN_CAP).unwrap_or(0);
    let use_versioned = cap & FN_CAP_VERSIONED != 0;
    let first = read_dword(if use_versioned { V_CUR_V } else { V_CUR });
    let raw = first.or_else(|| read_dword(if use_versioned { V_CUR } else { V_CUR_V }))?;
    map_raw(raw)
}

fn send_control(code: u32) -> bool {
    unsafe {
        let scm = OpenSCManagerW(null_mut(), null_mut(), SC_MANAGER_CONNECT);
        if scm.is_null() {
            return false;
        }
        let name = wide(SVC_NAME);
        let svc = OpenServiceW(scm, name.as_ptr(), SERVICE_USER_DEFINED_CONTROL);
        if svc.is_null() {
            CloseServiceHandle(scm);
            return false;
        }
        let mut st: SERVICE_STATUS = core::mem::zeroed();
        let ok = ControlService(svc, code, &mut st) != 0;
        CloseServiceHandle(svc);
        CloseServiceHandle(scm);
        ok
    }
}

/// 切换 ITS 模式并回读校验；仅在提权辅助进程中调用。
pub fn apply(mode: u8) -> bool {
    let Some(code) = control_code(mode) else {
        return false;
    };
    let prev = get_mode();
    if prev == Some(mode) {
        return true;
    }
    if !send_control(code) {
        return false;
    }
    for _ in 0..15 {
        std::thread::sleep(Duration::from_millis(200));
        if get_mode() == Some(mode) {
            return true;
        }
    }
    // 回读失败：尽力恢复原档位
    if let Some(p) = prev.and_then(control_code) {
        let _ = send_control(p);
    }
    false
}
