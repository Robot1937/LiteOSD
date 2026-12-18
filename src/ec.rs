//! 通过神舟 Control Center 的 EC 端口驱动（\\.\ReadAndWritePort）读写嵌入式控制器。
//! 协议与 Control Center 的 ECManager 完全一致：
//!   写: Write(108, 222) → Write(104, cmd)
//!   查询性能模式: cmd 17，读 104 得 1=办公 / 2=游戏 / 3=狂暴
//!   查询供电状态: cmd 5，读 104 得 3 表示已接通电源（仅此时允许狂暴模式）
//!   IOCTL 0x9C402004 读端口（1 字节入 / 1 字节出），0x9C402008 写端口（4 字节 {port,0,val,0}）

use core::ffi::c_void;
use core::ptr::null_mut;
use core::sync::atomic::{AtomicIsize, Ordering};
use std::sync::Mutex;

use crate::wide;
use crate::win::*;

const IOCTL_EC_READ: u32 = 0x9C402004;
const IOCTL_EC_WRITE: u32 = 0x9C402008;
const EC_CMD_PORT: u8 = 104; // 0x68
const EC_DATA_PORT: u8 = 108; // 0x6C

const CMD_QUERY_THERMAL: u8 = 17;
const CMD_QUERY_POWER: u8 = 5;
const CMD_QUERY_FAN_FULL: u8 = 16; // 返回 1=风扇全速开启 2=关闭
const CMD_FAN_FULL_ON: u8 = 14;
const CMD_FAN_FULL_OFF: u8 = 15;
const CMD_THERMAL_SELECT: u8 = 222;

static SEQ: Mutex<()> = Mutex::new(());
static DEVICE: AtomicIsize = AtomicIsize::new(0);

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum ModeError {
    NeedAc,
    Failed,
    Unavailable,
}

fn device() -> Option<HANDLE> {
    let cached = DEVICE.load(Ordering::Relaxed) as HANDLE;
    if !cached.is_null() {
        return Some(cached);
    }
    let path = wide("\\\\.\\ReadAndWritePort");
    let handle = unsafe {
        CreateFileW(
            path.as_ptr(),
            GENERIC_READ | GENERIC_WRITE,
            0,
            core::ptr::null(),
            OPEN_EXISTING,
            FILE_ATTRIBUTE_NORMAL,
            null_mut(),
        )
    };
    if handle.is_null() || handle == INVALID_HANDLE_VALUE {
        return None;
    }
    DEVICE.store(handle as isize, Ordering::Relaxed);
    Some(handle)
}

fn invalidate_device() {
    let handle = DEVICE.swap(0, Ordering::Relaxed) as HANDLE;
    if !handle.is_null() {
        unsafe { CloseHandle(handle) };
    }
}

/// 取得跨进程互斥体 Global\IO_Mutex，与 Control Center 串行访问 EC。
fn lock_io() -> Option<HANDLE> {
    let name = wide("Global\\IO_Mutex");
    let mutex = unsafe { CreateMutexW(core::ptr::null(), 0, name.as_ptr()) };
    if mutex.is_null() {
        return None;
    }
    let wait = unsafe { WaitForSingleObject(mutex, 3000) };
    if wait != WAIT_OBJECT_0 && wait != WAIT_ABANDONED {
        unsafe { CloseHandle(mutex) };
        return None;
    }
    Some(mutex)
}

fn unlock_io(mutex: HANDLE) {
    unsafe {
        ReleaseMutex(mutex);
        CloseHandle(mutex);
    }
}

fn port_write(dev: HANDLE, port: u8, value: u8) -> bool {
    let inbuf = [port, 0, value, 0];
    let mut returned = 0u32;
    unsafe {
        DeviceIoControl(
            dev,
            IOCTL_EC_WRITE,
            inbuf.as_ptr() as *const c_void,
            4,
            null_mut(),
            0,
            &mut returned,
            null_mut(),
        ) != 0
    }
}

fn port_read(dev: HANDLE, port: u8) -> Option<u8> {
    let inbuf = [port, 0u8, 0, 0];
    let mut out = [0u8; 1];
    let mut returned = 0u32;
    let ok = unsafe {
        DeviceIoControl(
            dev,
            IOCTL_EC_READ,
            inbuf.as_ptr() as *const c_void,
            1,
            out.as_mut_ptr() as *mut c_void,
            1,
            &mut returned,
            null_mut(),
        )
    };
    if ok != 0 {
        Some(out[0])
    } else {
        None
    }
}

fn read_thermal(dev: HANDLE) -> Option<u8> {
    for _ in 0..10 {
        if !port_write(dev, EC_DATA_PORT, CMD_THERMAL_SELECT) {
            return None;
        }
        unsafe { Sleep(10) };
        if !port_write(dev, EC_CMD_PORT, CMD_QUERY_THERMAL) {
            return None;
        }
        unsafe { Sleep(10) };
        if let Some(v) = port_read(dev, EC_CMD_PORT) {
            if (1..=3).contains(&v) {
                return Some(v);
            }
        }
    }
    None
}

