//! 神舟「超频模式」：经 NVAPI 的 Get/SetPstates20 给 P0 加核心/显存时钟偏移。
//! 与 Control Center 的 SysInfo.dll 行为一致：
//!   开启: NvSetOC(0, 100000) 核心 +100MHz；NvSetOC(1, 400000) 显存 +400MHz
//!   关闭: NvSetOC(0, 0) / NvSetOC(1, 0)
//!   NvGetOC() 返回核心偏移（非 0 即开启）
//! 写入（SetPstates20）需要管理员权限；读取无权限要求。

use core::ffi::c_void;
use core::ptr::null_mut;
use core::sync::atomic::{AtomicIsize, Ordering};
use std::sync::{Mutex, OnceLock};

use crate::wide;
use crate::win::{GetProcAddress, LoadLibraryW};

const NVAPI_OK: i32 = 0;
const ID_INITIALIZE: u32 = 0x0150_E828;
const ID_ENUM_PHYSICAL_GPUS: u32 = 0xE5AC_921F;
const ID_GET_PSTATES20: u32 = 0x6FF8_1213;
const ID_SET_PSTATES20: u32 = 0x0F4D_AE6B;

const PSTATES_SIZE: usize = 0x1cf8; // NV_GPU_PERF_PSTATES20_INFO
const VERSION: u32 = 0x31CF8;
const OFF_FLAG1: usize = 0x08;
const OFF_FLAG2: usize = 0x0c;
const OFF_DOMAIN: usize = 0x1c; // Set 入参：时钟域 0=核心 4=显存
const OFF_VALUE: usize = 0x28; // Set 入参值 / Get 返回的核心偏移
const OFF_MEM_BACK: usize = 0x54; // Get 返回的显存偏移
const DOMAIN_CORE: u32 = 0;
const DOMAIN_MEM: u32 = 4;
pub const OC_CORE_KHZ: i32 = 100_000; // +100 MHz
pub const OC_MEM_KHZ: i32 = 400_000; // +400 MHz

type QueryFn = unsafe extern "system" fn(u32) -> *const c_void;
type InitFn = unsafe extern "system" fn() -> i32;
type EnumFn = unsafe extern "system" fn(*mut *mut c_void, *mut u32) -> i32;
type PstatesFn = unsafe extern "system" fn(*mut c_void, *mut u32) -> i32;

struct Procs {
    init: InitFn,
    enum_gpus: EnumFn,
    get_pstates: PstatesFn,
    set_pstates: PstatesFn,
}

static LOCK: Mutex<()> = Mutex::new(());
static PROCS: OnceLock<Option<Procs>> = OnceLock::new();
static GPU_HANDLE: AtomicIsize = AtomicIsize::new(0);

unsafe fn load() -> Option<Procs> {
    let mut lib = LoadLibraryW(wide("nvapi64.dll").as_ptr());
    if lib.is_null() {
        lib = LoadLibraryW(wide("C:\\Windows\\System32\\nvapi64.dll").as_ptr());
    }
    if lib.is_null() {
        return None;
    }
    let qp = GetProcAddress(lib, b"nvapi_QueryInterface\0".as_ptr());
    if qp.is_null() {
        return None;
    }
    let query: QueryFn = core::mem::transmute(qp);
    let init_p = query(ID_INITIALIZE);
    let enum_p = query(ID_ENUM_PHYSICAL_GPUS);
    let get_p = query(ID_GET_PSTATES20);
    let set_p = query(ID_SET_PSTATES20);
    if init_p.is_null() || enum_p.is_null() || get_p.is_null() || set_p.is_null() {
        return None;
    }
    Some(Procs {
        init: core::mem::transmute(init_p),
        enum_gpus: core::mem::transmute(enum_p),
        get_pstates: core::mem::transmute(get_p),
        set_pstates: core::mem::transmute(set_p),
    })
}

fn procs() -> Option<&'static Procs> {
    PROCS.get_or_init(|| unsafe { load() }).as_ref()
}

/// 初始化 NVAPI 并取得第一块物理 GPU 的句柄（NVAPI 的句柄值较小，可用 isize 缓存）。
fn acquire_gpu(p: &Procs) -> Option<*mut c_void> {
    unsafe {
        if (p.init)() != NVAPI_OK {
            return None;
        }
        let cached = GPU_HANDLE.load(Ordering::Relaxed) as *mut c_void;
        if !cached.is_null() {
            return Some(cached);
        }
        let mut handles = [null_mut::<c_void>(); 64];
        let mut count = 0u32;
        if (p.enum_gpus)(handles.as_mut_ptr(), &mut count) != NVAPI_OK || count == 0 || handles[0].is_null() {
            return None;
        }
        GPU_HANDLE.store(handles[0] as isize, Ordering::Relaxed);
        Some(handles[0])
    }
}

fn read_pstates(p: &Procs, gpu: *mut c_void) -> Option<[u32; PSTATES_SIZE / 4]> {
    let mut buf = [0u32; PSTATES_SIZE / 4];
    unsafe {
        buf[0] = VERSION;
        if (p.get_pstates)(gpu, buf.as_mut_ptr()) != NVAPI_OK {
            return None;
        }
    }
    Some(buf)
}

fn write_domain(p: &Procs, gpu: *mut c_void, domain: u32, value_khz: i32) -> Result<(), i32> {
    let mut buf = [0u32; PSTATES_SIZE / 4];
    buf[0] = VERSION;
    buf[OFF_FLAG1 / 4] = 1;
    buf[OFF_FLAG2 / 4] = 1;
    buf[OFF_DOMAIN / 4] = domain;
    buf[OFF_VALUE / 4] = value_khz as u32;
    let status = unsafe { (p.set_pstates)(gpu, buf.as_mut_ptr()) };
    if status == NVAPI_OK {
        Ok(())
    } else {
        Err(status)
    }
}

/// 读取当前超频偏移：(核心 kHz, 显存 kHz)。
pub fn oc_state() -> Option<(i32, i32)> {
    let _g = LOCK.lock().ok()?;
    let p = procs()?;
    let gpu = acquire_gpu(p)?;
    let buf = read_pstates(p, gpu)?;
    Some((buf[OFF_VALUE / 4] as i32, buf[OFF_MEM_BACK / 4] as i32))
}

pub fn is_on() -> Option<bool> {
    oc_state().map(|(core, mem)| core != 0 || mem != 0)
}

/// 应用超频模式（需管理员权限），成功后回读校验。
pub fn set_oc(on: bool) -> Result<(), i32> {
    let _g = LOCK.lock().map_err(|_| -1)?;
    let p = procs().ok_or(-1)?;
    let gpu = acquire_gpu(p).ok_or(-2)?;
    let core = if on { OC_CORE_KHZ } else { 0 };
    let mem = if on { OC_MEM_KHZ } else { 0 };
    write_domain(p, gpu, DOMAIN_CORE, core)?;
    write_domain(p, gpu, DOMAIN_MEM, mem)?;
    let buf = read_pstates(p, gpu).ok_or(-3)?;
    let got_core = buf[OFF_VALUE / 4] as i32;
    let got_mem = buf[OFF_MEM_BACK / 4] as i32;
    if got_core == core && got_mem == mem {
        Ok(())
    } else {
        Err(-4)
    }
}
