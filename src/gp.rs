//! GDI+ 最小绑定：运行时从 gdiplus.dll 解析扁平 API，不依赖导入库。
#![allow(non_snake_case, dead_code)]

use core::ffi::c_void;
use core::ptr::null_mut;
use core::sync::atomic::{AtomicUsize, Ordering};
use std::sync::OnceLock;

use crate::win::{self, HDC, HMODULE};

pub type GpObj = *mut c_void;
type Status = i32;

pub const SMOOTHING_ANTIALIAS: i32 = 4;
pub const TEXT_ANTIALIAS: i32 = 4;
pub const PIXEL_OFFSET_HIGH_QUALITY: i32 = 2;
pub const FILL_ALTERNATE: i32 = 0;
pub const FONT_STYLE_REGULAR: i32 = 0;
pub const FONT_STYLE_BOLD: i32 = 1;
pub const UNIT_PIXEL: i32 = 2;

#[repr(C)]
struct StartupInput {
    version: u32,
    callback: *const c_void,
    no_background: i32,
    no_codecs: i32,
}

#[repr(C)]
#[derive(Clone, Copy, Default)]
pub struct RectF {
    pub x: f32,
    pub y: f32,
    pub width: f32,
    pub height: f32,
}

type FnStartup = unsafe extern "system" fn(*mut usize, *const StartupInput, *mut c_void) -> Status;
type FnShutdown = unsafe extern "system" fn(usize);
type FnFromHdc = unsafe extern "system" fn(HDC, *mut GpObj) -> Status;
type FnObj = unsafe extern "system" fn(GpObj) -> Status;
type FnObjI32 = unsafe extern "system" fn(GpObj, i32) -> Status;
type FnSolidFill = unsafe extern "system" fn(u32, *mut GpObj) -> Status;
type FnPen = unsafe extern "system" fn(u32, f32, i32, *mut GpObj) -> Status;
type FnCreatePath = unsafe extern "system" fn(i32, *mut GpObj) -> Status;
type FnArc = unsafe extern "system" fn(GpObj, f32, f32, f32, f32, f32, f32) -> Status;
type FnFillPath = unsafe extern "system" fn(GpObj, GpObj, GpObj) -> Status;
type FnFontFamilyFromName = unsafe extern "system" fn(*const u16, *mut c_void, *mut GpObj) -> Status;
type FnFont = unsafe extern "system" fn(GpObj, f32, i32, i32, *mut GpObj) -> Status;
type FnStringFormat = unsafe extern "system" fn(i32, u16, *mut GpObj) -> Status;
type FnMeasure = unsafe extern "system" fn(GpObj, *const u16, i32, GpObj, *const RectF, GpObj, *mut RectF, *mut i32, *mut i32) -> Status;
type FnDrawString = unsafe extern "system" fn(GpObj, *const u16, i32, GpObj, *const RectF, GpObj, GpObj) -> Status;

struct Api {
    startup: FnStartup,
    shutdown: FnShutdown,
    create_from_hdc: FnFromHdc,
    delete_graphics: FnObj,
    set_smoothing_mode: FnObjI32,
    set_text_rendering_hint: FnObjI32,
    set_pixel_offset_mode: FnObjI32,
    create_solid_fill: FnSolidFill,
    delete_brush: FnObj,
    create_pen1: FnPen,
    delete_pen: FnObj,
    create_path: FnCreatePath,
    delete_path: FnObj,
    add_path_arc: FnArc,
    close_path_figure: FnObj,
    fill_path: FnFillPath,
    draw_path: FnFillPath,
    get_generic_sans_serif: unsafe extern "system" fn(*mut GpObj) -> Status,
    create_font_family_from_name: FnFontFamilyFromName,
    delete_font_family: FnObj,
    create_font: FnFont,
    delete_font: FnObj,
    create_string_format: FnStringFormat,
    delete_string_format: FnObj,
    measure_string: FnMeasure,
    draw_string: FnDrawString,
}

static API: OnceLock<Option<Api>> = OnceLock::new();

unsafe fn sym<T: Copy>(lib: HMODULE, name: &[u8]) -> Option<T> {
    let proc = win::GetProcAddress(lib, name.as_ptr());
    if proc.is_null() {
        None
    } else {
        Some(core::mem::transmute_copy::<*const c_void, T>(&proc))
    }
}

