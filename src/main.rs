#![windows_subsystem = "windows"]

mod autostart;
mod boost;
mod dgpu;
mod ec;
mod gp;
mod ime;
mod its;
mod lang;
mod nvapi;
mod osd;
mod power;
mod settings;
mod tray;
mod wmi;
mod win;

use core::ptr::null_mut;
use core::sync::atomic::{AtomicBool, AtomicIsize, AtomicU8, Ordering};
use std::cell::{Cell, RefCell};
use std::mem::size_of;
use std::time::Duration;

use crate::win::*;
use osd::{Osd, Toast};

const WM_TRAY: u32 = WM_APP + 1;
const WM_OSD_TOGGLE: u32 = WM_APP + 2;
const WM_MODE_CHANGED: u32 = WM_APP + 3;
const WM_LENOVO_CHANGED: u32 = WM_APP + 4;
const WM_IME_CHECK: u32 = WM_APP + 5;
const WM_BOOST_CHECK: u32 = WM_APP + 6;

const TIMER_TRIM: usize = 2;
const TIMER_IME: usize = 3;

const ID_AUTOSTART: u32 = 1;
const ID_EXIT: u32 = 2;
const ID_ABOUT: u32 = 3;
const ID_LANG_ZH: u32 = 4;
const ID_LANG_EN: u32 = 5;
const ID_BOOST: u32 = 6;
const ID_MODE_OFFICE: u32 = 11;
const ID_MODE_GAMING: u32 = 12;
const ID_MODE_TURBO: u32 = 13;
const ID_DGPU: u32 = 14;
const ID_OC: u32 = 15;
const ID_GEEK: u32 = 16;
const ID_LENOVO_QUIET: u32 = 21;
const ID_LENOVO_BALANCE: u32 = 22;
const ID_LENOVO_PERF: u32 = 23;
const ID_LENOVO_GEEK: u32 = 24;

const HOTKEY_CYCLE: i32 = 1;
const VK_Q: u32 = 0x51;
const POLL_MS: u64 = 2000;

static MAIN_HWND: AtomicIsize = AtomicIsize::new(0);
static KNOWN_MODE: AtomicU8 = AtomicU8::new(0);
static KNOWN_LENOVO: AtomicU8 = AtomicU8::new(0);
/// 输入法状态缓存：0=未知 1=英文 2=中文
static IME_KNOWN: AtomicU8 = AtomicU8::new(0);
/// 一次切换触发时的基准状态（触发瞬间采样，用于捕捉随后的真实状态跳变）
static IME_BASE: AtomicU8 = AtomicU8::new(0);
/// 采样窗口剩余次数（70ms/次，共约 560ms）；0 表示当前没有采样窗口
static IME_TICKS: AtomicU8 = AtomicU8::new(0);
/// 本次 Shift 按下期间是否未按其他键（用于识别 Shift 单按切换中英文）
static SHIFT_TAP: AtomicBool = AtomicBool::new(false);
/// 服务压制是否开启（watcher 据此检查提权辅助进程存活）
static BOOST_ACTIVE: AtomicBool = AtomicBool::new(false);
/// 联想平台是否已识别（支持启动后延迟识别，watcher 据此轮询联想模式）
static LENOVO_ACTIVE: AtomicBool = AtomicBool::new(false);
/// 联想后端是否为 ITS 调度服务（false = 拯救者 WMI SmartFan）
static LENOVO_ITS: AtomicBool = AtomicBool::new(false);

fn post_ime_check() {
    let hwnd = MAIN_HWND.load(Ordering::Relaxed) as HWND;
    if !hwnd.is_null() {
        unsafe {
            PostMessageW(hwnd, WM_IME_CHECK, 0, 0);
        }
    }
}

fn any_modifier_down() -> bool {
    unsafe {
        (GetAsyncKeyState(VK_CONTROL as i32) as u16 & 0x8000) != 0
            || (GetAsyncKeyState(VK_MENU as i32) as u16 & 0x8000) != 0
            || (GetAsyncKeyState(VK_LWIN as i32) as u16 & 0x8000) != 0
            || (GetAsyncKeyState(VK_RWIN as i32) as u16 & 0x8000) != 0
    }
}

pub fn trim_working_set() {
    unsafe {
        SetProcessWorkingSetSize(GetCurrentProcess(), usize::MAX, usize::MAX);
    }
}

pub fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(core::iter::once(0)).collect()
}

fn current_exe_path() -> String {
    let mut buf = [0u16; 1024];
    let n = unsafe { GetModuleFileNameW(null_mut(), buf.as_mut_ptr(), buf.len() as u32) } as usize;
    String::from_utf16_lossy(&buf[..n.min(buf.len())])
}

fn ac_connected() -> bool {
    unsafe {
        let mut status: SYSTEM_POWER_STATUS = core::mem::zeroed();
        if GetSystemPowerStatus(&mut status) == 0 {
            return true;
        }
        status.ACLineStatus == 1
    }
}

/// 禁止输入法/TSF 注入本进程：菜单需要短暂置前台，否则搜狗等 IME 会被加载进来（占几十 MB）。
fn disable_ime(hwnd: HWND, osd_hwnd: HWND) {
    unsafe {
        let lib = LoadLibraryW(wide("imm32.dll").as_ptr());
        if lib.is_null() {
            return;
        }
        type FnU32 = unsafe extern "system" fn(u32) -> BOOL;
        type FnAssoc = unsafe extern "system" fn(HWND, HANDLE, u32) -> BOOL;
        let p_ime = GetProcAddress(lib, b"ImmDisableIME\0".as_ptr());
        if !p_ime.is_null() {
            let f: FnU32 = core::mem::transmute(p_ime);
            f(u32::MAX);
        }
        let p_tsf = GetProcAddress(lib, b"ImmDisableTextFrameService\0".as_ptr());
        if !p_tsf.is_null() {
            let f: FnU32 = core::mem::transmute(p_tsf);
            f(GetCurrentThreadId());
        }
        let p_assoc = GetProcAddress(lib, b"ImmAssociateContextEx\0".as_ptr());
        if !p_assoc.is_null() {
            let f: FnAssoc = core::mem::transmute(p_assoc);
            f(hwnd, null_mut(), 0);
            f(osd_hwnd, null_mut(), 0);
        }
    }
}