fn read_power(dev: HANDLE) -> Option<u8> {
    for _ in 0..10 {
        if !port_write(dev, EC_DATA_PORT, CMD_THERMAL_SELECT) {
            return None;
        }
        unsafe { Sleep(10) };
        if !port_write(dev, EC_CMD_PORT, CMD_QUERY_POWER) {
            return None;
        }
        unsafe { Sleep(10) };
        if let Some(v) = port_read(dev, EC_CMD_PORT) {
            if v <= 3 {
                return Some(v);
            }
        }
    }
    None
}

/// 当前性能模式：1=办公，2=游戏，3=狂暴。
pub fn get_mode() -> Option<u8> {
    let _seq = SEQ.lock().ok()?;
    let mutex = lock_io()?;
    let result = match device() {
        Some(dev) => {
            let r = read_thermal(dev);
            if r.is_none() {
                invalidate_device();
            }
            r
        }
        None => None,
    };
    unlock_io(mutex);
    result
}

fn read_fan_full(dev: HANDLE) -> Option<bool> {
    for _ in 0..10 {
        if !port_write(dev, EC_DATA_PORT, CMD_THERMAL_SELECT) {
            return None;
        }
        unsafe { Sleep(10) };
        if !port_write(dev, EC_CMD_PORT, CMD_QUERY_FAN_FULL) {
            return None;
        }
        unsafe { Sleep(10) };
        if let Some(v) = port_read(dev, EC_CMD_PORT) {
            if v == 1 {
                return Some(true);
            }
            if v == 2 {
                return Some(false);
            }
        }
    }
    None
}

/// 风扇全速开关状态。
pub fn get_fan_full() -> Option<bool> {
    let _seq = SEQ.lock().ok()?;
    let mutex = lock_io()?;
    let result = match device() {
        Some(dev) => {
            let r = read_fan_full(dev);
            if r.is_none() {
                invalidate_device();
            }
            r
        }
        None => None,
    };
    unlock_io(mutex);
    result
}

/// 开关风扇全速（Control Center 的「风扇全速」），回读校验。
pub fn set_fan_full(on: bool) -> bool {
    let Ok(_seq) = SEQ.lock() else { return false };
    let Some(mutex) = lock_io() else {
        return false;
    };
    let result = (|| -> bool {
        let Some(dev) = device() else { return false };
        // 与 Control Center 一致，连发两次命令
        for _ in 0..2 {
            if !port_write(dev, EC_DATA_PORT, CMD_THERMAL_SELECT) {
                invalidate_device();
                return false;
            }
            unsafe { Sleep(10) };
            let cmd = if on { CMD_FAN_FULL_ON } else { CMD_FAN_FULL_OFF };
            if !port_write(dev, EC_CMD_PORT, cmd) {
                invalidate_device();
                return false;
            }
            unsafe { Sleep(10) };
        }
        for _ in 0..6 {
            unsafe { Sleep(20) };
            if read_fan_full(dev) == Some(on) {
                return true;
            }
        }
        false
    })();
    unlock_io(mutex);
    result
}

/// 供电状态：3 表示已接通电源。
pub fn get_power() -> Option<u8> {
    let _seq = SEQ.lock().ok()?;
    let mutex = lock_io()?;
    let result = match device() {
        Some(dev) => {
            let r = read_power(dev);
            if r.is_none() {
                invalidate_device();
            }
            r
        }
        None => None,
    };
    unlock_io(mutex);
    result
}

/// 切换性能模式并回读校验。
pub fn set_mode(target: u8) -> Result<(), ModeError> {
    if !(1..=3).contains(&target) {
        return Err(ModeError::Failed);
    }
    let _seq = SEQ.lock().map_err(|_| ModeError::Failed)?;
    let Some(mutex) = lock_io() else {
        return Err(ModeError::Unavailable);
    };
    let result = apply_mode(target);
    unlock_io(mutex);
    result
}

fn apply_mode(target: u8) -> Result<(), ModeError> {
    let dev = device().ok_or(ModeError::Unavailable)?;
    if target == 3 {
        match read_power(dev) {
            Some(3) => {}
            Some(_) => return Err(ModeError::NeedAc),
            None => {
                invalidate_device();
                return Err(ModeError::Failed);
            }
        }
    }
    for _ in 0..6 {
        if !port_write(dev, EC_DATA_PORT, CMD_THERMAL_SELECT) {
            invalidate_device();
            return Err(ModeError::Unavailable);
        }
        unsafe { Sleep(10) };
        if !port_write(dev, EC_CMD_PORT, target) {
            invalidate_device();
            return Err(ModeError::Unavailable);
        }
        unsafe { Sleep(30) };
        if read_thermal(dev) == Some(target) {
            return Ok(());
        }
    }
    Err(ModeError::Failed)
}
