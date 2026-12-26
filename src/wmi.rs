//! 最小 WMI COM 客户端（纯 FFI），用于联想性能模式：
//!   root\WMI : LENOVO_GAMEZONE_DATA
//!     GetSmartFanMode() -> Data: 1=安静 2=均衡 3=性能 4=自定义
//!     SetSmartFanMode(Data: int)
//!     IsSupportSmartFan() -> Data
//! 与 Lenovo Legion Toolkit 的调用方式一致。

use core::ffi::c_void;
use core::ptr::null_mut;

use crate::win::GUID;

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(core::iter::once(0)).collect()
}

const CLSID_WBEM_LOCATOR: GUID = GUID {
    data1: 0x4590_F811,
    data2: 0x1D3A,
    data3: 0x11D0,
    data4: [0x89, 0x1F, 0x00, 0xAA, 0x00, 0x4B, 0x2E, 0x24],
};
const IID_IWBEM_LOCATOR: GUID = GUID {
    data1: 0xDC12_A687,
    data2: 0x737F,
    data3: 0x11CF,
    data4: [0x88, 0x4D, 0x00, 0xAA, 0x00, 0x4B, 0x2E, 0x24],
};
const CLSCTX_INPROC_SERVER: u32 = 1;
const COINIT_MULTITHREADED: u32 = 0x0;
const RPC_E_CHANGED_MODE: i32 = -2147417850;
const VT_I4: u16 = 3;
const VT_I2: u16 = 2;
const VT_BOOL: u16 = 11;
const VT_I1: u16 = 16;
const VT_UI1: u16 = 17;
const VT_INT: u16 = 22;
const VT_UINT: u16 = 23;
const VT_BSTR: u16 = 8;
const VT_UI2: u16 = 18;
const VT_UI4: u16 = 19;

// IWbemServices vtable 索引（IUnknown 占 0..2；对照 wbemcli.idl）
const SVC_GET_OBJECT: usize = 6;
const SVC_EXEC_QUERY: usize = 20;
const SVC_EXEC_METHOD: usize = 24;
// IEnumWbemClassObject
const ENUM_NEXT: usize = 4;
// IWbemClassObject
const OBJ_GET: usize = 4;
const OBJ_PUT: usize = 5;
const OBJ_SPAWN_INSTANCE: usize = 15;
const OBJ_GET_METHOD: usize = 19;
// IWbemLocator
const LOCATOR_CONNECT_SERVER: usize = 3;

#[repr(C)]
struct VARIANT {
    vt: u16,
    r1: u16,
    r2: u16,
    r3: u16,
    data: [usize; 2],
}

impl VARIANT {
    fn zero() -> Self {
        VARIANT { vt: 0, r1: 0, r2: 0, r3: 0, data: [0, 0] }
    }
    fn i4(v: i32) -> Self {
        let mut x = Self::zero();
        x.vt = VT_I4;
        x.data[0] = v as isize as usize;
        x
    }
    fn as_i32(&self) -> Option<i32> {
        match self.vt {
            VT_I4 => Some(self.data[0] as i32),
            VT_UI4 => Some(self.data[0] as u32 as i32),
            VT_I2 => Some(self.data[0] as u16 as i16 as i32),
            VT_UI2 => Some(self.data[0] as u16 as i32),
            // WMI 部分模型用 VT_BOOL 返回支持标志（true = 0xFFFF），按整数 1 处理
            VT_BOOL => Some(if (self.data[0] as u16) != 0 { 1 } else { 0 }),
            VT_I1 => Some(self.data[0] as u8 as i8 as i32),
            VT_UI1 => Some(self.data[0] as u8 as i32),
            VT_INT => Some(self.data[0] as i32),
            VT_UINT => Some(self.data[0] as u32 as i32),
            _ => None,
        }
    }
}

/// WMI 方法入参
enum Param<'a> {
    Int(&'a str, i32),
}