/// 以管理员身份运行自身（UAC 提升），执行完返回退出码；用户取消返回 None。
fn elevate_run(param: &str) -> Option<u32> {
    unsafe {
        let exe = current_exe_path();
        if exe.is_empty() {
            return None;
        }
        let verb = wide("runas");
        let file = wide(&exe);
        let params = wide(param);
        let mut sei: SHELLEXECUTEINFOW = core::mem::zeroed();
        sei.cbSize = size_of::<SHELLEXECUTEINFOW>() as u32;
        sei.fMask = SEE_MASK_NOCLOSEPROCESS | SEE_MASK_FLAG_NO_UI;
        sei.lpVerb = verb.as_ptr();
        sei.lpFile = file.as_ptr();
        sei.lpParameters = params.as_ptr();
        sei.nShow = SW_HIDE;
        if ShellExecuteExW(&mut sei) == 0 {
            return None;
        }
        if sei.hProcess.is_null() {
            return Some(2);
        }
        WaitForSingleObject(sei.hProcess, 20000);
        let mut code = 2u32;
        GetExitCodeProcess(sei.hProcess, &mut code);
        CloseHandle(sei.hProcess);
        Some(code)
    }
}

/// 以管理员身份启动自身（UAC 提升）但不等待，返回辅助进程句柄；用户取消返回 None。
fn elevate_spawn(param: &str) -> Option<HANDLE> {
    unsafe {
        let exe = current_exe_path();
        if exe.is_empty() {
            return None;
        }
        let verb = wide("runas");
        let file = wide(&exe);
        let params = wide(param);
        let mut sei: SHELLEXECUTEINFOW = core::mem::zeroed();
        sei.cbSize = size_of::<SHELLEXECUTEINFOW>() as u32;
        sei.fMask = SEE_MASK_NOCLOSEPROCESS | SEE_MASK_FLAG_NO_UI;
        sei.lpVerb = verb.as_ptr();
        sei.lpFile = file.as_ptr();
        sei.lpParameters = params.as_ptr();
        sei.nShow = SW_HIDE;
        if ShellExecuteExW(&mut sei) == 0 {
            return None;
        }
        if sei.hProcess.is_null() {
            None
        } else {
            Some(sei.hProcess)
        }
    }
}

fn command_args() -> Vec<String> {
    unsafe {
        let p = GetCommandLineW();
        if p.is_null() {
            return Vec::new();
        }
        let mut len = 0usize;
        while *p.add(len) != 0 {
            len += 1;
        }
        String::from_utf16_lossy(core::slice::from_raw_parts(p, len))
            .split_whitespace()
            .map(|s| s.to_string())
            .collect()
    }
}

/// 提权辅助模式：自己以管理员身份启动自己执行敏感操作（独显直连 / 超频），做完立即退出。
fn try_elevated_mode() -> Option<i32> {
    for arg in command_args() {
        if let Some(v) = arg.strip_prefix("--elev-dgpu=") {
            let on = v == "1";
            return Some(if dgpu::apply(on) { 0 } else { 2 });
        }
        if let Some(v) = arg.strip_prefix("--elev-oc=") {
            let on = v == "1";
            return Some(if nvapi::set_oc(on).is_ok() { 0 } else { 2 });
        }
        if let Some(v) = arg.strip_prefix("--elev-its=") {
            let mode = v.parse::<u8>().unwrap_or(0);
            return Some(if its::apply(mode) { 0 } else { 2 });
        }
        if let Some(v) = arg.strip_prefix(boost::HOST_ARG_PREFIX) {
            let ppid = v.parse::<u32>().unwrap_or(0);
            return Some(boost::run_host(ppid));
        }
    }
    None
}

enum LenovoWrite {
    Ok,
    Failed,
    NeedAdmin,
}

fn lenovo_get_mode(its: bool) -> Option<u8> {
    if its {
        its::get_mode()
    } else {
        wmi::lenovo_get_mode()
    }
}

/// 平台识别：优先拯救者 WMI SmartFan；不可用时尝试联想 ITS 调度服务（ThinkBook 等）。
/// 返回 (是否 ITS 后端, 当前模式)。
fn detect_lenovo() -> Option<(bool, Option<u8>)> {
    if let Some((true, mode)) = wmi::lenovo_state() {
        return Some((false, mode));
    }
    if its::available() {
        return Some((true, its::get_mode()));
    }
    None
}

/// 联想性能模式写入，成功回读校验。
fn apply_lenovo_raw(its: bool, target: u8) -> LenovoWrite {
    if its {
        return match crate::elevate_run(&format!("--elev-its={}", target)) {
            Some(0) => LenovoWrite::Ok,
            Some(_) => LenovoWrite::Failed,
            None => LenovoWrite::NeedAdmin,
        };
    }
    // 拯救者 WMI：含 LLT 的安静→性能 过渡规避
    if target == 3 && wmi::lenovo_get_mode() == Some(1) {
        let _ = wmi::lenovo_set_mode(2);
        std::thread::sleep(Duration::from_millis(500));
    }
    if !wmi::lenovo_set_mode(target) {
        return LenovoWrite::Failed;
    }
    for _ in 0..3 {
        std::thread::sleep(Duration::from_millis(120));
        if wmi::lenovo_get_mode() == Some(target) {
            return LenovoWrite::Ok;
        }
    }
    LenovoWrite::Failed
}

pub struct App {
    pub hwnd: HWND,
    pub osd: RefCell<Osd>,
    pub tray_added: Cell<bool>,
    hotkey_ok: Cell<bool>,
    taskbar_created_msg: u32,
    hasee: bool,
    lenovo: Cell<bool>,
    lenovo_its: Cell<bool>,
    oc_on: Cell<bool>,
    dgpu_on: Cell<bool>,
    fan_full: Cell<bool>,
    boost_on: Cell<bool>,
    boost_proc: Cell<HANDLE>,
}

