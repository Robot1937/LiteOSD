//! 系统托盘图标。

use core::mem::size_of;
use core::ptr::null_mut;
use crate::lang;
use crate::win::*;
use crate::{wide, App, WM_TRAY};

const TRAY_ID: u32 = 1;

fn icon_handle() -> HICON {
    unsafe {
        let hinst = GetModuleHandleW(core::ptr::null());
        // 资源 id 1 为 build.rs 嵌入的图标组
        let icon = LoadIconW(hinst, 1 as *const u16);
        if icon.is_null() {
            LoadIconW(null_mut(), IDI_APPLICATION)
        } else {
            icon
        }
    }
}

fn make_nid(app: &App) -> NOTIFYICONDATAW {
    let mut nid: NOTIFYICONDATAW = unsafe { core::mem::zeroed() };
    nid.cbSize = size_of::<NOTIFYICONDATAW>() as u32;
    nid.hWnd = app.hwnd;
    nid.uID = TRAY_ID;
    nid.uFlags = NIF_MESSAGE | NIF_ICON | NIF_TIP;
    nid.uCallbackMessage = WM_TRAY;
    nid.hIcon = icon_handle();
    let tip = wide(lang::t(
        "轻量 OSD · 左键预览 / 右键菜单",
        "LiteOSD · Left: preview / Right: menu",
    ));
    for (slot, ch) in nid.szTip.iter_mut().zip(tip) {
        *slot = ch;
    }
    nid
}

pub fn add(app: &App) {
    unsafe {
        let nid = make_nid(app);
        if Shell_NotifyIconW(NIM_ADD, &nid) != 0 {
            app.tray_added.set(true);
        }
    }
}

pub fn refresh_tip(app: &App) {
    if !app.tray_added.get() {
        return;
    }
    unsafe {
        let nid = make_nid(app);
        Shell_NotifyIconW(NIM_MODIFY, &nid);
    }
}

pub fn remove(app: &App) {
    if !app.tray_added.get() {
        return;
    }
    unsafe {
        let mut nid: NOTIFYICONDATAW = core::mem::zeroed();
        nid.cbSize = size_of::<NOTIFYICONDATAW>() as u32;
        nid.hWnd = app.hwnd;
        nid.uID = TRAY_ID;
        Shell_NotifyIconW(NIM_DELETE, &nid);
    }
    app.tray_added.set(false);
}
