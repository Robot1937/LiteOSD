//! 界面语言（中文 / English）。

use core::sync::atomic::{AtomicBool, Ordering};

static EN: AtomicBool = AtomicBool::new(false);

pub fn is_en() -> bool {
    EN.load(Ordering::Relaxed)
}

pub fn set_en(en: bool) {
    EN.store(en, Ordering::Relaxed);
}

/// 按当前语言选择文案。
pub fn t(zh: &'static str, en: &'static str) -> &'static str {
    if is_en() {
        en
    } else {
        zh
    }
}
