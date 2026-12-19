# LiteOSD 项目概览

> 基于仓库默认分支 `main`（当前 `884fab3`，tag `v1.8.2`）静态阅读整理，未执行构建、安装或任何硬件/注册表写入。
> 目标读者：新接手或需要评估该项目的开发/维护人员。

## 1. 项目定位

LiteOSD 是一个 Windows 10/11 x64 的常驻托盘小工具，把两类功能合进一个约 570 KB 的单文件 exe：

1. **锁定键 OSD**：Caps Lock / Num Lock（以及输入法中英文切换）在屏幕底部弹出圆角半透明提示。
2. **笔记本性能模式调度**：
   - 神舟（Hasee/Clevo）：办公 / 游戏 / 狂暴、独显直连、超频、极客模式（狂暴 + 风扇全速 + 超频）；
   - 联想（Legion）：安静 / 均衡 / 性能 / 极客（WMI `LENOVO_GAMEZONE_DATA`）。

核心工程约束（贯穿全部代码）：

- **零第三方 crate**：`Cargo.toml` 无 `[dependencies]`，`Cargo.lock` 只有本项目一个包；所有 Win32/GDI+/WMI/NVAPI 调用均为手写 FFI。
- **单 exe、无运行库**：GNU 工具链构建，运行时按需 `LoadLibrary` 解析 gdiplus / nvapi64 / powrprof / imm32。
- **轻量常驻**：主线程消息循环 + 1 个 2 秒轮询线程；OSD 渲染一次到 32 位 DIB，动画只改 alpha 与位置。
- **危险写入走提权辅助进程**：UEFI 变量（独显直连）与 NVAPI 超频通过 `ShellExecuteExW("runas")` 重新拉起自身执行。

## 2. 技术栈