impl App {
    fn preview(&self) {
        let on = unsafe { (GetKeyState(VK_CAPITAL as i32) & 1) != 0 };
        self.osd.borrow_mut().show(Toast::Caps(on));
    }

    fn set_language(&self, en: bool) {
        lang::set_en(en);
        settings::save_lang(en);
        tray::refresh_tip(self);
        self.osd.borrow_mut().show(Toast::Lang(en));
    }

    fn apply_mode(&self, target: u8) {
        match ec::set_mode(target) {
            Ok(()) => {
                KNOWN_MODE.store(target, Ordering::Relaxed);
                settings::save_hasee_mode(target);
                // 切离狂暴档位时，顺带关闭极客模式的「风扇全速」
                if target != 3 && ec::get_fan_full() == Some(true) && ec::set_fan_full(false) {
                    self.fan_full.set(false);
                    settings::save_fan_full(false);
                }
                power::sync_hasee(target);
                self.osd.borrow_mut().show(Toast::Mode(target));
            }
            Err(_) => self.osd.borrow_mut().show(Toast::ModeFailed),
        }
    }

    /// 神舟：办公 → 游戏 → 狂暴 → 办公。
    fn cycle_mode(&self) {
        let cur = ec::get_mode().unwrap_or_else(|| KNOWN_MODE.load(Ordering::Relaxed));
        let next = if (1..=2).contains(&cur) { cur + 1 } else { 1 };
        self.apply_mode(next);
    }

    fn show_lenovo_toast(&self, target: u8) {
        let toast = if self.lenovo_its.get() && target == 2 {
            Toast::LenovoSmart
        } else {
            Toast::LenovoMode(target)
        };
        self.osd.borrow_mut().show(toast);
    }

    fn apply_lenovo_mode(&self, target: u8) {
        if target >= 3 && !ac_connected() {
            let toast = if target == 4 { Toast::GeekBlocked } else { Toast::LenovoBlocked };
            self.osd.borrow_mut().show(toast);
            return;
        }
        match apply_lenovo_raw(self.lenovo_its.get(), target) {
            LenovoWrite::Ok => {
                KNOWN_LENOVO.store(target, Ordering::Relaxed);
                settings::save_lenovo_mode(target);
                if !self.lenovo_its.get() {
                    power::sync_lenovo(target);
                }
                self.show_lenovo_toast(target);
            }
            LenovoWrite::Failed => self.osd.borrow_mut().show(Toast::OpFailed),
            LenovoWrite::NeedAdmin => self.osd.borrow_mut().show(Toast::NeedAdmin),
        }
    }

    /// 联想：安静 → 均衡/智能 → 性能 → 安静；未接电源时跳过性能。
    fn cycle_lenovo_mode(&self) {
        let cur = lenovo_get_mode(self.lenovo_its.get()).unwrap_or_else(|| KNOWN_LENOVO.load(Ordering::Relaxed));
        let ac = ac_connected();
        let mut next = if (1..=2).contains(&cur) { cur + 1 } else { 1 };
        if next >= 3 && !ac {
            next = 1;
        }
        self.apply_lenovo_mode(next);
    }

    fn toggle_boost(&self) {
        if self.boost_on.get() {
            self.stop_boost(true);
            return;
        }
        match boost::launch() {
            boost::StartResult::Ok(h) => {
                self.boost_proc.set(h);
                self.boost_on.set(true);
                BOOST_ACTIVE.store(true, Ordering::Relaxed);
                self.osd.borrow_mut().show(Toast::Boost(true));
            }
            boost::StartResult::NeedAdmin => self.osd.borrow_mut().show(Toast::NeedAdmin),
            boost::StartResult::Failed => self.osd.borrow_mut().show(Toast::OpFailed),
        }
    }

    fn stop_boost(&self, notify: bool) {
        if !self.boost_on.get() {
            return;
        }
        let h = self.boost_proc.replace(null_mut());
        let ok = boost::stop(h, 25000);
        self.boost_on.set(false);
        BOOST_ACTIVE.store(false, Ordering::Relaxed);
        if notify {
            self.osd
                .borrow_mut()
                .show(if ok { Toast::Boost(false) } else { Toast::OpFailed });
        }
    }

    fn check_boost(&self) {
        if !self.boost_on.get() {
            return;
        }
        let h = self.boost_proc.get();
        if h.is_null() || boost::alive(h) {
            return;
        }
        boost::close(h);
        self.boost_proc.set(null_mut());
        self.boost_on.set(false);
        BOOST_ACTIVE.store(false, Ordering::Relaxed);
        self.osd.borrow_mut().show(Toast::OpFailed);
    }

    fn toggle_dgpu(&self) {
        let target = !self.dgpu_on.get();
        let param = if target { "--elev-dgpu=1" } else { "--elev-dgpu=0" };
        match elevate_run(param) {
            Some(0) => {
                self.dgpu_on.set(target);
                self.osd.borrow_mut().show(Toast::Dgpu(target));
            }
            Some(_) => self.osd.borrow_mut().show(Toast::OpFailed),
            None => self.osd.borrow_mut().show(Toast::NeedAdmin),
        }
    }

    fn toggle_oc(&self) {
        let target = !self.oc_on.get();
        let param = if target { "--elev-oc=1" } else { "--elev-oc=0" };
        match elevate_run(param) {
            Some(0) => {
                let actual = nvapi::is_on().unwrap_or(target);
                self.oc_on.set(actual);
                settings::save_oc(actual);
                // 关闭超频时若极客模式在运行，一并将风扇恢复正常
                if !actual && ec::get_fan_full() == Some(true) && ec::set_fan_full(false) {
                    self.fan_full.set(false);
                    settings::save_fan_full(false);
                }
                self.osd.borrow_mut().show(Toast::Oc(actual));
            }
            Some(_) => self.osd.borrow_mut().show(Toast::OpFailed),
            None => self.osd.borrow_mut().show(Toast::NeedAdmin),
        }
    }

