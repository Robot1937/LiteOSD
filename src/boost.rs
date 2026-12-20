//! 后台服务压制：手动开启后由提权辅助进程暂停若干可牺牲系统服务，关闭/退出时恢复。
//! 账本落盘，异常退出后下次提权辅助启动会先恢复残留项；重启后账本按开机时间自动失效。

use core::ptr::null_mut;
use std::fs;
use std::path::PathBuf;
use std::time::{Duration, Instant};

use crate::wide;
use crate::win::*;

const STOP_EVENT: &str = "Local\\LiteOSD_BoostStop";
const READY_EVENT: &str = "Local\\LiteOSD_BoostReady";
const HOST_MUTEX: &str = "Local\\LiteOSD_BoostHost";
pub const HOST_ARG_PREFIX: &str = "--elev-boost-host=";

// 仅保留 Pavise 可选服务清单中无相互依赖、不涉及打印链的 5 项
const SERVICES: &[&str] = &["WSearch", "WMPNetworkSvc", "MapsBroker", "DiagTrack", "RetailDemo"];

const READY_TIMEOUT_MS: u32 = 20000;
const STOP_WAIT_MS: u32 = 3000;
const START_WAIT_MS: u32 = 8000;

pub enum StartResult {
    Ok(HANDLE),
    NeedAdmin,
    Failed,
}

fn data_dir() -> Option<PathBuf> {
    let base = std::env::var_os("LOCALAPPDATA")?;
    let dir = PathBuf::from(base).join("LiteOSD");
    fs::create_dir_all(&dir).ok()?;
    Some(dir)
}

fn ledger_path() -> Option<PathBuf> {
    data_dir().map(|d| d.join("service_ledger.txt"))
}

fn status_path() -> Option<PathBuf> {
    data_dir().map(|d| d.join("boost_status.txt"))
}

fn read_status() -> Option<String> {
    fs::read_to_string(status_path()?).ok().map(|s| s.trim().to_string())
}

fn write_status(text: &str) {
    let Some(p) = status_path() else { return };
    let tmp = p.with_extension("tmp");
    if fs::write(&tmp, text).is_ok() {
        let _ = fs::rename(&tmp, &p);
    }
}

fn open_event(name: &str, access: u32) -> HANDLE {
    let w = wide(name);
    unsafe { OpenEventW(access, 0, w.as_ptr()) }
}

/// 主进程（普通权限）拉起提权辅助进程，等待其完成第一轮暂停。
pub fn launch() -> StartResult {
    unsafe {
        let stop_w = wide(STOP_EVENT);
        let ready_w = wide(READY_EVENT);
        let stop_ev = CreateEventW(null_mut(), 1, 0, stop_w.as_ptr());
        if stop_ev.is_null() {
            return StartResult::Failed;
        }
        let ready_ev = CreateEventW(null_mut(), 1, 0, ready_w.as_ptr());
        if ready_ev.is_null() {
            CloseHandle(stop_ev);
            return StartResult::Failed;
        }
        ResetEvent(stop_ev);
        ResetEvent(ready_ev);
        if let Some(p) = status_path() {
            let _ = fs::remove_file(p);
        }
        let param = format!("{}{}", HOST_ARG_PREFIX, GetCurrentProcessId());
        let proc = match crate::elevate_spawn(&param) {
            Some(h) => h,
            None => {
                CloseHandle(stop_ev);
                CloseHandle(ready_ev);
                return StartResult::NeedAdmin;
            }
        };
        let handles: [HANDLE; 2] = [ready_ev, proc];
        let r = WaitForMultipleObjects(2, handles.as_ptr(), 0, READY_TIMEOUT_MS);
        if r == WAIT_OBJECT_0 && read_status().as_deref() == Some("ok") {
            CloseHandle(stop_ev);
            CloseHandle(ready_ev);
            return StartResult::Ok(proc);
        }
        // 未就绪或失败：通知辅助进程收尾恢复，避免服务残留停止状态
        SetEvent(stop_ev);
        WaitForSingleObject(proc, 12000);
        CloseHandle(proc);
        CloseHandle(stop_ev);
        CloseHandle(ready_ev);
        if let Some(p) = status_path() {
            let _ = fs::remove_file(p);
        }
        StartResult::Failed
    }
}