| 类别 | 选型 | 位置 |
| --- | --- | --- |
| 语言 / 版本 | Rust edition 2021，`rust-version` 未声明（README 写作「Rust 1.100」，疑为笔误） | [Cargo.toml](../Cargo.toml#L1-L6) |
| 目标平台 | `x86_64-pc-windows-gnu`，Windows 10/11 x64 | [DEVELOPMENT.md](DEVELOPMENT.md#L13-L41) |
| 界面 / 渲染 | 纯 Win32 分层窗口（`WS_EX_LAYERED`）+ `UpdateLayeredWindow` + GDI+ 扁平 API | [osd.rs](../src/osd.rs#L472-L506)、[gp.rs](../src/gp.rs#L95-L133) |
| 输入 | `WH_KEYBOARD_LL` 全局键盘钩子、`RegisterHotKey`、`SetWinEventHook`（IME 事件） | [main.rs](../src/main.rs#L706-L758)、[main.rs](../src/main.rs#L966-L977) |
| 托盘 / 菜单 | `Shell_NotifyIconW` + `TrackPopupMenu(TPM_RETURNCMD)` | [tray.rs](../src/tray.rs)、[main.rs](../src/main.rs#L476-L590) |
| 神舟 EC 通信 | `\\.\ReadAndWritePort` 驱动 + `DeviceIoControl`（IOCTL `0x9C402004` / `0x9C402008`） | [ec.rs](../src/ec.rs#L16-L28) |
| UEFI 变量 | `Get/SetFirmwareEnvironmentVariableW` + `SeSystemEnvironmentPrivilege` | [dgpu.rs](../src/dgpu.rs#L14-L98) |
| 显卡超频 | NVAPI `nvapi_QueryInterface` → `Get/SetPstates20` | [nvapi.rs](../src/nvapi.rs#L17-L76) |
| 联想 WMI | 手写 COM vtable 调用（`IWbemLocator` / `IWbemServices`） | [wmi.rs](../src/wmi.rs#L38-L50) |
| 电源模式联动 | `powrprof.dll!PowerSetActiveOverlayScheme`（运行时解析） | [power.rs](../src/power.rs#L22-L57) |
| 输入法状态 | `imm32.dll!ImmGetDefaultIMEWnd` + `WM_IME_CONTROL/IMC_GETCONVERSIONMODE` | [ime.rs](../src/ime.rs#L38-L70) |
| 打包 | Inno Setup 7（`installer/LiteOSD.iss`，中文向导） | [LiteOSD.iss](../installer/LiteOSD.iss) |
| 图标 / 资源 | `build.rs` 纯 Rust 生成 PNG/ICO，并手写 COFF `.rsrc` 段嵌入 exe | [build.rs](../build.rs#L17-L193) |
| 发布优化 | `opt-level="z"` + `lto` + `codegen-units=1` + `panic="abort"` + `strip` | [Cargo.toml](../Cargo.toml#L12-L17) |

链接的系统库只有 7 个：kernel32、user32、shell32、gdi32、advapi32、ole32、oleaut32。**代码中没有任何网络 API**，也无遥测。

## 3. 目录结构

```text
LiteOSD/
├── Cargo.toml / Cargo.lock        # 无外部依赖；release 体积优化
├── build.rs                       # 生成 assets/app.ico + 手写 COFF 资源段（314 行）
├── build.bat                      # subst X: 后 cargo build（规避 GNU 工具链中文路径）
├── assets/app.ico                 # build.rs 产物（已入库，安装包复用）
├── installer/
│   ├── LiteOSD.iss                # Inno Setup 脚本
│   └── ChineseSimplified.isl      # 安装向导中文语言文件
├── docs/
│   ├── DEVELOPMENT.md             # 开发手册：环境/代码导读/扩展/验收/发版
│   ├── PROJECT_OVERVIEW.md        # 本文档
│   └── daily-review/2026-12-19.md # 历史日报（内容对应 v1.5.0，引用已不存在的提交）
├── README.md                      # 功能、协议备忘、里程碑
├── LICENSE                        # MIT
└── src/                           # 14 个模块，约 3,902 行
    ├── main.rs      (1002)        # 入口、平台识别、菜单、钩子、提权、轮询
    ├── osd.rs       ( 691)        # 分层窗口 OSD：绘制、Toast 样式、动画
    ├── win.rs       ( 543)        # 手写最小 Win32 FFI（结构体/常量/导入）
    ├── wmi.rs       ( 404)        # 联想 WMI COM 客户端
    ├── gp.rs        ( 274)        # GDI+ 运行时绑定
    ├── ec.rs        ( 272)        # 神舟 EC 端口读写
    ├── nvapi.rs     ( 158)        # 神舟超频（NVAPI Pstates20）
    ├── dgpu.rs      ( 140)        # 神舟独显直连（UEFI SaSetup）
    ├── settings.rs  ( 121)        # HKCU\Software\LiteOSD 持久化
    ├── tray.rs      (  73)        # 托盘图标与提示
    ├── ime.rs       (  71)        # 输入法中英文状态探测
    ├── autostart.rs (  60)        # HKCU Run 自启读写
    ├── power.rs     (  58)        # Windows 电源模式联动
    └── lang.rs      (  35)        # 中英文界面开关
```

## 4. 核心模块及职责

| 模块 | 职责 | 关键入口 |
| --- | --- | --- |
| [main.rs](../src/main.rs) | 进程入口；平台识别（EC 可访问→神舟，否则 WMI→联想）；托盘菜单与命令分发；键盘/IME 事件；提权辅助模式；2 秒轮询；启动恢复 | `main()` L866、`show_menu()` L476、`main_wndproc()` L593、`keyboard_hook()` L706、`try_elevated_mode()` L188、`toggle_geek()` L331、`start_mode_watcher()` L833、`restore_on_startup()` L798 |
| [osd.rs](../src/osd.rs) | 一个分层窗口 + 32 位 DIB；`Toast` 枚举描述所有提示样式；淡入 130ms / 停留 1100ms / 淡出 240ms；`WS_EX_TRANSPARENT` 鼠标穿透、`SW_SHOWNOACTIVATE` 不抢焦点 | `Toast` L54、`look()` L95、`Osd::show()` L384、`tick()` L409、`render()` L546、`create_window()` L472 |
| [win.rs](../src/win.rs) | 全部 Win32 类型、结构体、常量与 `#[link]` 导入；注释说明 Unicode 版 `lpGuid` 是字符串等坑 | 各 `extern "system"` 块 L313-L543 |
| [ec.rs](../src/ec.rs) | 神舟 EC：性能模式（cmd 17 读 / 目标值写）、风扇全速（cmd 16 读、14/15 写）；`SEQ` 进程内锁 + `Global\IO_Mutex` 跨进程串行；写后回读校验；失败时 `invalidate_device()` | `get_mode()` L149、`set_mode()` L241、`get_fan_full()` L189、`set_fan_full()` L207 |
| [dgpu.rs](../src/dgpu.rs) | 读改写 UEFI 变量 `SaSetup`：`[0xB1]=1` 独显 / `0` 混合，`[0xB7]=0`；非管理员时用显示适配器枚举推断状态 | `apply()` L72、`state_display()` L109 |
| [nvapi.rs](../src/nvapi.rs) | NVAPI 懒加载；P0 核心 +100 MHz、显存 +400 MHz；`SetPstates20` 后 `GetPstates20` 回读 | `oc_state()` L129、`is_on()` L137、`set_oc()` L142 |
| [wmi.rs](../src/wmi.rs) | 极简 WMI：`CoCreateInstance` → `ConnectServer("ROOT\\WMI")` → `ExecQuery` 取实例 `__PATH` → `ExecMethod`；`thread_local` 缓存 `IWbemServices` | `lenovo_state()` L381、`lenovo_get_mode()` L391、`lenovo_set_mode()` L399 |
| [power.rs](../src/power.rs) | 神舟/联想模式 → Windows 电源「平衡 / 最佳性能」overlay；API 缺失静默跳过 | `sync_hasee()` L43、`sync_lenovo()` L52 |
| [ime.rs](../src/ime.rs) | 只读探测前台窗口输入法：先判键盘布局（0804/0404/0C04/1004），再向 IME 窗口发 `IMC_GETCONVERSIONMODE`，`r & 1` 为中文 | `query_chinese()` L38 |
| [settings.rs](../src/settings.rs) | `HKCU\Software\LiteOSD` DWORD：`LastHaseeMode`（兼容旧 `LastMode`）/`LastLenovoMode`/`LastOc`/`LastFanFull`/`Lang` | 各 `load_*` / `save_*` |
| [autostart.rs](../src/autostart.rs) | `HKCU\...\Run` 的 `LiteOSD` 值读写，写入当前 exe 全路径（带引号） | `is_enabled()` L11、`set_enabled()` L28 |
| [tray.rs](../src/tray.rs) | 托盘图标：`NIM_ADD/MODIFY/DELETE`；监听 `TaskbarCreated` 以便 explorer 重启后恢复 | `add()` L42、`refresh_tip()` L51、`remove()` L61 |
| [lang.rs](../src/lang.rs) | 全局 `AtomicBool`；未选择语言时按 `GetUserDefaultUILanguage()` 主语言 ID 判定 | `is_en()` L20、`t(zh,en)` L29、`default_en()` L16 |
| [gp.rs](../src/gp.rs) | GDI+ 26 个扁平函数运行时解析与包装；`startup()`/`shutdown()` 管理 token | `startup()` L137、`font_family()` L251 |
| [build.rs](../build.rs) | 6 种尺寸图标光栅化（4×4 超采样）+ 极简 PNG 编码 + COFF `.rsrc` 目标文件（ADDR32NB 重定位） | `main()` L17、`build_coff_resource()` L116、`render_png()` L197 |

### 启动与数据流

```text
main() L866
 ├─ try_elevated_mode()              # --elev-dgpu=0/1、--elev-oc=0/1 → 执行后 exit(code)
 ├─ SetProcessDpiAwarenessContext / 单实例互斥 Local\LiteOSD_SingleInstance
 ├─ 语言：settings::Lang ?? 系统语言
 ├─ gp::startup()
 ├─ 平台识别：ec::get_mode() 成功 → 神舟；否则 wmi::lenovo_state()
 ├─ 创建隐藏主窗口 LiteOsdMain + OSD 分层窗口 LiteOsdPanel
 ├─ tray::add() → disable_ime() → restore_on_startup()
 ├─ WH_KEYBOARD_LL + SetWinEventHook(IME) + RegisterHotKey(Ctrl+Alt+Q)
 ├─ start_mode_watcher()             # 每 2s 读 EC/WMI 模式 + 静默校准 IME 缓存
 └─ GetMessage 循环

① 锁定键：keyboard_hook → PostMessage(WM_OSD_TOGGLE) → osd.show → 15ms 动画 → 隐藏 + 裁剪工作集
② 菜单：右键托盘 → show_menu → 命令分发 → EC/WMI/提权 → power::sync_* → OSD
③ 外部变化：watcher 发现模式变化 → 存设置 + 同步电源 → PostMessage(WM_*_CHANGED) → OSD
④ 输入法：Shift 单按 / Ctrl+Space / Win+Space / IME WinEvent → 基准采样 + 70ms×8 窗口 → OSD
⑤ 提权：elevate_run("--elev-oc=1") → runas 子进程 → 写入并回读 → 退出码 0 表示成功
```

## 5. 构建 / 运行 / 测试

### 环境

- Windows 10/11 x64，Rust `stable-x86_64-pc-windows-gnu`（无需 VS / Windows SDK）。
- 发版另需 Inno Setup 7 的 `ISCC.exe`。
- 可选：`ilspycmd`、`capstone`、PowerShell P/Invoke 用于继续逆向厂商协议（见 [DEVELOPMENT.md](DEVELOPMENT.md#L56-L65)）。

### 构建

```bat
build.bat
:: 等价于 subst X: "<项目目录>" → cd /d X:\ → cargo build --release --target x86_64-pc-windows-gnu
```

```bash
# Linux/macOS 上无法产出可用的 Windows exe（需要 GNU mingw 链接器），仅可做静态阅读
cargo build --release --target x86_64-pc-windows-gnu
```

- 产物：`target/x86_64-pc-windows-gnu/release/LiteOSD.exe`。
- **中文路径会击穿 GNU `ld`/`dlltool`**，`build.bat` 用 `subst X:` 规避（[build.bat](../build.bat#L12-L27)）。
- `build.rs` 每次构建都会**写回** `assets/app.ico`（[build.rs](../build.rs#L42-L44)），构建会改动工作区文件属预期行为。

### 打包

```bash
iscc installer/LiteOSD.iss     # 输出 dist/LiteOSD-Setup-1.8.2.exe
```

版本号有两处来源：`Cargo.toml` 的 `version`（exe 内「关于」与 OSD 通过 `env!("CARGO_PKG_VERSION")` 读取）与 `installer/LiteOSD.iss` 的 `MyAppVersion`（[Cargo.toml](../Cargo.toml#L3)、[LiteOSD.iss](../installer/LiteOSD.iss#L2)）。

### 运行

- 双击 exe 后常驻托盘；单实例（`Local\LiteOSD_SingleInstance`）。
- 左键托盘 = 预览 Caps 状态；右键 = 菜单；`Ctrl+Alt+Q` = 循环切模式；托盘提示与 OSD 双语。
- 提权辅助入口仅两个内部参数：`--elev-dgpu=0|1`、`--elev-oc=0|1`（[main.rs](../src/main.rs#L188-L200)）。**没有面向用户的 CLI**。
- 状态存储：`HKCU\Software\LiteOSD`（设置）与 `HKCU\...\Run\LiteOSD`（自启）。

### 测试

- **仓库内没有任何自动化测试**：`src/` 与 `build.rs` 中无 `#[test]`/`#[cfg(test)]`，也没有 CI 配置、`rustfmt.toml`、`clippy.toml`。
- 质量保障依赖 [DEVELOPMENT.md](DEVELOPMENT.md#L238-L254) 的 **13 项手动验收清单**（按键 OSD、模式回读、极客回滚、提权、内存、空闲 CPU、电源联动、双语、输入法 OSD 等）。
- 调试建议：临时把 `#![windows_subsystem = "windows"]` 改为 `"console"`，或用 debug profile（release 开了 `lto+strip+panic=abort`，不适合断点）。
- `panic = "abort"` 且无日志/崩溃上报，线上问题只能靠用户描述复现。

## 6. 代码规范与约定

**依赖与平台**

1. 零第三方 crate 是硬约束，新功能继续手写 FFI；引入 crate 会让体积从 ~570 KB 膨胀到数 MB（[DEVELOPMENT.md](DEVELOPMENT.md#L5-L11)）。
2. 系统库调用集中在 [win.rs](../src/win.rs)；GDI+ 与延迟加载 API 在 [gp.rs](../src/gp.rs)、[nvapi.rs](../src/nvapi.rs)、[power.rs](../src/power.rs)、[ime.rs](../src/ime.rs) 内 `LoadLibrary + GetProcAddress`。

**线程与阻塞**

3. 只有 2 个线程：主线程（窗口消息、OSD 动画、菜单、提权等待）与 watcher（2 s 轮询）。菜单与提权等待会阻塞主线程（最长 `elevate_run` 20 s，[main.rs](../src/main.rs#L162)）。
4. 键盘钩子回调只做判断 + `PostMessage`，不做 I/O。

**硬件写入**

5. 所有硬件写入必须回读校验，失败可回滚：EC 每次写后 `read_thermal()` 重试 6 次；NVAPI 用 `GetPstates20` 比对；UEFI 写后重读；联想模式 3×120 ms 读回。
6. EC 访问必须 `SEQ` + `Global\IO_Mutex` 双层串行，与厂商 Control Center 互斥。
7. 协议常量（IOCTL、EC 命令号、NVAPI 结构偏移、UEFI 字节偏移）来自黑盒逆向，**注释要求对照反编译结果，不得试探未知命令**。

**错误处理与内存**

8. `src/` 内不使用 `unwrap()`/`expect()`（构建脚本除外），统一 `Option`/`Result` + 自定义 `ModeError`；失败路径返回 `bool`/`Option` 并由 UI 弹 OSD。
9. 故意进程级泄漏以简化生命周期：`Box::leak(App)`（[main.rs](../src/main.rs#L945)）、全局缓存的 EC 句柄、WMI `IWbemServices`、单实例 mutex 句柄。

**UI 与 i18n**

10. 所有用户可见文案走 `lang::t("中文", "English")`；OSD 标题英文 ≤ ~14 字符、副标题中文 ≤ ~7 字，以保证 236 px 面板不溢出（[osd.rs](../src/osd.rs#L19-L26)、[DEVELOPMENT.md](DEVELOPMENT.md#L224-L232)）。
11. 新增提示优先复用 `Toast` 变体，在 `look()` 的 `match` 中给样式，而不是新增绘制代码。
12. 菜单命令 ID 集中在 `main.rs` 顶部常量区（1–5 通用、11–16 神舟、21–24 联想），新增项按段位续号。

**风格**

13. 模块顶部 `//!` 中文说明协议与坑点；Win32 类型/常量沿用原名，`win.rs`、`gp.rs` 显式 `#![allow(non_snake_case)]`。
14. 字符串转 UTF-16 统一用 `wide()`（[main.rs](../src/main.rs#L91-L93)）或 `encode_utf16().chain(once(0))`。
15. 文本 UTF-8 + LF，`.bat` 强制 CRLF，`.ico` 二进制（[.gitattributes](../.gitattributes)）。
16. 提交信息采用 `type: 说明`（当前仅有 `fix:` 一例）；发版需同步更新 README 里程碑与两处版本号。

## 7. 风险与技术债

> 严重度按「对用户可感知故障 / 维护成本」判断；均为静态阅读结论，未在真机复现。

### 高

| # | 问题 | 证据 | 影响 |
| --- | --- | --- | --- |
| 1 | **大量硬件魔数，强依赖具体机型/BIOS/驱动** | [ec.rs](../src/ec.rs#L16-L25)、[nvapi.rs](../src/nvapi.rs#L17-L32)、[dgpu.rs](../src/dgpu.rs#L14-L18) | 换 BIOS、换 GPU、驱动更新或非该模具的神舟机型可能写错/读错，最坏情况写入无效值。除联想 `IsSupportSmartFan` 外几乎没有能力探测。 |
| 2 | **联想分支从未在真机验证** | [README.md](../README.md#L79-L93) 自述；开发机为神舟 | 主力功能之一处于「代码路径自检通过」状态，发布时间/支持承诺风险高。 |
| 3 | **零自动化测试、零 CI、零崩溃日志** | 无 `#[test]`、无 `.github/`；`panic = "abort"`（[Cargo.toml](../Cargo.toml#L16)） | 每次改动（如 v1.8.2 的 IME 采样修复）都只能靠手动清单回归；线上崩溃无堆栈可查。 |

### 中

| # | 问题 | 证据 | 影响 |
| --- | --- | --- | --- |
| 4 | OSD 固定主屏 + 系统 DPI | `GetDpiForSystem()` [osd.rs](../src/osd.rs#L524-L531)、`SPI_GETWORKAREA` [osd.rs](../src/osd.rs#L533-L544) | 多显示器/混合 DPI 下只能出现在主屏，缩放不跟随目标屏，文字可能模糊。 |
| 5 | 每次打开神舟菜单都探测 NVAPI | [main.rs](../src/main.rs#L417-L420)；启动恢复 [main.rs](../src/main.rs#L802)；极客 [main.rs](../src/main.rs#L334) | 会加载 `nvapi64.dll`、初始化并枚举 GPU；混合输出/电池下可能唤醒休眠独显，损害「空闲 0 ms」的卖点与续航。 |
| 6 | 联想状态每 2 s 重跑 WQL 查询 | `gamezone_path()` 每次调用都 `ExecQuery`（[wmi.rs](../src/wmi.rs#L374-L396)），仅缓存了 `IWbemServices` | 联想机器上常驻 WMI 查询开销与潜在 COM 卡顿；也无外部变化检测之外的失败退避。 |
| 7 | 自启状态只看 Run 值存在性 | [autostart.rs](../src/autostart.rs#L11-L26) | 任务管理器「启动应用」里被禁用后，菜单仍显示已勾选，用户会认为自启失效。 |
| 8 | 安装器以管理员权限写 `HKCU\Run` | `PrivilegesRequired=admin` [LiteOSD.iss](../installer/LiteOSD.iss#L14) + `Root: HKCU` [LiteOSD.iss](../installer/LiteOSD.iss#L37-L38) | 标准用户 + 管理员凭据（OTS 提权）安装时，自启写到管理员账户而非当前用户。 |
| 9 | 极客模式失败时可能留下半开状态 | 关闭路径先关风扇并写设置，再提权关超频；提权失败直接 `return`（[main.rs](../src/main.rs#L388-L411)） | 「风扇已关、超频仍开」且无回滚；另若用户原本手开风扇，开启极客失败的回滚会把它关掉（[main.rs](../src/main.rs#L362-L377)）。 |
| 10 | 无应用 manifest、无版本资源段 | `build.rs` 只嵌入图标 `.rsrc`（[build.rs](../build.rs#L17-L74)）；DPI 依赖运行时调用 [main.rs](../src/main.rs#L872-L874) | 未声明 `supportedOS`/`requestedExecutionLevel`/`longPathAware`；exe 属性页无版本信息；兼容性垫片可能介入。 |
| 11 | 静态导入较新的 API | `GetDpiForSystem`、`SetProcessDpiAwarenessContext`（[win.rs](../src/win.rs#L430-L432)） | 旧版 Windows 上 exe 直接加载失败；项目虽声明 Win10/11，但与「绿色单文件」预期存在落差。 |

### 低

| # | 问题 | 证据 | 影响 |
| --- | --- | --- | --- |
| 12 | 二次启动静默退出 | [main.rs](../src/main.rs#L876-L880) | 用户双击无任何反馈。 |
| 13 | 卸载不清理程序设置 | [LiteOSD.iss](../installer/LiteOSD.iss) 仅对 Run 值 `uninsdeletevalue` | `HKCU\Software\LiteOSD` 残留，重装后仍沿用旧模式/语言。 |
| 14 | 提权参数解析过于宽松 | `command_args()` 用 `split_whitespace()`（[main.rs](../src/main.rs#L170-L185)） | 带空格/引号的参数不可用；任意程序都可触发 UAC 弹窗（有 UAC 兜底，非提权漏洞）。 |
| 15 | 独显直连菜单勾选来自推断 | `state_display()`（[dgpu.rs](../src/dgpu.rs#L109-L139)）且不持久化 | 混合输出/MUX 场景可能显示与实际 `SaSetup` 不一致。 |
| 16 | 文档漂移 | [daily-review/2026-12-19.md](daily-review/2026-12-19.md) 通篇按 v1.5.0 描述并引用 `96e29ea`、`e785cc5`，而仓库历史已被压成单个提交 `884fab3`；README 仍有「Rust 1.100」（[README.md](../README.md#L4)）与「v1.4.1 安装版」实测标注（[README.md](../README.md#L90)） | 新人易被旧结论误导；历史溯源断裂。 |
| 17 | IME 探测启发式 | 仅 IMM32 兼容输入法；`Ctrl+Space` 需 Ctrl 仍按下；未覆盖 Alt+Shift（[main.rs](../src/main.rs#L725-L742)、[ime.rs](../src/ime.rs#L38-L70)） | 纯 TSF 输入法、部分切换方式不弹 OSD（设计上静默跳过，不误报）。 |
| 18 | 主线程存在最长 100 ms 跨进程等待 | `SendMessageTimeoutW(..., 100ms)` 在 `WM_IME_CHECK` 中执行（[ime.rs](../src/ime.rs#L56-L64)、[main.rs](../src/main.rs#L639-L651)） | 输入法假死时 UI 短暂卡顿；概率低。 |

### 值得肯定的工程点

- 全部硬件写入都有回读校验与失败路径，EC 还有跨进程互斥与句柄失效重建。
- 用 `disable_ime()` 解决「弹托盘菜单导致搜狗注入 35 MB」的真实问题，并写明不可删（[main.rs](../src/main.rs#L111-L137)）。
- 单实例、`TaskbarCreated` 重建托盘、工作集裁剪、`panic=abort` + `lto` 的体积控制都围绕「常驻轻量」目标一致落地。
- 删除外部 crate 后仍用纯 Rust 生成图标与 COFF 资源，避免引入 windres/SDK 依赖，属于少见的构建自举实践。

## 8. 建议的阅读顺序

1. [README.md](../README.md) 第 1–60 行（定位与功能表）→ 第 197–204 行（协议备忘）。
2. [main.rs](../src/main.rs#L866-L1002) 的 `main()` 与 [main_wndproc](../src/main.rs#L593-L704)，建立消息驱动全貌。
3. [osd.rs](../src/osd.rs#L54-L304) 的 `Toast`/`look()`，理解所有 UI 反馈来源。
4. [ec.rs](../src/ec.rs) → [nvapi.rs](../src/nvapi.rs) → [dgpu.rs](../src/dgpu.rs) → [wmi.rs](../src/wmi.rs)，按平台链路读硬件层。
5. [win.rs](../src/win.rs) 与 [gp.rs](../src/gp.rs) 作为字典按需查阅，不必顺序通读。
6. [DEVELOPMENT.md](DEVELOPMENT.md) 的「协议层注意事项」与「手动验收清单」在动手改硬件代码前必读。

---

**整理依据**：`git log`（单提交 `884fab3`，tag `v1.8.2`）、`git ls-files`、`Cargo.toml`/`Cargo.lock`、全部 `src/*.rs`、`build.rs`、`installer/*`、`README.md`、`docs/DEVELOPMENT.md`、`docs/daily-review/2026-12-19.md`。
