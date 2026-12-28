//! 分层窗口 OSD：GDI+ 渲染一次到 32 位 DIB，动画只改 SourceConstantAlpha 与位置。

use core::ffi::c_void;
use core::mem::size_of;
use core::ptr::{null, null_mut};
use std::time::Instant;

use crate::gp::{self, GpObj, RectF};
use crate::lang;
use crate::win::*;
use crate::{wide, App};

const TIMER_ANIM: usize = 1;
const FRAME_MS: u32 = 15;
const FADE_IN_MS: f32 = 130.0;
const HOLD_MS: f32 = 1100.0;
const FADE_OUT_MS: f32 = 240.0;

// 逻辑像素（96 DPI 下）
const PANEL_W: f32 = 236.0;
const PANEL_H: f32 = 96.0;
const MARGIN: f32 = 14.0; // 阴影留白
const KEYCAP: f32 = 56.0;
const KEYCAP_X: f32 = 22.0;
const TEXT_X: f32 = 94.0; // 22 + 56 + 16
const BOTTOM_GAP: f32 = 72.0; // 面板底边距工作区底部

const COL_PANEL: u32 = 0xE81B202A;
const COL_BORDER: u32 = 0x33FFFFFF;
const COL_SHADOW: u32 = 0x0C000000;
const COL_TITLE: u32 = 0xFFF2F5FA;
const COL_BADGE_EDGE: u32 = 0x38FFFFFF;
const COL_ON_BADGE: u32 = 0xFF1FA855;
const COL_ON_BADGE_TEXT: u32 = 0xFFFFFFFF;
const COL_ON_SUB: u32 = 0xFF5BE08C;
const COL_OFF_BADGE: u32 = 0xFF3A4252;
const COL_OFF_BADGE_TEXT: u32 = 0xFFC3CAD6;
const COL_OFF_SUB: u32 = 0xFF98A2B3;

const COL_MODE_OFFICE: u32 = 0xFF2F7BF6;
const COL_MODE_OFFICE_SUB: u32 = 0xFF8AB8FF;
const COL_MODE_GAMING: u32 = 0xFFE8890C;
const COL_MODE_GAMING_SUB: u32 = 0xFFFBC15E;
const COL_MODE_TURBO: u32 = 0xFFE5484D;
const COL_MODE_TURBO_SUB: u32 = 0xFFFF8F94;
const COL_WARN_SUB: u32 = 0xFFFBBF24;
const COL_MODE_GEEK: u32 = 0xFF6D38E8;
const COL_MODE_GEEK_SUB: u32 = 0xFFC4B5FD;

/// 版本号来自 Cargo.toml（cargo 编译期注入）
pub const VERSION_TAG: &str = concat!("v", env!("CARGO_PKG_VERSION"));

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Toast {
    Caps(bool),
    Num(bool),
    /// 性能模式：1=办公 2=游戏 3=狂暴
    Mode(u8),
    /// 写入 EC 失败
    ModeFailed,
    /// 独显直连开/关（需重启生效）
    Dgpu(bool),
    /// 超频模式开/关
    Oc(bool),
    /// 联想性能模式：1=安静 2=均衡 3=性能 4=自定义
    LenovoMode(u8),
    /// 联想 ITS 智能模式（自动，ThinkBook 等）
    LenovoSmart,
    /// 联想性能模式需接通电源
    LenovoBlocked,
    /// 极客模式（狂暴 + 风扇全速 + 超频，联想为 SmartFanMode 4）
    Geek(bool),
    /// 极客模式需接通电源
    GeekBlocked,
    /// 后台服务压制开/关
    Boost(bool),
    /// 关于 / 当前版本
    About,
    /// 提权被拒绝 / 取消
    NeedAdmin,
    /// 写入失败
    OpFailed,
    /// 界面语言切换：false=中文 true=English
    Lang(bool),
    /// 输入法中英文状态：true=中文 false=英文
    Ime(bool),
}

struct Look {
    glyph: &'static str,
    glyph_px: f32,
    title: &'static str,
    subtitle: &'static str,
    badge: u32,
    badge_text: u32,
    sub: u32,
}