/// 通知提权辅助进程恢复服务并退出；返回是否确认恢复成功。
pub fn stop(proc: HANDLE, wait_ms: u32) -> bool {
    if proc.is_null() {
        return true;
    }
    unsafe {
        let ev = open_event(STOP_EVENT, EVENT_MODIFY_STATE | SYNCHRONIZE);
        if !ev.is_null() {
            SetEvent(ev);
            CloseHandle(ev);
        }
        let r = WaitForSingleObject(proc, wait_ms);
        let mut code = 1u32;
        let ok_exit = r == WAIT_OBJECT_0 && GetExitCodeProcess(proc, &mut code) != 0 && code == 0;
        CloseHandle(proc);
        if let Some(p) = status_path() {
            let _ = fs::remove_file(p);
        }
        ok_exit
    }
}

pub fn alive(proc: HANDLE) -> bool {
    if proc.is_null() {
        return false;
    }
    unsafe { WaitForSingleObject(proc, 0) != WAIT_OBJECT_0 }
}

pub fn close(proc: HANDLE) {
    if !proc.is_null() {
        unsafe {
            CloseHandle(proc);
        }
    }
}

/// 提权辅助进程入口（由 `--elev-boost-host=<ppid>` 调用）。
pub fn run_host(ppid: u32) -> i32 {
    unsafe {
        let mname = wide(HOST_MUTEX);
        let mutex = CreateMutexW(null_mut(), 1, mname.as_ptr());
        if mutex.is_null() {
            return 2;
        }
        if GetLastError() == ERROR_ALREADY_EXISTS {
            CloseHandle(mutex);
            return 2;
        }
        let stop_ev = open_event(STOP_EVENT, EVENT_MODIFY_STATE | SYNCHRONIZE);
        let ready_ev = open_event(READY_EVENT, EVENT_MODIFY_STATE | SYNCHRONIZE);
        if stop_ev.is_null() || ready_ev.is_null() {
            drop_handles(null_mut(), stop_ev, ready_ev, mutex);
            return 2;
        }
        let parent = if ppid != 0 {
            OpenProcess(SYNCHRONIZE, 0, ppid)
        } else {
            null_mut()
        };
        let parent_valid = !parent.is_null() && WaitForSingleObject(parent, 0) != WAIT_OBJECT_0;

        // 先结清同一开机内上次异常残留的账本
        let mut ok = restore_ledger(&[]);
        let mut managed: Vec<&'static str> = Vec::new();

        if ok && parent_valid {
            let names = running_candidates();
            if !names.is_empty() {
                if write_ledger(&names) {
                    managed = names.clone();
                    for name in &names {
                        if stop_requested(parent, stop_ev) {
                            break;
                        }
                        stop_service(name);
                    }
                } else {
                    ok = false;
                }
            }
        }

        if ok && parent_valid {
            write_status("ok");
            SetEvent(ready_ev);
            let handles: [HANDLE; 2] = [parent, stop_ev];
            WaitForMultipleObjects(2, handles.as_ptr(), 0, INFINITE);
        }

        let restored = restore_ledger(&managed);
        drop_handles(parent, stop_ev, ready_ev, mutex);
        if ok && restored {
            0
        } else {
            2
        }
    }
}

unsafe fn drop_handles(parent: HANDLE, stop_ev: HANDLE, ready_ev: HANDLE, mutex: HANDLE) {
    if !parent.is_null() {
        CloseHandle(parent);
    }
    if !stop_ev.is_null() {
        CloseHandle(stop_ev);
    }
    if !ready_ev.is_null() {
        CloseHandle(ready_ev);
    }
    if !mutex.is_null() {
        ReleaseMutex(mutex);
        CloseHandle(mutex);
    }
}