unsafe fn load() -> Option<Api> {
    let lib_name: Vec<u16> = "gdiplus.dll".encode_utf16().chain(core::iter::once(0)).collect();
    let lib = win::LoadLibraryW(lib_name.as_ptr());
    if lib.is_null() {
        return None;
    }
    Some(Api {
        startup: sym(lib, b"GdiplusStartup\0")?,
        shutdown: sym(lib, b"GdiplusShutdown\0")?,
        create_from_hdc: sym(lib, b"GdipCreateFromHDC\0")?,
        delete_graphics: sym(lib, b"GdipDeleteGraphics\0")?,
        set_smoothing_mode: sym(lib, b"GdipSetSmoothingMode\0")?,
        set_text_rendering_hint: sym(lib, b"GdipSetTextRenderingHint\0")?,
        set_pixel_offset_mode: sym(lib, b"GdipSetPixelOffsetMode\0")?,
        create_solid_fill: sym(lib, b"GdipCreateSolidFill\0")?,
        delete_brush: sym(lib, b"GdipDeleteBrush\0")?,
        create_pen1: sym(lib, b"GdipCreatePen1\0")?,
        delete_pen: sym(lib, b"GdipDeletePen\0")?,
        create_path: sym(lib, b"GdipCreatePath\0")?,
        delete_path: sym(lib, b"GdipDeletePath\0")?,
        add_path_arc: sym(lib, b"GdipAddPathArc\0")?,
        close_path_figure: sym(lib, b"GdipClosePathFigure\0")?,
        fill_path: sym(lib, b"GdipFillPath\0")?,
        draw_path: sym(lib, b"GdipDrawPath\0")?,
        get_generic_sans_serif: sym(lib, b"GdipGetGenericFontFamilySansSerif\0")?,
        create_font_family_from_name: sym(lib, b"GdipCreateFontFamilyFromName\0")?,
        delete_font_family: sym(lib, b"GdipDeleteFontFamily\0")?,
        create_font: sym(lib, b"GdipCreateFont\0")?,
        delete_font: sym(lib, b"GdipDeleteFont\0")?,
        create_string_format: sym(lib, b"GdipCreateStringFormat\0")?,
        delete_string_format: sym(lib, b"GdipDeleteStringFormat\0")?,
        measure_string: sym(lib, b"GdipMeasureString\0")?,
        draw_string: sym(lib, b"GdipDrawString\0")?,
    })
}

fn api() -> Option<&'static Api> {
    API.get_or_init(|| unsafe { load() }).as_ref()
}

static TOKEN: AtomicUsize = AtomicUsize::new(0);

pub fn startup() -> bool {
    let Some(a) = api() else { return false };
    let input = StartupInput {
        version: 1,
        callback: core::ptr::null(),
        no_background: 0,
        no_codecs: 0,
    };
    let mut token = 0usize;
    let status = unsafe { (a.startup)(&mut token, &input, null_mut()) };
    if status != 0 {
        return false;
    }
    TOKEN.store(token, Ordering::Relaxed);
    true
}

pub fn shutdown() {
    let token = TOKEN.swap(0, Ordering::Relaxed);
    if token != 0 {
        if let Some(a) = api() {
            unsafe { (a.shutdown)(token) };
        }
    }
}