fn look(toast: Toast) -> Look {
    let on_off = |on: bool| -> &'static str {
        lang::t(if on { "已开启" } else { "已关闭" }, if on { "On" } else { "Off" })
    };
    let lock = |is_num: bool, on: bool| {
        let glyph = if is_num { "123" } else { "A" };
        let glyph_px = if is_num { 19.0 } else { 30.0 };
        Look {
            glyph,
            glyph_px,
            title: if is_num {
                lang::t("数字锁定", "Num Lock")
            } else {
                lang::t("大写锁定", "Caps Lock")
            },
            subtitle: on_off(on),
            badge: if on { COL_ON_BADGE } else { COL_OFF_BADGE },
            badge_text: if on { COL_ON_BADGE_TEXT } else { COL_OFF_BADGE_TEXT },
            sub: if on { COL_ON_SUB } else { COL_OFF_SUB },
        }
    };
    match toast {
        Toast::Caps(on) => lock(false, on),
        Toast::Num(on) => lock(true, on),
        Toast::Mode(1) => Look {
            glyph: lang::t("办", "O"),
            glyph_px: 27.0,
            title: lang::t("办公模式", "Office"),
            subtitle: lang::t("安静省电", "Power Saver"),
            badge: COL_MODE_OFFICE,
            badge_text: COL_ON_BADGE_TEXT,
            sub: COL_MODE_OFFICE_SUB,
        },
        Toast::Mode(2) => Look {
            glyph: lang::t("游", "G"),
            glyph_px: 27.0,
            title: lang::t("游戏模式", "Gaming"),
            subtitle: lang::t("均衡性能", "Balanced"),
            badge: COL_MODE_GAMING,
            badge_text: COL_ON_BADGE_TEXT,
            sub: COL_MODE_GAMING_SUB,
        },
        Toast::Mode(3) => Look {
            glyph: lang::t("狂", "T"),
            glyph_px: 27.0,
            title: lang::t("狂暴模式", "Turbo"),
            subtitle: lang::t("满血性能", "Max Performance"),
            badge: COL_MODE_TURBO,
            badge_text: COL_ON_BADGE_TEXT,
            sub: COL_MODE_TURBO_SUB,
        },
        Toast::Dgpu(on) => Look {
            glyph: lang::t("显", "D"),
            glyph_px: 27.0,
            title: lang::t("独显直连", "dGPU"),
            subtitle: lang::t(
                if on { "已开启 需重启" } else { "已关闭 需重启" },
                if on { "On · Reboot" } else { "Off · Reboot" },
            ),
            badge: if on { COL_ON_BADGE } else { COL_OFF_BADGE },
            badge_text: if on { COL_ON_BADGE_TEXT } else { COL_OFF_BADGE_TEXT },
            sub: if on { COL_ON_SUB } else { COL_OFF_SUB },
        },
        Toast::Oc(on) => Look {
            glyph: lang::t("超", "OC"),
            glyph_px: 27.0,
            title: lang::t("超频模式", "Overclock"),
            subtitle: on_off(on),
            badge: if on { COL_ON_BADGE } else { COL_OFF_BADGE },
            badge_text: if on { COL_ON_BADGE_TEXT } else { COL_OFF_BADGE_TEXT },
            sub: if on { COL_ON_SUB } else { COL_OFF_SUB },
        },
        Toast::LenovoMode(1) => Look {
            glyph: lang::t("静", "Q"),
            glyph_px: 27.0,
            title: lang::t("安静模式", "Quiet"),
            subtitle: lang::t("低噪省电", "Low Noise"),
            badge: COL_MODE_OFFICE,
            badge_text: COL_ON_BADGE_TEXT,
            sub: COL_MODE_OFFICE_SUB,
        },
        Toast::LenovoMode(2) => Look {
            glyph: lang::t("衡", "B"),
            glyph_px: 27.0,
            title: lang::t("均衡模式", "Balanced"),
            subtitle: lang::t("智能均衡", "Smart Balance"),
            badge: COL_MODE_GAMING,
            badge_text: COL_ON_BADGE_TEXT,
            sub: COL_MODE_GAMING_SUB,
        },
        Toast::LenovoSmart => Look {
            glyph: lang::t("智", "A"),
            glyph_px: 27.0,
            title: lang::t("智能模式", "Smart Mode"),
            subtitle: lang::t("自动调度", "Auto Tuning"),
            badge: COL_MODE_GAMING,
            badge_text: COL_ON_BADGE_TEXT,
            sub: COL_MODE_GAMING_SUB,
        },
        Toast::LenovoMode(3) => Look {
            glyph: lang::t("性", "P"),
            glyph_px: 27.0,
            title: lang::t("性能模式", "Performance"),
            subtitle: lang::t("满血释放", "Max Power"),
            badge: COL_MODE_TURBO,
            badge_text: COL_ON_BADGE_TEXT,
            sub: COL_MODE_TURBO_SUB,
        },
        Toast::LenovoMode(4) => Look {
            glyph: lang::t("极", "G"),
            glyph_px: 27.0,
            title: lang::t("极客模式", "Geek"),
            subtitle: lang::t("自定义释放", "Custom Boost"),
            badge: COL_MODE_GEEK,
            badge_text: COL_ON_BADGE_TEXT,
            sub: COL_MODE_GEEK_SUB,
        },
        Toast::LenovoMode(_) => Look {
            glyph: "!",
            glyph_px: 30.0,
            title: lang::t("切换失败", "Failed"),
            subtitle: lang::t("未知模式", "Unknown Mode"),
            badge: COL_OFF_BADGE,
            badge_text: COL_OFF_BADGE_TEXT,
            sub: COL_MODE_TURBO_SUB,
        },
        Toast::Geek(on) => Look {
            glyph: lang::t("极", "G"),
            glyph_px: 27.0,
            title: lang::t("极客模式", "Geek"),
            subtitle: lang::t(if on { "全速释放" } else { "已关闭" }, if on { "Full Throttle" } else { "Off" }),
            badge: if on { COL_MODE_GEEK } else { COL_OFF_BADGE },
            badge_text: if on { COL_ON_BADGE_TEXT } else { COL_OFF_BADGE_TEXT },
            sub: if on { COL_MODE_GEEK_SUB } else { COL_OFF_SUB },
        },
        Toast::GeekBlocked => Look {
            glyph: lang::t("极", "G"),
            glyph_px: 27.0,
            title: lang::t("极客模式", "Geek"),
            subtitle: lang::t("需接通电源", "AC Required"),
            badge: COL_OFF_BADGE,
            badge_text: COL_OFF_BADGE_TEXT,
            sub: COL_WARN_SUB,
        },
        Toast::LenovoBlocked => Look {
            glyph: lang::t("性", "P"),
            glyph_px: 27.0,
            title: lang::t("性能模式", "Performance"),
            subtitle: lang::t("需接通电源", "AC Required"),
            badge: COL_OFF_BADGE,
            badge_text: COL_OFF_BADGE_TEXT,
            sub: COL_WARN_SUB,
        },
        Toast::Boost(on) => Look {
            glyph: lang::t("压", "S"),
            glyph_px: 27.0,
            title: lang::t("服务压制", "Service Boost"),
            subtitle: lang::t(
                if on { "后台服务已暂停" } else { "后台服务已恢复" },
                if on { "Services Paused" } else { "Services Resumed" },
            ),
            badge: if on { COL_ON_BADGE } else { COL_OFF_BADGE },
            badge_text: if on { COL_ON_BADGE_TEXT } else { COL_OFF_BADGE_TEXT },
            sub: if on { COL_ON_SUB } else { COL_OFF_SUB },
        },
        Toast::About => Look {
            glyph: "i",
            glyph_px: 30.0,
            title: "LiteOSD",
            subtitle: VERSION_TAG,
            badge: COL_MODE_OFFICE,
            badge_text: COL_ON_BADGE_TEXT,
            sub: COL_MODE_OFFICE_SUB,
        },
        Toast::Ime(zh) => Look {
            glyph: if zh {
                "中"
            } else if lang::is_en() {
                "EN"
            } else {
                "英"
            },
            glyph_px: if !zh && lang::is_en() { 24.0 } else { 27.0 },
            title: lang::t("输入法", "Input Method"),
            subtitle: if zh {
                lang::t("中文", "Chinese")
            } else {
                lang::t("英文", "English")
            },
            badge: if zh { COL_MODE_OFFICE } else { COL_OFF_BADGE },
            badge_text: if zh { COL_ON_BADGE_TEXT } else { COL_OFF_BADGE_TEXT },
            sub: if zh { COL_MODE_OFFICE_SUB } else { COL_OFF_SUB },
        },
        Toast::Lang(en) => Look {
            glyph: if en { "En" } else { "中" },
            glyph_px: if en { 24.0 } else { 27.0 },
            title: lang::t("显示语言", "Language"),
            subtitle: if en { "English" } else { "简体中文" },
            badge: COL_MODE_OFFICE,
            badge_text: COL_ON_BADGE_TEXT,
            sub: COL_MODE_OFFICE_SUB,
        },
        Toast::NeedAdmin => Look {
            glyph: "!",
            glyph_px: 30.0,
            title: lang::t("需要权限", "Need Admin"),
            subtitle: lang::t("请允许权限请求", "Approve UAC"),
            badge: COL_OFF_BADGE,
            badge_text: COL_OFF_BADGE_TEXT,
            sub: COL_WARN_SUB,
        },
        Toast::OpFailed => Look {
            glyph: "!",
            glyph_px: 30.0,
            title: lang::t("操作失败", "Failed"),
            subtitle: lang::t("写入失败", "Write Failed"),
            badge: COL_OFF_BADGE,
            badge_text: COL_OFF_BADGE_TEXT,
            sub: COL_MODE_TURBO_SUB,
        },
        _ => Look {
            glyph: "!",
            glyph_px: 30.0,
            title: lang::t("切换失败", "Failed"),
            subtitle: lang::t("EC 无响应", "EC No Response"),
            badge: COL_OFF_BADGE,
            badge_text: COL_OFF_BADGE_TEXT,
            sub: COL_MODE_TURBO_SUB,
        },
    }
}