fn stop_requested(parent: HANDLE, stop_ev: HANDLE) -> bool {
    unsafe {
        if !parent.is_null() && WaitForSingleObject(parent, 0) == WAIT_OBJECT_0 {
            return true;
        }
        WaitForSingleObject(stop_ev, 0) == WAIT_OBJECT_0
    }
}

/// 以系统启动时间（精确到分钟）标识本次开机，用于重启后丢弃过期账本。
/// 优先取 NtQuerySystemInformation 的精确 BootTime，避免系统时钟校准导致偏差。
fn boot_id() -> u64 {
    unsafe {
        let mut info: SYSTEM_TIMEOFDAY_INFORMATION = core::mem::zeroed();
        let status = NtQuerySystemInformation(
            3,
            &mut info as *mut SYSTEM_TIMEOFDAY_INFORMATION as *mut core::ffi::c_void,
            core::mem::size_of::<SYSTEM_TIMEOFDAY_INFORMATION>() as u32,
            null_mut(),
        );
        if status == 0 && info.BootTime > 0 {
            return (info.BootTime as u64) / 600_000_000;
        }
        let mut ft: u64 = 0;
        GetSystemTimeAsFileTime(&mut ft);
        let up = GetTickCount64().saturating_mul(10_000);
        ft.saturating_sub(up) / 600_000_000
    }
}

fn write_ledger(names: &[&str]) -> bool {
    let Some(p) = ledger_path() else {
        return false;
    };
    let mut text = format!("boot={}\n", boot_id());
    for n in names {
        text.push_str(n);
        text.push('\n');
    }
    let tmp = p.with_extension("tmp");
    if fs::write(&tmp, text).is_err() {
        return false;
    }
    fs::rename(&tmp, &p).is_ok()
}

fn read_ledger() -> Option<(u64, Vec<String>)> {
    let text = fs::read_to_string(ledger_path()?).ok()?;
    let mut lines = text.lines();
    let boot = lines.next()?.strip_prefix("boot=")?.parse::<u64>().ok()?;
    let mut names = Vec::new();
    for line in lines {
        let line = line.trim();
        if !line.is_empty() && SERVICES.iter().any(|s| s.eq_ignore_ascii_case(line)) {
            names.push(line.to_string());
        }
    }
    Some((boot, names))
}

fn clear_ledger() {
    if let Some(p) = ledger_path() {
        let _ = fs::remove_file(p);
    }
}

fn query_state(scm: HANDLE, name: &str) -> Option<u32> {
    unsafe {
        let w = wide(name);
        let svc = OpenServiceW(scm, w.as_ptr(), SERVICE_QUERY_STATUS);
        if svc.is_null() {
            return None;
        }
        let mut st: SERVICE_STATUS = core::mem::zeroed();
        let ok = QueryServiceStatus(svc, &mut st) != 0;
        CloseServiceHandle(svc);
        if ok {
            Some(st.dwCurrentState)
        } else {
            None
        }
    }
}

fn running_candidates() -> Vec<&'static str> {
    let mut out = Vec::new();
    unsafe {
        let scm = OpenSCManagerW(null_mut(), null_mut(), SC_MANAGER_CONNECT);
        if scm.is_null() {
            return out;
        }
        for name in SERVICES {
            if query_state(scm, name) == Some(SERVICE_RUNNING) {
                out.push(*name);
            }
        }
        CloseServiceHandle(scm);
    }
    out
}

fn stop_service(name: &str) {
    unsafe {
        let scm = OpenSCManagerW(null_mut(), null_mut(), SC_MANAGER_CONNECT);
        if scm.is_null() {
            return;
        }
        let w = wide(name);
        let svc = OpenServiceW(scm, w.as_ptr(), SERVICE_QUERY_STATUS | SERVICE_STOP);
        if svc.is_null() {
            CloseServiceHandle(scm);
            return;
        }
        let mut st: SERVICE_STATUS = core::mem::zeroed();
        if QueryServiceStatus(svc, &mut st) != 0
            && st.dwCurrentState == SERVICE_RUNNING
            && ControlService(svc, SERVICE_CONTROL_STOP, &mut st) != 0
        {
            for _ in 0..(STOP_WAIT_MS / 100) {
                std::thread::sleep(Duration::from_millis(100));
                if QueryServiceStatus(svc, &mut st) == 0 {
                    break;
                }
                if st.dwCurrentState == SERVICE_STOPPED || st.dwCurrentState == SERVICE_RUNNING {
                    break;
                }
            }
        }
        CloseServiceHandle(svc);
        CloseServiceHandle(scm);
    }
}