    /// 极客模式 = 狂暴模式 + 风扇全速 + 超频（极致性能释放）。
    fn toggle_geek(&self) {
        let mode = ec::get_mode().unwrap_or_else(|| KNOWN_MODE.load(Ordering::Relaxed));
        let fan = ec::get_fan_full().unwrap_or(self.fan_full.get());
        let oc = nvapi::is_on().unwrap_or(self.oc_on.get());
        let geek_now = mode == 3 && fan && oc;
        if !geek_now {
            let prev_mode = mode;
            if !ec::set_fan_full(true) {
                self.osd.borrow_mut().show(Toast::OpFailed);
                return;
            }
            if ec::set_mode(3).is_err() {
                let _ = ec::set_fan_full(false);
                self.osd.borrow_mut().show(Toast::ModeFailed);
                return;
            }
            if !oc {
                match elevate_run("--elev-oc=1") {
                    Some(0) => {
                        let actual = nvapi::is_on().unwrap_or(true);
                        self.oc_on.set(actual);
                        settings::save_oc(actual);
                        if !actual {
                            let _ = ec::set_fan_full(false);
                            if prev_mode != 3 {
                                let _ = ec::set_mode(prev_mode);
                            }
                            self.osd.borrow_mut().show(Toast::OpFailed);
                            return;
                        }
                    }
                    Some(_) => {
                        let _ = ec::set_fan_full(false);
                        if prev_mode != 3 {
                            let _ = ec::set_mode(prev_mode);
                        }
                        self.osd.borrow_mut().show(Toast::OpFailed);
                        return;
                    }
                    None => {
                        let _ = ec::set_fan_full(false);
                        if prev_mode != 3 {
                            let _ = ec::set_mode(prev_mode);
                        }
                        self.osd.borrow_mut().show(Toast::NeedAdmin);
                        return;
                    }
                }
            } else {
                self.oc_on.set(true);
            }
            KNOWN_MODE.store(3, Ordering::Relaxed);
            settings::save_hasee_mode(3);
            self.fan_full.set(true);
            settings::save_fan_full(true);
            power::sync_hasee(3);
            self.osd.borrow_mut().show(Toast::Geek(true));
        } else {
            // 关闭：风扇恢复正常 + 关闭超频（性能档位保持当前）
            if !ec::set_fan_full(false) {
                self.osd.borrow_mut().show(Toast::OpFailed);
                return;
            }
            self.fan_full.set(false);
            settings::save_fan_full(false);
            if oc {
                match elevate_run("--elev-oc=0") {
                    Some(0) => {
                        let actual = nvapi::is_on().unwrap_or(false);
                        self.oc_on.set(actual);
                        settings::save_oc(actual);
                    }
                    Some(_) => {
                        self.osd.borrow_mut().show(Toast::OpFailed);
                        return;
                    }
                    None => {
                        self.osd.borrow_mut().show(Toast::NeedAdmin);
                        return;
                    }
                }
            }
            self.osd.borrow_mut().show(Toast::Geek(false));
        }
    }

    fn build_hasee_menu(&self, sub: HMENU) {
        if let Some(v) = nvapi::is_on() {
            self.oc_on.set(v);
        }
        unsafe {
            let mark = |on: bool| MF_STRING | if on { MF_CHECKED } else { 0 };
            let cur = ec::get_mode().unwrap_or_else(|| KNOWN_MODE.load(Ordering::Relaxed));
            let office = wide(lang::t("办公模式", "Office Mode"));
            let gaming = wide(lang::t("游戏模式", "Gaming Mode"));
            let turbo = wide(lang::t("狂暴模式", "Turbo Mode"));
            AppendMenuW(sub, mark(cur == 1), ID_MODE_OFFICE as usize, office.as_ptr());
            AppendMenuW(sub, mark(cur == 2), ID_MODE_GAMING as usize, gaming.as_ptr());
            AppendMenuW(sub, mark(cur == 3), ID_MODE_TURBO as usize, turbo.as_ptr());
            AppendMenuW(sub, MF_SEPARATOR, 0, core::ptr::null());
            let dgpu_label = wide(lang::t(
                "独显直连\t切换后需重启",
                "dGPU Only\tReboot required",
            ));
            let oc_label = wide(lang::t("超频模式", "Overclock"));
            AppendMenuW(sub, mark(self.dgpu_on.get()), ID_DGPU as usize, dgpu_label.as_ptr());
            AppendMenuW(sub, mark(self.oc_on.get()), ID_OC as usize, oc_label.as_ptr());
            AppendMenuW(sub, MF_SEPARATOR, 0, core::ptr::null());
            let fan = ec::get_fan_full().unwrap_or(self.fan_full.get());
            self.fan_full.set(fan);
            let geek = cur == 3 && fan && self.oc_on.get();
            let geek_label = wide(lang::t(
                "极客模式\t狂暴 + 风扇全速 + 超频",
                "Geek Mode\tTurbo + Max Fan + OC",
            ));
            AppendMenuW(sub, mark(geek), ID_GEEK as usize, geek_label.as_ptr());
        }
    }

    fn build_lenovo_menu(&self, sub: HMENU) {
        unsafe {
            let mark = |on: bool| MF_STRING | if on { MF_CHECKED } else { 0 };
            let its = self.lenovo_its.get();
            let cur = lenovo_get_mode(its).unwrap_or_else(|| KNOWN_LENOVO.load(Ordering::Relaxed));
            let ac = ac_connected();
            let quiet = wide(lang::t("安静模式", "Quiet Mode"));
            let mid = wide(if its {
                lang::t("智能模式", "Smart Mode")
            } else {
                lang::t("均衡模式", "Balanced Mode")
            });
            let perf_label = if ac {
                lang::t("性能模式", "Performance Mode")
            } else {
                lang::t("性能模式（需接通电源）", "Performance Mode (AC required)")
            };
            let perf = wide(perf_label);
            AppendMenuW(sub, mark(cur == 1), ID_LENOVO_QUIET as usize, quiet.as_ptr());
            AppendMenuW(sub, mark(cur == 2), ID_LENOVO_BALANCE as usize, mid.as_ptr());
            AppendMenuW(sub, mark(cur == 3) | if ac { 0 } else { MF_GRAYED }, ID_LENOVO_PERF as usize, perf.as_ptr());
            let geek_label = if ac {
                lang::t("极客模式", "Geek Mode")
            } else {
                lang::t("极客模式（需接通电源）", "Geek Mode (AC required)")
            };
            let geek = wide(geek_label);
            AppendMenuW(sub, mark(cur == 4) | if ac { 0 } else { MF_GRAYED }, ID_LENOVO_GEEK as usize, geek.as_ptr());
        }
    }