struct Surface {
    hdc: HDC,
    bmp: HBITMAP,
    old: HGDIOBJ,
    bits: *mut u32,
    w: i32,
    h: i32,
    scale: f32,
}

impl Surface {
    fn new(w: i32, h: i32, scale: f32) -> Option<Surface> {
        unsafe {
            let screen = GetDC(null_mut());
            let hdc = CreateCompatibleDC(screen);
            let mut bmi: BITMAPINFO = core::mem::zeroed();
            bmi.bmiHeader.biSize = size_of::<BITMAPINFOHEADER>() as u32;
            bmi.bmiHeader.biWidth = w;
            bmi.bmiHeader.biHeight = -h; // 自上而下
            bmi.bmiHeader.biPlanes = 1;
            bmi.bmiHeader.biBitCount = 32;
            bmi.bmiHeader.biCompression = BI_RGB;
            let mut bits: *mut c_void = null_mut();
            let bmp = CreateDIBSection(hdc, &bmi, DIB_RGB_COLORS, &mut bits, null_mut(), 0);
            ReleaseDC(null_mut(), screen);
            if hdc.is_null() || bmp.is_null() || bits.is_null() {
                if !hdc.is_null() {
                    DeleteDC(hdc);
                }
                return None;
            }
            let old = SelectObject(hdc, bmp as HGDIOBJ);
            Some(Surface {
                hdc,
                bmp,
                old,
                bits: bits as *mut u32,
                w,
                h,
                scale,
            })
        }
    }