#[link(name = "ole32")]
extern "system" {
    fn CoInitializeEx(reserved: *mut c_void, coinit: u32) -> i32;
    fn CoInitializeSecurity(
        sec_desc: *mut c_void,
        authn_svc: i32,
        authz_svc: *mut c_void,
        server_princ_name: *mut c_void,
        authn_level: u32,
        imp_level: u32,
        auth_list: *mut c_void,
        capabilities: u32,
        reserved: *mut c_void,
    ) -> i32;
    fn CoCreateInstance(
        rclsid: *const GUID,
        outer: *mut c_void,
        clsctx: u32,
        riid: *const GUID,
        ppv: *mut *mut c_void,
    ) -> i32;
    fn CoSetProxyBlanket(
        proxy: *mut c_void,
        authn_svc: u32,
        authz_svc: u32,
        server_princ_name: *const u16,
        authn_level: u32,
        imp_level: u32,
        auth_info: *mut c_void,
        capabilities: u32,
    ) -> i32;
}

#[link(name = "oleaut32")]
extern "system" {
    fn SysAllocString(s: *const u16) -> *mut u16;
    fn SysFreeString(s: *mut u16);
    fn VariantClear(v: *mut VARIANT) -> i32;
}

fn bstr(s: &str) -> *mut u16 {
    let w = wide(s);
    unsafe { SysAllocString(w.as_ptr()) }
}

unsafe fn release(obj: *mut c_void) {
    if !obj.is_null() {
        let vt = *(obj as *const *const *const c_void);
        let f: unsafe extern "system" fn(*mut c_void) -> u32 = core::mem::transmute(*vt.add(2));
        f(obj);
    }
}

thread_local! {
    static SERVICES: core::cell::Cell<isize> = const { core::cell::Cell::new(0) };
}

fn services() -> Option<*mut c_void> {
    let cached = SERVICES.with(|c| c.get());
    if cached != 0 {
        return Some(cached as *mut c_void);
    }
    // 首次失败不缓存（开机自启时 WMI 可能尚未就绪），下次调用可重试
    let svc = unsafe { connect_with("ROOT\\WMI") };
    if let Some(p) = svc {
        SERVICES.with(|c| c.set(p as isize));
    }
    svc
}

unsafe fn connect_with(namespace: &str) -> Option<*mut c_void> {
    let hr = CoInitializeEx(null_mut(), COINIT_MULTITHREADED);
    if hr < 0 && hr != RPC_E_CHANGED_MODE {
        return None;
    }
    // 进程级安全默认值（仅首次生效，重复调用可忽略）
    let _ = CoInitializeSecurity(null_mut(), -1, null_mut(), null_mut(), 0, 3, null_mut(), 0, null_mut());
    let mut locator: *mut c_void = null_mut();
    let hr = CoCreateInstance(
        &CLSID_WBEM_LOCATOR,
        null_mut(),
        CLSCTX_INPROC_SERVER,
        &IID_IWBEM_LOCATOR,
        &mut locator,
    );
    if hr < 0 || locator.is_null() {
        return None;
    }
    type ConnectServerFn = unsafe extern "system" fn(
        *mut c_void,
        *mut u16,
        *mut u16,
        *mut u16,
        *mut u16,
        i32,
        *mut u16,
        *mut c_void,
        *mut *mut c_void,
    ) -> i32;
    let vt = *(locator as *const *const *const c_void);
    let connect_server: ConnectServerFn = core::mem::transmute(*vt.add(LOCATOR_CONNECT_SERVER));
    let ns = bstr(namespace);
    let mut svc: *mut c_void = null_mut();
    let hr = connect_server(locator, ns, null_mut(), null_mut(), null_mut(), 0, null_mut(), null_mut(), &mut svc);
    SysFreeString(ns);
    release(locator);
    if hr < 0 || svc.is_null() {
        return None;
    }
    // WinNT 身份验证 + 模拟级别
    let _ = CoSetProxyBlanket(svc, 10, 0, core::ptr::null(), 3, 3, null_mut(), 0);
    Some(svc)
}

