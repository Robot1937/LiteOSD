//! Windows 11 电源模式（电源滑块 / overlay）联动。
//! 通过 powrprof.dll 的 PowerSetActiveOverlayScheme 动态解析，旧系统缺失时静默跳过。

use core::ffi::c_void;
use std::sync::OnceLock;

use crate::win::{self, GUID};

type FnSetOverlay = unsafe extern "system" fn(GUID) -> u32;

const GUID_BALANCED: GUID = GUID { data1: 0, data2: 0, data3: 0, data4: [0; 8] };
// 最佳性能 ded574b5-45a0-4f42-8737-46345c09c238
const GUID_BEST_PERF: GUID = GUID {
    data1: 0xded574b5,
    data2: 0x45a0,
    data3: 0x4f42,
    data4: [0x87, 0x37, 0x46, 0x34, 0x5c, 0x09, 0xc2, 0x38],
};

static FN: OnceLock<Option<FnSetOverlay>> = OnceLock::new();

fn set_overlay(guid: GUID) {
    let f = FN.get_or_init(|| unsafe {
        let name = crate::wide("powrprof.dll");
        let lib = win::LoadLibraryW(name.as_ptr());
        if lib.is_null() {
            return None;
        }
        let p = win::GetProcAddress(lib, b"PowerSetActiveOverlayScheme\0".as_ptr());
        if p.is_null() {
            return None;
        }
        Some(core::mem::transmute::<*const c_void, FnSetOverlay>(p))
    });
    if let Some(f) = f {
        unsafe {
            f(guid);
        }
    }
}

/// 神舟：办公(1) → 平衡；狂暴(3) → 最佳性能；游戏(2) 不改动。
pub fn sync_hasee(mode: u8) {
    match mode {
        1 => set_overlay(GUID_BALANCED),
        3 => set_overlay(GUID_BEST_PERF),
        _ => {}
    }
}

/// 联想：安静(1) → 平衡；性能(3) / 极客(4) → 最佳性能；均衡(2) 不改动。
pub fn sync_lenovo(mode: u8) {
    match mode {
        1 => set_overlay(GUID_BALANCED),
        3 | 4 => set_overlay(GUID_BEST_PERF),
        _ => {}
    }
}