    fn clear(&self) {
        unsafe { core::ptr::write_bytes(self.bits, 0, (self.w * self.h) as usize) };
    }
}

impl Drop for Surface {
    fn drop(&mut self) {
        unsafe {
            SelectObject(self.hdc, self.old);
            DeleteObject(self.bmp as HGDIOBJ);
            DeleteDC(self.hdc);
        }
    }
}

pub struct Osd {
    hwnd: HWND,
    surface: Option<Surface>,
    active: bool,
    shown: bool,
    t0: Instant,
}

impl Osd {
    pub fn new(hwnd: HWND) -> Self {
        Self {
            hwnd,
            surface: None,
            active: false,
            shown: false,
            t0: Instant::now(),
        }
    }

    pub fn show(&mut self, toast: Toast) {
        if self.hwnd.is_null() {
            return;
        }
        let scale = current_scale();
        let recreate = match &self.surface {
            Some(s) => s.scale != scale,
            None => true,
        };
        if recreate {
            let w = ((PANEL_W + MARGIN * 2.0) * scale).round() as i32;
            let h = ((PANEL_H + MARGIN * 2.0) * scale).round() as i32;
            self.surface = Surface::new(w, h, scale);
        }
        let Some(surf) = self.surface.as_ref() else {
            return;
        };
        render(surf, toast);
        unsafe { GdiFlush() };
        self.t0 = Instant::now();
        self.active = true;
        unsafe {
            SetTimer(self.hwnd, TIMER_ANIM, FRAME_MS, None);
        }
        self.tick();
        if self.active {
            unsafe {
                SetWindowPos(
                    self.hwnd,
                    HWND_TOPMOST,
                    0,
                    0,
                    0,
                    0,
                    SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE,
                );
            }
        }
    }