    fn show_menu(&self) {
        // 启动时 WMI/调度服务未就绪导致的漏识别：打开菜单时再尝试一次
        if !self.hasee && !self.lenovo.get() {
            if let Some((is_its, mode)) = detect_lenovo() {
                self.lenovo.set(true);
                self.lenovo_its.set(is_its);
                LENOVO_ACTIVE.store(true, Ordering::Relaxed);
                LENOVO_ITS.store(is_its, Ordering::Relaxed);
                if let Some(m) = mode {
                    KNOWN_LENOVO.store(m, Ordering::Relaxed);
                }
            }
        }
        unsafe {
            let menu = CreatePopupMenu();
            if menu.is_null() {
                return;
            }
            // 神舟电脑性能模式（独立顶级子菜单）
            {
                let sub = CreatePopupMenu();
                if self.hasee {
                    self.build_hasee_menu(sub);
                } else {
                    let na = wide(lang::t("未检测到神舟硬件", "No Hasee hardware detected"));
                    AppendMenuW(sub, MF_STRING | MF_GRAYED, 0, na.as_ptr());
                }
                let hint = self.hasee && self.hotkey_ok.get();
                let base = lang::t("神舟电脑性能模式", "Hasee Performance Mode");
                let label = if hint {
                    format!("{}{}", base, lang::t("\tCtrl+Alt+Q 循环切换", "\tCtrl+Alt+Q to cycle"))
                } else {
                    base.to_string()
                };
                let l = wide(&label);
                AppendMenuW(menu, MF_POPUP | if self.hasee { 0 } else { MF_GRAYED }, sub as usize, l.as_ptr());
            }
            // 联想电脑性能模式（独立顶级子菜单）
            {
                let sub = CreatePopupMenu();
                if self.lenovo.get() {
                    self.build_lenovo_menu(sub);
                } else {
                    let na = wide(lang::t("未检测到联想硬件", "No Lenovo hardware detected"));
                    AppendMenuW(sub, MF_STRING | MF_GRAYED, 0, na.as_ptr());
                }
                let hint = self.lenovo.get() && self.hotkey_ok.get();
                let base = lang::t("联想电脑性能模式", "Lenovo Performance Mode");
                let label = if hint {
                    format!("{}{}", base, lang::t("\tCtrl+Alt+Q 循环切换", "\tCtrl+Alt+Q to cycle"))
                } else {
                    base.to_string()
                };
                let l = wide(&label);
                AppendMenuW(menu, MF_POPUP | if self.lenovo.get() { 0 } else { MF_GRAYED }, sub as usize, l.as_ptr());
            }
            let boost_flags = MF_STRING | if self.boost_on.get() { MF_CHECKED } else { 0 };
            let boost_label = wide(lang::t(
                "后台服务压制\t需管理员",
                "Suppress Services\tAdmin required",
            ));
            AppendMenuW(menu, boost_flags, ID_BOOST as usize, boost_label.as_ptr());
            AppendMenuW(menu, MF_SEPARATOR, 0, core::ptr::null());

            let flags = MF_STRING | if autostart::is_enabled() { MF_CHECKED } else { 0 };
            let autostart_label = wide(lang::t("开机自启", "Start with Windows"));
            let about_label = wide(&format!(
                "{} v{}",
                lang::t("关于 LiteOSD", "About LiteOSD"),
                env!("CARGO_PKG_VERSION")
            ));
            let exit_label = wide(lang::t("退出", "Exit"));
            AppendMenuW(menu, flags, ID_AUTOSTART as usize, autostart_label.as_ptr());

            // 显示语言（独立子菜单：中文 / English）
            {
                let sub = CreatePopupMenu();
                let zh = wide("中文");
                let en_label = wide("English");
                let mark = |on: bool| MF_STRING | if on { MF_CHECKED } else { 0 };
                AppendMenuW(sub, mark(!lang::is_en()), ID_LANG_ZH as usize, zh.as_ptr());
                AppendMenuW(sub, mark(lang::is_en()), ID_LANG_EN as usize, en_label.as_ptr());
                let ll = wide(lang::t("显示语言", "Language"));
                AppendMenuW(menu, MF_POPUP, sub as usize, ll.as_ptr());
            }

            AppendMenuW(menu, MF_STRING, ID_ABOUT as usize, about_label.as_ptr());
            AppendMenuW(menu, MF_SEPARATOR, 0, core::ptr::null());
            AppendMenuW(menu, MF_STRING, ID_EXIT as usize, exit_label.as_ptr());

            let mut pt: POINT = core::mem::zeroed();
            GetCursorPos(&mut pt);
            // 必须先置前台，否则点击菜单外部时菜单不会消失
            SetForegroundWindow(self.hwnd);
            let cmd = TrackPopupMenu(
                menu,
                TPM_RETURNCMD | TPM_RIGHTBUTTON | TPM_BOTTOMALIGN,
                pt.x,
                pt.y,
                0,
                self.hwnd,
                core::ptr::null(),
            ) as u32;
            PostMessageW(self.hwnd, WM_NULL, 0, 0);
            DestroyMenu(menu);
            trim_working_set();

            match cmd {
                ID_MODE_OFFICE => self.apply_mode(1),
                ID_MODE_GAMING => self.apply_mode(2),
                ID_MODE_TURBO => self.apply_mode(3),
                ID_DGPU => self.toggle_dgpu(),
                ID_OC => self.toggle_oc(),
                ID_GEEK => self.toggle_geek(),
                ID_LENOVO_QUIET => self.apply_lenovo_mode(1),
                ID_LENOVO_BALANCE => self.apply_lenovo_mode(2),
                ID_LENOVO_PERF => self.apply_lenovo_mode(3),
                ID_LENOVO_GEEK => self.apply_lenovo_mode(4),
                ID_AUTOSTART => {
                    autostart::set_enabled(!autostart::is_enabled());
                }
                ID_ABOUT => {
                    self.osd.borrow_mut().show(Toast::About);
                }
                ID_LANG_ZH => self.set_language(false),
                ID_LANG_EN => self.set_language(true),
                ID_BOOST => self.toggle_boost(),
                ID_EXIT => {
                    PostMessageW(self.hwnd, WM_CLOSE, 0, 0);
                }
                _ => {}
            }
        }
    }
}