/// 恢复待处理服务：优先依据账本；账本丢失/损坏/跨开机时回退到本进程运行期记录的服务列表。
fn restore_ledger(fallback: &[&str]) -> bool {
    let from_fallback = || -> bool {
        if fallback.is_empty() {
            true
        } else {
            let list: Vec<String> = fallback.iter().map(|s| s.to_string()).collect();
            restore_names(&list)
        }
    };
    let path_exists = ledger_path().map(|p| p.exists()).unwrap_or(false);
    if !path_exists {
        return from_fallback();
    }
    let Some((boot, names)) = read_ledger() else {
        // 账本损坏无法解析，删除以免永久阻塞
        clear_ledger();
        return from_fallback();
    };
    let now = boot_id();
    if boot.abs_diff(now) > 1 || names.is_empty() {
        clear_ledger();
        return from_fallback();
    }
    restore_names(&names)
}

fn restore_names(names: &[String]) -> bool {
    unsafe {
        let scm = OpenSCManagerW(null_mut(), null_mut(), SC_MANAGER_CONNECT);
        if scm.is_null() {
            return false;
        }
        let mut waiting: Vec<String> = Vec::new();
        let mut failed = false;
        for name in names.iter().rev() {
            let w = wide(name);
            let svc = OpenServiceW(scm, w.as_ptr(), SERVICE_QUERY_STATUS | SERVICE_START);
            if svc.is_null() {
                if GetLastError() != ERROR_SERVICE_DOES_NOT_EXIST {
                    failed = true;
                }
                continue;
            }
            let mut st: SERVICE_STATUS = core::mem::zeroed();
            if QueryServiceStatus(svc, &mut st) == 0 {
                failed = true;
                CloseServiceHandle(svc);
                continue;
            }
            let mut state = st.dwCurrentState;
            if state == SERVICE_STOP_PENDING {
                for _ in 0..30 {
                    std::thread::sleep(Duration::from_millis(100));
                    if QueryServiceStatus(svc, &mut st) == 0 {
                        break;
                    }
                    state = st.dwCurrentState;
                    if state != SERVICE_STOP_PENDING {
                        break;
                    }
                }
            }
            if state == SERVICE_STOPPED {
                if StartServiceW(svc, 0, core::ptr::null()) == 0
                    && GetLastError() != ERROR_SERVICE_ALREADY_RUNNING
                {
                    failed = true;
                } else {
                    waiting.push(name.clone());
                }
            }
            CloseServiceHandle(svc);
        }
        if !waiting.is_empty() {
            let deadline = Instant::now() + Duration::from_millis(START_WAIT_MS as u64);
            loop {
                let mut pending = 0;
                for name in &waiting {
                    let w = wide(name);
                    let svc = OpenServiceW(scm, w.as_ptr(), SERVICE_QUERY_STATUS);
                    if svc.is_null() {
                        continue;
                    }
                    let mut st: SERVICE_STATUS = core::mem::zeroed();
                    let ok = QueryServiceStatus(svc, &mut st) != 0;
                    CloseServiceHandle(svc);
                    if !ok {
                        continue;
                    }
                    match st.dwCurrentState {
                        SERVICE_RUNNING | SERVICE_PAUSED => {}
                        SERVICE_STOPPED => failed = true,
                        _ => pending += 1,
                    }
                }
                if pending == 0 {
                    break;
                }
                if Instant::now() >= deadline {
                    failed = true;
                    break;
                }
                std::thread::sleep(Duration::from_millis(100));
            }
        }
        CloseServiceHandle(scm);
        if failed {
            return false;
        }
        clear_ledger();
        true
    }
}