    pub fn tick(&mut self) {
        if !self.active {
            return;
        }
        let Some(surf) = self.surface.as_ref() else {
            self.finish();
            return;
        };
        let elapsed = self.t0.elapsed().as_secs_f32() * 1000.0;
        let (alpha, dy) = if elapsed < FADE_IN_MS {
            let k = elapsed / FADE_IN_MS;
            let eased = 1.0 - (1.0 - k).powi(3);
            (eased, (1.0 - eased) * 16.0)
        } else if elapsed < FADE_IN_MS + HOLD_MS {
            (1.0, 0.0)
        } else if elapsed < FADE_IN_MS + HOLD_MS + FADE_OUT_MS {
            let k = (elapsed - FADE_IN_MS - HOLD_MS) / FADE_OUT_MS;
            (1.0 - k, -8.0 * k)
        } else {
            self.finish();
            return;
        };

        let scale = surf.scale;
        let work = work_area();
        let x = work.left + (work.right - work.left - surf.w) / 2;
        let base_y = work.bottom - ((PANEL_H + MARGIN + BOTTOM_GAP) * scale).round() as i32;
        let y = base_y + (dy * scale).round() as i32;

        unsafe {
            let dst = POINT { x, y };
            let size = SIZE { cx: surf.w, cy: surf.h };
            let src = POINT { x: 0, y: 0 };
            let blend = BLENDFUNCTION {
                BlendOp: AC_SRC_OVER as u8,
                BlendFlags: 0,
                SourceConstantAlpha: (alpha.clamp(0.0, 1.0) * 255.0).round() as u8,
                AlphaFormat: AC_SRC_ALPHA as u8,
            };
            UpdateLayeredWindow(self.hwnd, null_mut(), &dst, &size, surf.hdc, &src, 0, &blend, ULW_ALPHA);
            if !self.shown {
                ShowWindow(self.hwnd, SW_SHOWNOACTIVATE);
                self.shown = true;
            }
        }
    }

    fn finish(&mut self) {
        self.active = false;
        self.shown = false;
        unsafe {
            KillTimer(self.hwnd, TIMER_ANIM);
            ShowWindow(self.hwnd, SW_HIDE);
        }
        crate::trim_working_set();
    }

    pub fn cleanup(&mut self) {
        self.finish();
        self.surface = None;
    }
}

pub fn create_window(hinst: HINSTANCE) -> HWND {
    unsafe {
        let cls = wide("LiteOsdPanel");
        let wc = WNDCLASSEXW {
            cbSize: size_of::<WNDCLASSEXW>() as u32,
            style: 0,
            lpfnWndProc: Some(panel_wndproc),
            cbClsExtra: 0,
            cbWndExtra: 0,
            hInstance: hinst,
            hIcon: null_mut(),
            hCursor: null_mut(),
            hbrBackground: null_mut(),
            lpszMenuName: null(),
            lpszClassName: cls.as_ptr(),
            hIconSm: null_mut(),
        };
        RegisterClassExW(&wc);
        let ex = WS_EX_LAYERED | WS_EX_TRANSPARENT | WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE;
        CreateWindowExW(
            ex,
            cls.as_ptr(),
            wide("LiteOSD Panel").as_ptr(),
            WS_POPUP,
            0,
            0,
            10,
            10,
            null_mut(),
            null_mut(),
            hinst,
            null(),
        )
    }
}