/// 执行 WQL 查询，返回第一个实例对象的 __PATH。
fn query_first_instance_path(svc: *mut c_void, wql: &str) -> Option<String> {
    unsafe {
        type ExecQueryFn = unsafe extern "system" fn(*mut c_void, *mut u16, *mut u16, i32, *mut c_void, *mut *mut c_void) -> i32;
        let vt = *(svc as *const *const *const c_void);
        let exec_query: ExecQueryFn = core::mem::transmute(*vt.add(SVC_EXEC_QUERY));
        let lang = bstr("WQL");
        let q = bstr(wql);
        let mut enumerator: *mut c_void = null_mut();
        let hr = exec_query(svc, lang, q, 0, null_mut(), &mut enumerator);
        SysFreeString(lang);
        SysFreeString(q);
        if hr < 0 || enumerator.is_null() {
            return None;
        }
        type NextFn = unsafe extern "system" fn(*mut c_void, i32, u32, *mut *mut c_void, *mut u32) -> i32;
        let evt = *(enumerator as *const *const *const c_void);
        let next: NextFn = core::mem::transmute(*evt.add(ENUM_NEXT));
        let mut obj: *mut c_void = null_mut();
        let mut returned = 0u32;
        let hr = next(enumerator, -1, 1, &mut obj, &mut returned);
        release(enumerator);
        if hr < 0 || returned == 0 || obj.is_null() {
            return None;
        }
        type GetFn = unsafe extern "system" fn(*mut c_void, *const u16, i32, *mut VARIANT, *mut c_void, *mut c_void) -> i32;
        let ovt = *(obj as *const *const *const c_void);
        let get: GetFn = core::mem::transmute(*ovt.add(OBJ_GET));
        let name = bstr("__PATH");
        let mut var = VARIANT::zero();
        let hr = get(obj, name, 0, &mut var, null_mut(), null_mut());
        SysFreeString(name);
        release(obj);
        if hr < 0 || var.vt != VT_BSTR || var.data[0] == 0 {
            return None;
        }
        let b = var.data[0] as *const u16;
        let mut len = 0usize;
        while *b.add(len) != 0 {
            len += 1;
        }
        let s = String::from_utf16_lossy(core::slice::from_raw_parts(b, len));
        VariantClear(&mut var);
        Some(s)
    }
}

struct ObjectGuard(*mut c_void);
impl Drop for ObjectGuard {
    fn drop(&mut self) {
        unsafe { release(self.0) };
    }
}

/// 调用 WMI 方法。
/// - `class_path`: 类路径（GetMethod 只支持类对象，不能传实例对象）
/// - `path`: 实例路径（ExecMethod 目标）
/// - `params`: 入参
/// - `out_prop`: 可选，从出参对象读取的整型属性名
unsafe fn invoke_method(
    svc: *mut c_void,
    class_path: &str,
    path: &str,
    method: &str,
    params: &[Param],
    out_prop: Option<&str>,
) -> Option<i32> {
    let vt = *(svc as *const *const *const c_void);
    type GetObjectFn = unsafe extern "system" fn(*mut c_void, *mut u16, i32, *mut c_void, *mut *mut c_void, *mut *mut c_void) -> i32;
    let get_object: GetObjectFn = core::mem::transmute(*vt.add(SVC_GET_OBJECT));
    let class_b = bstr(class_path);
    let mut cls: *mut c_void = null_mut();
    let hr = get_object(svc, class_b, 0, null_mut(), &mut cls, null_mut());
    SysFreeString(class_b);
    if hr < 0 || cls.is_null() {
        return None;
    }
    let cls = ObjectGuard(cls);

    type GetMethodFn = unsafe extern "system" fn(*mut c_void, *mut u16, i32, *mut *mut c_void, *mut *mut c_void) -> i32;
    let cvt = *(cls.0 as *const *const *const c_void);
    let get_method: GetMethodFn = core::mem::transmute(*cvt.add(OBJ_GET_METHOD));
    let method_b = bstr(method);
    let mut in_sig: *mut c_void = null_mut();
    let mut out_sig: *mut c_void = null_mut();
    let hr = get_method(cls.0, method_b, 0, &mut in_sig, &mut out_sig);
    if hr < 0 {
        SysFreeString(method_b);
        release(out_sig);
        return None;
    }
    let in_sig = ObjectGuard(in_sig);
    let _out_sig = ObjectGuard(out_sig);

    let mut in_params: *mut c_void = null_mut();
    if !in_sig.0.is_null() {
        type SpawnFn = unsafe extern "system" fn(*mut c_void, i32, *mut *mut c_void) -> i32;
        let ivt = *(in_sig.0 as *const *const *const c_void);
        let spawn: SpawnFn = core::mem::transmute(*ivt.add(OBJ_SPAWN_INSTANCE));
        let hr = spawn(in_sig.0, 0, &mut in_params);
        if hr < 0 || in_params.is_null() {
            SysFreeString(method_b);
            return None;
        }
        type PutFn = unsafe extern "system" fn(*mut c_void, *const u16, i32, *const VARIANT, i32) -> i32;
        let pvt = *(in_params as *const *const *const c_void);
        let put: PutFn = core::mem::transmute(*pvt.add(OBJ_PUT));
        for param in params {
            let Param::Int(name, v) = param;
            let name_b = bstr(name);
            let var = VARIANT::i4(*v);
            let hr = put(in_params, name_b, 0, &var, 0);
            SysFreeString(name_b);
            if hr < 0 {
                SysFreeString(method_b);
                release(in_params);
                return None;
            }
        }
    } else if !params.is_empty() {
        // 方法没有入参签名却需要传参，视为不可用
        SysFreeString(method_b);
        return None;
    }
    let in_params = ObjectGuard(in_params);

    type ExecMethodFn = unsafe extern "system" fn(
        *mut c_void,
        *mut u16,
        *mut u16,
        i32,
        *mut c_void,
        *mut c_void,
        *mut *mut c_void,
        *mut *mut c_void,
    ) -> i32;
    let exec_method: ExecMethodFn = core::mem::transmute(*vt.add(SVC_EXEC_METHOD));
    let path_b = bstr(path);
    let mut out_params: *mut c_void = null_mut();
    let hr = exec_method(svc, path_b, method_b, 0, null_mut(), in_params.0, &mut out_params, null_mut());
    SysFreeString(method_b);
    SysFreeString(path_b);
    let out_params = ObjectGuard(out_params);
    if hr < 0 {
        return None;
    }
    match out_prop {
        None => Some(0),
        Some(prop) => {
            if out_params.0.is_null() {
                return None;
            }
            type GetFn = unsafe extern "system" fn(*mut c_void, *const u16, i32, *mut VARIANT, *mut c_void, *mut c_void) -> i32;
            let ovt = *(out_params.0 as *const *const *const c_void);
            let get: GetFn = core::mem::transmute(*ovt.add(OBJ_GET));
            let name = bstr(prop);
            let mut var = VARIANT::zero();
            let hr = get(out_params.0, name, 0, &mut var, null_mut(), null_mut());
            SysFreeString(name);
            if hr < 0 {
                return None;
            }
            let v = var.as_i32();
            VariantClear(&mut var);
            v
        }
    }
}

