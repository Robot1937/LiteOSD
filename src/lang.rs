//! 界面语言（中文 / English）。

use core::sync::atomic::{AtomicBool, Ordering};

use crate::win;

static EN: AtomicBool = AtomicBool::new(false);

/// 系统显示语言是否为中文（LANGID 主语言 ID = LANG_CHINESE 0x04）。
pub fn system_is_chinese() -> bool {
    let langid = unsafe { win::GetUserDefaultUILanguage() };
    (langid & 0x3FF) == 0x04
}

/// 未手动选择语言时的默认值：中文系统用中文，其余语言一律英文。
pub fn default_en() -> bool {
    !system_is_chinese()
}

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