unsafe extern "system" fn main_wndproc(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    let ptr = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *const App;
    if ptr.is_null() {
        return DefWindowProcW(hwnd, msg, wparam, lparam);
    }
    let app = &*ptr;
    match msg {
        WM_TRAY => {
            match lparam as u32 {
                WM_LBUTTONUP | WM_LBUTTONDBLCLK => app.preview(),
                WM_RBUTTONUP | WM_CONTEXTMENU => app.show_menu(),
                _ => {}
            }
            0
        }
        WM_OSD_TOGGLE => {
            let vk = wparam as u32;
            let on = lparam != 0;
            let toast = if vk == VK_CAPITAL { Toast::Caps(on) } else { Toast::Num(on) };
            app.osd.borrow_mut().show(toast);
            0
        }
        WM_HOTKEY => {
            if wparam as i32 == HOTKEY_CYCLE {
                if app.hasee {
                    app.cycle_mode();
                } else if app.lenovo.get() {
                    app.cycle_lenovo_mode();
                }
            }
            0
        }
        WM_MODE_CHANGED => {
            let mode = wparam as u8;
            if (1..=3).contains(&mode) {
                app.osd.borrow_mut().show(Toast::Mode(mode));
            }
            0
        }
        WM_LENOVO_CHANGED => {
            let mode = wparam as u8;
            if (1..=4).contains(&mode) {
                app.show_lenovo_toast(mode);
            }
            0
        }
        WM_IME_CHECK => {
            // 触发瞬间先记录基准状态（此时输入法多半尚未翻转），
            // 随后用短采样窗口捕捉真实跳变，避免因输入法延迟或缓存过期漏报
            let base = match ime::query_chinese() {
                Some(true) => 2u8,
                Some(false) => 1u8,
                None => 0u8,
            };
            IME_BASE.store(base, Ordering::Relaxed);
            IME_TICKS.store(8, Ordering::Relaxed);
            unsafe { SetTimer(hwnd, TIMER_IME, 70, None) };
            0
        }
        WM_TIMER if wparam == TIMER_IME => {
            let remaining = IME_TICKS.load(Ordering::Relaxed);
            if remaining == 0 {
                unsafe { KillTimer(hwnd, TIMER_IME) };
                return 0;
            }
            let observed = ime::query_chinese().map(|zh| if zh { 2u8 } else { 1u8 });
            if let Some(v) = observed {
                let base = IME_BASE.load(Ordering::Relaxed);
                let known = IME_KNOWN.load(Ordering::Relaxed);
                if known == 0 || v != known || (base != 0 && v != base) {
                    IME_KNOWN.store(v, Ordering::Relaxed);
                    IME_BASE.store(v, Ordering::Relaxed);
                    IME_TICKS.store(0, Ordering::Relaxed);
                    unsafe { KillTimer(hwnd, TIMER_IME) };
                    app.osd.borrow_mut().show(Toast::Ime(v == 2));
                    return 0;
                }
            }
            if remaining <= 1 {
                if let Some(v) = observed {
                    IME_KNOWN.store(v, Ordering::Relaxed);
                    IME_BASE.store(v, Ordering::Relaxed);
                }
                IME_TICKS.store(0, Ordering::Relaxed);
                unsafe { KillTimer(hwnd, TIMER_IME) };
            } else {
                IME_TICKS.store(remaining - 1, Ordering::Relaxed);
            }
            0
        }
        WM_TIMER if wparam == TIMER_TRIM => {
            KillTimer(hwnd, TIMER_TRIM);
            trim_working_set();
            0
        }
        WM_BOOST_CHECK => {
            app.check_boost();
            0
        }
        m if m == app.taskbar_created_msg => {
            app.tray_added.set(false);
            tray::add(app);
            0
        }
        WM_QUERYENDSESSION => {
            app.stop_boost(false);
            1
        }
        WM_ENDSESSION => {
            if wparam != 0 {
                app.stop_boost(false);
            }
            0
        }
        WM_CLOSE => {
            app.stop_boost(false);
            DestroyWindow(hwnd);
            0
        }
        WM_DESTROY => {
            app.stop_boost(false);
            tray::remove(app);
            PostQuitMessage(0);
            0
        }
        _ => DefWindowProcW(hwnd, msg, wparam, lparam),
    }
}