const GAMEZONE_QUERY: &str = "SELECT * FROM LENOVO_GAMEZONE_DATA";

fn gamezone_path() -> Option<(*mut c_void, String)> {
    let svc = services()?;
    let path = query_first_instance_path(svc, GAMEZONE_QUERY)?;
    Some((svc, path))
}

const GAMEZONE_CLASS: &str = "LENOVO_GAMEZONE_DATA";

/// 联想是否支持 SmartFan（性能模式）控制；为真时同时返回当前模式值 1/2/3/4。
pub fn lenovo_state() -> Option<(bool, Option<u8>)> {
    let (svc, path) = gamezone_path()?;
    let flag = unsafe { invoke_method(svc, GAMEZONE_CLASS, &path, "IsSupportSmartFan", &[], Some("Data")) }.unwrap_or(0) > 0;
    let mode = unsafe { invoke_method(svc, GAMEZONE_CLASS, &path, "GetSmartFanMode", &[], Some("Data")) }
        .filter(|v| (1..=4).contains(v))
        .map(|v| v as u8);
    // 某些机型 IsSupportSmartFan 不可用/返回 0，但 GetSmartFanMode 能读到合法档位，同样视为支持
    Some((flag || mode.is_some(), mode))
}

/// 读取当前联想性能模式（1=安静 2=均衡 3=性能 4=自定义）。
pub fn lenovo_get_mode() -> Option<u8> {
    let (svc, path) = gamezone_path()?;
    unsafe { invoke_method(svc, GAMEZONE_CLASS, &path, "GetSmartFanMode", &[], Some("Data")) }
        .filter(|v| (1..=4).contains(v))
        .map(|v| v as u8)
}

/// 设置联想性能模式（1=安静 2=均衡 3=性能）。
pub fn lenovo_set_mode(mode: u8) -> bool {
    let Some((svc, path)) = gamezone_path() else {
        return false;
    };
    unsafe { invoke_method(svc, GAMEZONE_CLASS, &path, "SetSmartFanMode", &[Param::Int("Data", mode as i32)], None) }.is_some()
}