unsafe extern "system" fn panel_wndproc(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    if msg == WM_TIMER && wparam == TIMER_ANIM {
        let app = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *const App;
        if !app.is_null() {
            if let Ok(mut osd) = (*app).osd.try_borrow_mut() {
                osd.tick();
            }
        }
        return 0;
    }
    if msg == WM_MOUSEACTIVATE {
        return MA_NOACTIVATE as LRESULT;
    }
    DefWindowProcW(hwnd, msg, wparam, lparam)
}

fn current_scale() -> f32 {
    let dpi = unsafe { GetDpiForSystem() };
    if dpi == 0 {
        1.0
    } else {
        dpi as f32 / 96.0
    }
}

fn work_area() -> RECT {
    let mut rect: RECT = unsafe { core::mem::zeroed() };
    unsafe {
        SystemParametersInfoW(
            SPI_GETWORKAREA,
            0,
            &mut rect as *mut RECT as *mut c_void,
            0,
        )
    };
    rect
}

fn render(surf: &Surface, toast: Toast) {
    surf.clear();
    let look = look(toast);
    let s = surf.scale;
    let off = MARGIN * s;
    let pw = PANEL_W * s;
    let ph = PANEL_H * s;

    unsafe {
        let mut g: GpObj = null_mut();
        if gp::GdipCreateFromHDC(surf.hdc, &mut g) != 0 || g.is_null() {
            return;
        }
        gp::GdipSetSmoothingMode(g, gp::SMOOTHING_ANTIALIAS);
        gp::GdipSetTextRenderingHint(g, gp::TEXT_ANTIALIAS);
        gp::GdipSetPixelOffsetMode(g, gp::PIXEL_OFFSET_HIGH_QUALITY);

        // 柔和投影：多层低透明度圆角矩形叠加
        for i in (0..6).rev() {
            let grow = (i as f32 + 1.0) * 1.7 * s;
            fill_round_rect(
                g,
                off - grow,
                off - grow + 3.0 * s,
                pw + grow * 2.0,
                ph + grow * 2.0,
                20.0 * s + grow,
                COL_SHADOW,
            );
        }
        // 面板
        fill_round_rect(g, off, off, pw, ph, 20.0 * s, COL_PANEL);
        stroke_round_rect(
            g,
            off + 0.6 * s,
            off + 0.6 * s,
            pw - 1.2 * s,
            ph - 1.2 * s,
            19.4 * s,
            COL_BORDER,
            1.2 * s,
        );

        // 键帽
        let kx = off + KEYCAP_X * s;
        let ky = off + (PANEL_H - KEYCAP) / 2.0 * s;
        let ks = KEYCAP * s;
        fill_round_rect(g, kx, ky, ks, ks, 13.0 * s, look.badge);
        stroke_round_rect(g, kx + 1.0 * s, ky + 1.0 * s, ks - 2.0 * s, ks - 2.0 * s, 12.0 * s, COL_BADGE_EDGE, 1.4 * s);

        let en = lang::is_en();
        let family = if en {
            gp::font_family(&["Segoe UI", "Microsoft YaHei UI", "Microsoft YaHei"])
        } else {
            gp::font_family(&["Microsoft YaHei UI", "Microsoft YaHei", "Segoe UI"])
        };

        // 键帽字形居中
        {
            let font = gp::make_font(family, look.glyph_px * s, gp::FONT_STYLE_BOLD);
            let text = to_utf16(look.glyph);
            let (bx, by, bw, bh) = measure(g, &text, font);
            let tx = kx + (ks - bw) / 2.0 - bx;
            let ty = ky + (ks - bh) / 2.0 - by;
            draw_text(g, &text, font, tx, ty, look.badge_text);
            gp::GdipDeleteFont(font);
        }

        // 标题 + 状态两行（英文标题偏长，字号略收）
        let title_px = if en { 19.0 } else { 21.0 };
        let title_font = gp::make_font(family, title_px * s, gp::FONT_STYLE_BOLD);
        let sub_font = gp::make_font(family, 15.0 * s, gp::FONT_STYLE_REGULAR);
        let title_w = to_utf16(look.title);
        let sub_w = to_utf16(look.subtitle);
        let (tbx, tby, _, tbh) = measure(g, &title_w, title_font);
        let (sbx, sby, _, sbh) = measure(g, &sub_w, sub_font);
        let gap = 4.0 * s;
        let top = off + (ph - (tbh + gap + sbh)) / 2.0;
        let tx = off + TEXT_X * s;
        draw_text(g, &title_w, title_font, tx - tbx, top - tby, COL_TITLE);
        draw_text(g, &sub_w, sub_font, tx - sbx, top + tbh + gap - sby, look.sub);
        gp::GdipDeleteFont(title_font);
        gp::GdipDeleteFont(sub_font);

        gp::GdipDeleteFontFamily(family);
        gp::GdipDeleteGraphics(g);
    }
}