unsafe extern "system" fn keyboard_hook(code: i32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    if code == HC_ACTION as i32 {
        let wp = wparam as u32;
        let kb = &*(lparam as *const KBDLLHOOKSTRUCT);
        let vk = kb.vkCode;
        if wp == WM_KEYDOWN || wp == WM_SYSKEYDOWN {
            let is_shift = vk == VK_LSHIFT as u32 || vk == VK_RSHIFT as u32;
            if !is_shift {
                SHIFT_TAP.store(false, Ordering::Relaxed);
            }
            if vk == VK_CAPITAL as u32 || vk == VK_NUMLOCK as u32 {
                let hwnd = MAIN_HWND.load(Ordering::Relaxed) as HWND;
                if !hwnd.is_null() {
                    // 钩子回调先于按键生效，此时读到的仍是旧状态，取反即新状态
                    let on = (GetKeyState(vk as i32) & 1) == 0;
                    PostMessageW(hwnd, WM_OSD_TOGGLE, vk as usize, on as isize);
                }
            } else if is_shift {
                SHIFT_TAP.store(true, Ordering::Relaxed);
            } else if vk == VK_SPACE as u32 {
                if (GetAsyncKeyState(VK_CONTROL as i32) as u16 & 0x8000) != 0
                    || (GetAsyncKeyState(VK_LWIN as i32) as u16 & 0x8000) != 0
                    || (GetAsyncKeyState(VK_RWIN as i32) as u16 & 0x8000) != 0
                {
                    post_ime_check();
                }
            }
        } else if wp == WM_KEYUP || wp == WM_SYSKEYUP {
            if vk == VK_LSHIFT as u32 || vk == VK_RSHIFT as u32 {
                let alone = SHIFT_TAP.swap(false, Ordering::Relaxed);
                if alone {
                    let other = if vk == VK_LSHIFT as u32 { VK_RSHIFT } else { VK_LSHIFT };
                    if (GetAsyncKeyState(other as i32) as u16 & 0x8000) == 0 && !any_modifier_down() {
                        post_ime_check();
                    }
                }
            }
        }
    }
    CallNextHookEx(null_mut(), code, wparam, lparam)
}

unsafe extern "system" fn ime_win_event(
    _hook: HWINEVENTHOOK,
    _event: u32,
    _hwnd: HWND,
    _id_object: i32,
    _id_child: i32,
    _thread: u32,
    _time: u32,
) {
    post_ime_check();
}

/// 启动时恢复上次选择的神舟性能模式（重启后 EC 会回落到固件默认值）。
fn restore_last_mode(app: &App) {
    let current = ec::get_mode();
    KNOWN_MODE.store(current.unwrap_or(0), Ordering::Relaxed);
    let Some(saved) = settings::load_hasee_mode() else {
        return;
    };
    if current == Some(saved) {
        return;
    }
    if ec::set_mode(saved).is_ok() {
        KNOWN_MODE.store(saved, Ordering::Relaxed);
        power::sync_hasee(saved);
        app.osd.borrow_mut().show(Toast::Mode(saved));
    }
}

fn restore_last_lenovo_mode(app: &App) {
    let its = app.lenovo_its.get();
    let current = lenovo_get_mode(its);
    KNOWN_LENOVO.store(current.unwrap_or(0), Ordering::Relaxed);
    let Some(saved) = settings::load_lenovo_mode() else {
        return;
    };
    if current == Some(saved) {
        return;
    }
    if saved >= 3 && !ac_connected() {
        let toast = if saved == 4 { Toast::GeekBlocked } else { Toast::LenovoBlocked };
        app.osd.borrow_mut().show(toast);
        return;
    }
    if let LenovoWrite::Ok = apply_lenovo_raw(its, saved) {
        KNOWN_LENOVO.store(saved, Ordering::Relaxed);
        if !its {
            power::sync_lenovo(saved);
        }
        app.show_lenovo_toast(saved);
    }
}

fn restore_on_startup(app: &App) {
    if app.hasee {
        app.dgpu_on.set(dgpu::state_display().unwrap_or(false));
        // 超频模式：状态每开机会丢失，若上次开启则尝试自动恢复（提权失败不打扰）
        let cur_oc = nvapi::is_on();
        let saved_oc = settings::load_oc();
        let mut oc_now = cur_oc.unwrap_or(false);
        if saved_oc == Some(true) && cur_oc == Some(false) {
            if let Some(0) = elevate_run("--elev-oc=1") {
                oc_now = nvapi::is_on().unwrap_or(true);
            }
        }
        if saved_oc.is_none() {
            settings::save_oc(oc_now);
        }
        app.oc_on.set(oc_now);
        // 风扇全速（极客模式的一部分）：上次开启则恢复
        let cur_fan = ec::get_fan_full();
        let saved_fan = settings::load_fan_full();
        let mut fan_now = cur_fan.unwrap_or(false);
        if saved_fan == Some(true) && cur_fan == Some(false) && ec::set_fan_full(true) {
            fan_now = true;
        }
        if saved_fan.is_none() {
            settings::save_fan_full(fan_now);
        }
        app.fan_full.set(fan_now);
        restore_last_mode(app);
    }
    if app.lenovo.get() {
        restore_last_lenovo_mode(app);
    }
}

/// 低频轮询硬件中的当前模式，外部变化（硬件按键 / 厂商软件 / 电源插拔）时补一条 OSD。
fn start_mode_watcher(hwnd: HWND, hasee: bool) {
    let main_hwnd = hwnd as isize;
    std::thread::spawn(move || loop {
        std::thread::sleep(Duration::from_millis(POLL_MS));
        if hasee {
            if let Some(mode) = ec::get_mode() {
                if mode != KNOWN_MODE.load(Ordering::Relaxed) {
                    KNOWN_MODE.store(mode, Ordering::Relaxed);
                    settings::save_hasee_mode(mode);
                    power::sync_hasee(mode);
                    unsafe { PostMessageW(main_hwnd as HWND, WM_MODE_CHANGED, mode as usize, 0) };
                }
            }
        }
        if LENOVO_ACTIVE.load(Ordering::Relaxed) {
            let its = LENOVO_ITS.load(Ordering::Relaxed);
            if let Some(mode) = lenovo_get_mode(its) {
                if mode != KNOWN_LENOVO.load(Ordering::Relaxed) {
                    KNOWN_LENOVO.store(mode, Ordering::Relaxed);
                    settings::save_lenovo_mode(mode);
                    // ITS 机型由 LenovoProcessManagement 自带 Windows 电源模式双向联动，不能再覆盖
                    if !its {
                        power::sync_lenovo(mode);
                    }
                    unsafe { PostMessageW(main_hwnd as HWND, WM_LENOVO_CHANGED, mode as usize, 0) };
                }
            }
        }
        // 静默校准输入法缓存：鼠标点击等未被捕获的切换后，避免缓存过期导致下一次不弹 OSD
        if IME_TICKS.load(Ordering::Relaxed) == 0 {
            if let Some(zh) = ime::query_chinese() {
                IME_KNOWN.store(if zh { 2 } else { 1 }, Ordering::Relaxed);
            }
        }
        if BOOST_ACTIVE.load(Ordering::Relaxed) {
            unsafe { PostMessageW(main_hwnd as HWND, WM_BOOST_CHECK, 0, 0) };
        }
    });
}