pub unsafe fn GdipCreateFromHDC(hdc: HDC, graphics: *mut GpObj) -> Status {
    match api() { Some(a) => (a.create_from_hdc)(hdc, graphics), None => -1 }
}
pub unsafe fn GdipDeleteGraphics(g: GpObj) -> Status {
    match api() { Some(a) => (a.delete_graphics)(g), None => -1 }
}
pub unsafe fn GdipSetSmoothingMode(g: GpObj, mode: i32) -> Status {
    match api() { Some(a) => (a.set_smoothing_mode)(g, mode), None => -1 }
}
pub unsafe fn GdipSetTextRenderingHint(g: GpObj, hint: i32) -> Status {
    match api() { Some(a) => (a.set_text_rendering_hint)(g, hint), None => -1 }
}
pub unsafe fn GdipSetPixelOffsetMode(g: GpObj, mode: i32) -> Status {
    match api() { Some(a) => (a.set_pixel_offset_mode)(g, mode), None => -1 }
}
pub unsafe fn GdipCreateSolidFill(color: u32, brush: *mut GpObj) -> Status {
    match api() { Some(a) => (a.create_solid_fill)(color, brush), None => -1 }
}
pub unsafe fn GdipDeleteBrush(brush: GpObj) -> Status {
    match api() { Some(a) => (a.delete_brush)(brush), None => -1 }
}
pub unsafe fn GdipCreatePen1(color: u32, width: f32, unit: i32, pen: *mut GpObj) -> Status {
    match api() { Some(a) => (a.create_pen1)(color, width, unit, pen), None => -1 }
}
pub unsafe fn GdipDeletePen(pen: GpObj) -> Status {
    match api() { Some(a) => (a.delete_pen)(pen), None => -1 }
}
pub unsafe fn GdipCreatePath(fill_mode: i32, path: *mut GpObj) -> Status {
    match api() { Some(a) => (a.create_path)(fill_mode, path), None => -1 }
}
pub unsafe fn GdipDeletePath(path: GpObj) -> Status {
    match api() { Some(a) => (a.delete_path)(path), None => -1 }
}
pub unsafe fn GdipAddPathArc(path: GpObj, x: f32, y: f32, w: f32, h: f32, start: f32, sweep: f32) -> Status {
    match api() { Some(a) => (a.add_path_arc)(path, x, y, w, h, start, sweep), None => -1 }
}
pub unsafe fn GdipClosePathFigure(path: GpObj) -> Status {
    match api() { Some(a) => (a.close_path_figure)(path), None => -1 }
}
pub unsafe fn GdipFillPath(g: GpObj, brush: GpObj, path: GpObj) -> Status {
    match api() { Some(a) => (a.fill_path)(g, brush, path), None => -1 }
}
pub unsafe fn GdipDrawPath(g: GpObj, pen: GpObj, path: GpObj) -> Status {
    match api() { Some(a) => (a.draw_path)(g, pen, path), None => -1 }
}
pub unsafe fn GdipDeleteFontFamily(family: GpObj) -> Status {
    match api() { Some(a) => (a.delete_font_family)(family), None => -1 }
}
pub unsafe fn GdipCreateFont(family: GpObj, em_size: f32, style: i32, unit: i32, font: *mut GpObj) -> Status {
    match api() { Some(a) => (a.create_font)(family, em_size, style, unit, font), None => -1 }
}
pub unsafe fn GdipDeleteFont(font: GpObj) -> Status {
    match api() { Some(a) => (a.delete_font)(font), None => -1 }
}
pub unsafe fn GdipCreateStringFormat(attr: i32, language: u16, format: *mut GpObj) -> Status {
    match api() { Some(a) => (a.create_string_format)(attr, language, format), None => -1 }
}
pub unsafe fn GdipDeleteStringFormat(format: GpObj) -> Status {
    match api() { Some(a) => (a.delete_string_format)(format), None => -1 }
}
pub unsafe fn GdipMeasureString(
    g: GpObj,
    string: *const u16,
    length: i32,
    font: GpObj,
    layout: *const RectF,
    format: GpObj,
    bounding_box: *mut RectF,
    codepoints_fitted: *mut i32,
    lines_filled: *mut i32,
) -> Status {
    match api() {
        Some(a) => (a.measure_string)(g, string, length, font, layout, format, bounding_box, codepoints_fitted, lines_filled),
        None => -1,
    }
}
pub unsafe fn GdipDrawString(
    g: GpObj,
    string: *const u16,
    length: i32,
    font: GpObj,
    layout: *const RectF,
    format: GpObj,
    brush: GpObj,
) -> Status {
    match api() { Some(a) => (a.draw_string)(g, string, length, font, layout, format, brush), None => -1 }
}

pub fn font_family(names: &[&str]) -> GpObj {
    let Some(a) = api() else { return null_mut() };
    for name in names {
        let w: Vec<u16> = name.encode_utf16().chain(core::iter::once(0)).collect();
        let mut family: GpObj = null_mut();
        let status = unsafe { (a.create_font_family_from_name)(w.as_ptr(), null_mut(), &mut family) };
        if status == 0 && !family.is_null() {
            return family;
        }
    }
    let mut family: GpObj = null_mut();
    unsafe { (a.get_generic_sans_serif)(&mut family) };
    family
}

pub fn make_font(family: GpObj, em_px: f32, style: i32) -> GpObj {
    let Some(a) = api() else { return null_mut() };
    let mut font: GpObj = null_mut();
    let status = unsafe { (a.create_font)(family, em_px, style, UNIT_PIXEL, &mut font) };
    if status != 0 {
        return null_mut();
    }
    font
}