fn to_utf16(s: &str) -> Vec<u16> {
    s.encode_utf16().collect()
}

unsafe fn measure(g: GpObj, text: &[u16], font: GpObj) -> (f32, f32, f32, f32) {
    let mut fmt: GpObj = null_mut();
    gp::GdipCreateStringFormat(0, 0, &mut fmt);
    let layout = RectF { x: 0.0, y: 0.0, width: 2000.0, height: 400.0 };
    let mut bb = RectF::default();
    let mut fitted = 0i32;
    let mut lines = 0i32;
    gp::GdipMeasureString(g, text.as_ptr(), text.len() as i32, font, &layout, fmt, &mut bb, &mut fitted, &mut lines);
    gp::GdipDeleteStringFormat(fmt);
    (bb.x, bb.y, bb.width, bb.height)
}

unsafe fn draw_text(g: GpObj, text: &[u16], font: GpObj, x: f32, y: f32, argb: u32) {
    let mut fmt: GpObj = null_mut();
    gp::GdipCreateStringFormat(0, 0, &mut fmt);
    let mut brush: GpObj = null_mut();
    gp::GdipCreateSolidFill(argb, &mut brush);
    let layout = RectF { x, y, width: 2000.0, height: 400.0 };
    gp::GdipDrawString(g, text.as_ptr(), text.len() as i32, font, &layout, fmt, brush);
    gp::GdipDeleteBrush(brush);
    gp::GdipDeleteStringFormat(fmt);
}

unsafe fn round_rect_path(x: f32, y: f32, w: f32, h: f32, r: f32) -> GpObj {
    let r = r.min(w / 2.0).min(h / 2.0).max(0.0);
    let mut path: GpObj = null_mut();
    gp::GdipCreatePath(gp::FILL_ALTERNATE, &mut path);
    let d = r * 2.0;
    gp::GdipAddPathArc(path, x, y, d, d, 180.0, 90.0);
    gp::GdipAddPathArc(path, x + w - d, y, d, d, 270.0, 90.0);
    gp::GdipAddPathArc(path, x + w - d, y + h - d, d, d, 0.0, 90.0);
    gp::GdipAddPathArc(path, x, y + h - d, d, d, 90.0, 90.0);
    gp::GdipClosePathFigure(path);
    path
}

unsafe fn fill_round_rect(g: GpObj, x: f32, y: f32, w: f32, h: f32, r: f32, argb: u32) {
    let path = round_rect_path(x, y, w, h, r);
    let mut brush: GpObj = null_mut();
    gp::GdipCreateSolidFill(argb, &mut brush);
    gp::GdipFillPath(g, brush, path);
    gp::GdipDeleteBrush(brush);
    gp::GdipDeletePath(path);
}

unsafe fn stroke_round_rect(g: GpObj, x: f32, y: f32, w: f32, h: f32, r: f32, argb: u32, width: f32) {
    let path = round_rect_path(x, y, w, h, r);
    let mut pen: GpObj = null_mut();
    gp::GdipCreatePen1(argb, width, gp::UNIT_PIXEL, &mut pen);
    gp::GdipDrawPath(g, pen, path);
    gp::GdipDeletePen(pen);
    gp::GdipDeletePath(path);
}