fn main() {
    if let Some(code) = try_elevated_mode() {
        std::process::exit(code);
    }

    unsafe {
        if SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2) == 0 {
            SetProcessDPIAware();
        }

        let mutex_name = wide("Local\\LiteOSD_SingleInstance");
        let mutex = CreateMutexW(core::ptr::null(), 1, mutex_name.as_ptr());
        if GetLastError() == ERROR_ALREADY_EXISTS {
            return;
        }

        // 用户手动选择过语言则用保存值；否则跟随系统显示语言（中文→中文，其余→英文）
        lang::set_en(settings::load_lang().unwrap_or_else(lang::default_en));
        if let Some(zh) = ime::query_chinese() {
            IME_KNOWN.store(if zh { 2 } else { 1 }, Ordering::Relaxed);
        }

        if !gp::startup() {
            return;
        }
        let hinst = GetModuleHandleW(core::ptr::null());

        // 平台识别：能访问神舟 EC 端口驱动则为神舟；否则探测联想 WMI 接口。
        let hasee = ec::get_mode().is_some();
        let mut lenovo = false;
        let mut lenovo_its = false;
        let mut lenovo_initial: Option<u8> = None;
        if !hasee {
            // 开机自启时 WMI/调度服务可能尚未就绪，失败短暂重试；仍失败则在打开菜单时再懒检测
            for attempt in 0..3 {
                if let Some((is_its, mode)) = detect_lenovo() {
                    lenovo = true;
                    lenovo_its = is_its;
                    lenovo_initial = mode;
                    break;
                }
                if attempt < 2 {
                    std::thread::sleep(Duration::from_millis(250));
                }
            }
        }
        if lenovo {
            KNOWN_LENOVO.store(lenovo_initial.unwrap_or(0), Ordering::Relaxed);
        }
        LENOVO_ACTIVE.store(lenovo, Ordering::Relaxed);
        LENOVO_ITS.store(lenovo_its, Ordering::Relaxed);

        let cls = wide("LiteOsdMain");
        let wc = WNDCLASSEXW {
            cbSize: size_of::<WNDCLASSEXW>() as u32,
            style: 0,
            lpfnWndProc: Some(main_wndproc),
            cbClsExtra: 0,
            cbWndExtra: 0,
            hInstance: hinst,
            hIcon: null_mut(),
            hCursor: null_mut(),
            hbrBackground: null_mut(),
            lpszMenuName: core::ptr::null(),
            lpszClassName: cls.as_ptr(),
            hIconSm: null_mut(),
        };
        RegisterClassExW(&wc);
        let hwnd = CreateWindowExW(
            0,
            cls.as_ptr(),
            wide("LiteOSD").as_ptr(),
            0,
            0,
            0,
            0,
            0,
            null_mut(),
            null_mut(),
            hinst,
            core::ptr::null(),
        );
        if hwnd.is_null() {
            gp::shutdown();
            return;
        }

        let osd_hwnd = osd::create_window(hinst);
        let app: &'static App = Box::leak(Box::new(App {
            hwnd,
            osd: RefCell::new(Osd::new(osd_hwnd)),
            tray_added: Cell::new(false),
            hotkey_ok: Cell::new(false),
            taskbar_created_msg: RegisterWindowMessageW(wide("TaskbarCreated").as_ptr()),
            hasee,
            lenovo: Cell::new(lenovo),
            lenovo_its: Cell::new(lenovo_its),
            oc_on: Cell::new(false),
            dgpu_on: Cell::new(false),
            fan_full: Cell::new(false),
            boost_on: Cell::new(false),
            boost_proc: Cell::new(null_mut()),
        }));
        let app_ptr = app as *const App as isize;
        SetWindowLongPtrW(hwnd, GWLP_USERDATA, app_ptr);
        SetWindowLongPtrW(osd_hwnd, GWLP_USERDATA, app_ptr);
        MAIN_HWND.store(hwnd as isize, Ordering::Relaxed);

        tray::add(app);
        disable_ime(hwnd, osd_hwnd);
        restore_on_startup(app);

        let hook = SetWindowsHookExW(WH_KEYBOARD_LL, Some(keyboard_hook), hinst, 0);
        let ime_hook = SetWinEventHook(
            EVENT_OBJECT_IME_SHOW,
            EVENT_OBJECT_IME_CHANGE,
            null_mut(),
            Some(ime_win_event),
            0,
            0,
            WINEVENT_OUTOFCONTEXT | WINEVENT_SKIPOWNPROCESS,
        );
        let hotkey_ok = RegisterHotKey(hwnd, HOTKEY_CYCLE, MOD_CONTROL | MOD_ALT | MOD_NOREPEAT, VK_Q) != 0;
        app.hotkey_ok.set(hotkey_ok);
        start_mode_watcher(hwnd, hasee);
        // 启动初始化完成后延迟裁剪一次工作集
        SetTimer(hwnd, TIMER_TRIM, 1000, None);

        let mut msg: MSG = core::mem::zeroed();
        while GetMessageW(&mut msg, null_mut(), 0, 0) > 0 {
            TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }

        app.stop_boost(false);
        MAIN_HWND.store(0, Ordering::Relaxed);
        if !hook.is_null() {
            UnhookWindowsHookEx(hook);
        }
        if !ime_hook.is_null() {
            UnhookWinEvent(ime_hook);
        }
        if hotkey_ok {
            UnregisterHotKey(hwnd, HOTKEY_CYCLE);
        }
        app.osd.borrow_mut().cleanup();
        let _ = mutex;
        gp::shutdown();
    }
}
