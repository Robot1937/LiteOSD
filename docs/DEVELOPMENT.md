# LiteOSD 开发手册 🛠️

> 面向后续接手/贡献的开发人员：环境怎么搭、IDE 用哪个、代码怎么读、功能怎么加、版本怎么发。
>
> 修改代码或发版前，请先阅读根目录 **[AGENTS.md](../AGENTS.md)**：其中的硬性约束、协议要点、测试还原要求与强制发布流程是必须遵守的规则。

## 📌 先读这五条

1. **零第三方依赖是硬约束**：`Cargo.toml` 没有 `[dependencies]`，所有 Win32 / GDI+ / WMI / NVAPI 都是手写 FFI。新增功能优先继续手写，不要为了省事引入 crate（会让 exe 从 ~570 KB 膨胀到数 MB）。
2. **只有 2 个线程**：主线程跑窗口消息循环 + OSD 动画 + 菜单；另一个 watcher 线程每 2 秒轮询硬件模式（EC / WMI）。不要阻塞键盘钩子回调（`keyboard_hook` 里只做判断 + `PostMessage`）。
3. **所有硬件写入都要回读校验**：EC / NVAPI / UEFI 写入后必须读回确认，不能只看接口返回值；失败要能回滚（参考 `toggle_geek`）。
4. **中文路径是 GNU 工具链的雷**：项目目录在 `E:\code\神舟电脑调度器`（非 ASCII），`ld` / `dlltool` 会挂。一律用 `build.bat`（内部 `subst X:` 映射 ASCII 盘符）或在 `X:\` 下运行 cargo。
5. **发布/同步远端时注意 UTF-8**：在 Git Bash 里把中文直接当命令行参数传给 Windows 版 `curl` 会被转成 GBK，导致 Gitee 简介/Release 说明乱码。远端中文文本一律用 Python `urlencode` 或 JSON（UTF-8）提交。

## 💻 开发环境

### 必需

| 组件 | 版本 / 说明 |
| --- | --- |
| 操作系统 | Windows 10 / 11 x64 |
| Rust 工具链 | `stable-x86_64-pc-windows-gnu`（rustup 安装，见下）|
| Git | 任意较新版本（Windows 版即可）|
| 打包 | [Inno Setup 7](https://jrsoftware.org/isdl.php)（仅发版时需要，`ISCC.exe`）|

**不需要**：Visual Studio、Windows SDK、CMake、任何第三方 crate；首次编译即可离线完成（无外部包下载）。

### 安装 Rust（GNU 工具链，免 VS / SDK）

```powershell
# 方式 A：已有 rustup
rustup toolchain install stable-x86_64-pc-windows-gnu
rustup default stable-x86_64-pc-windows-gnu

# 方式 B：全新安装（国内建议用 rsproxy 镜像）
# 先下载 https://rsproxy.cn/rustup/dist/x86_64-pc-windows-msvc/rustup-init.exe
$env:RUSTUP_DIST_SERVER="https://rsproxy.cn"
$env:RUSTUP_UPDATE_ROOT="https://rsproxy.cn/rustup"
.\rustup-init.exe -y --default-host x86_64-pc-windows-gnu --default-toolchain stable --profile minimal
```

> 为什么选 GNU 而不是默认的 MSVC？GNU 工具链自带 `ld` / `gcc` / `dlltool`，不需要装 Visual Studio C++ 生成工具和 Windows SDK；本项目所有系统库都是手写 `#[link]` 或运行时 `LoadLibrary`，GNU 完全够用。

crates 镜像（当前无依赖，加上以备将来；`%USERPROFILE%\.cargo\config.toml`）：

```toml
[source.crates-io]
replace-with = "rsproxy-sparse"

[source.rsproxy-sparse]
registry = "sparse+https://rsproxy.cn/index/"
```

### 打包工具

发版才需要：安装 Inno Setup 7 后确认 `C:\Program Files\Inno Setup 7\ISCC.exe` 存在。脚本在 `installer/LiteOSD.iss`，中文语言文件 `installer/ChineseSimplified.isl` 已随仓库提供。

### 可选：逆向分析工具（平时开发用不到）

本项目的协议来自对神舟 Control Center（`C:\Program Files (x86)\ControlCenter`）与本机硬件的黑盒逆向，想继续挖新功能时可能用到：

| 工具 | 用途 |
| --- | --- |
| `dotnet` + [ilspycmd](https://www.nuget.org/packages/ilspycmd) | 反编译 `Control Center.exe`（.NET/WPF）：`ilspycmd -t Control_Center.ECManager "Control Center.exe"`。可从 nuget 平铺地址下载 nupkg 解压后 `dotnet tools/net8.0/any/ilspycmd.dll` 直接跑（无需装 SDK，有 .NET 8 运行时即可）|
| Python + `capstone` | 反汇编 32 位原生 DLL（如 `SysInfo.dll` 的 `NvSetOC` / `SetDisGraphics` 导出函数）|
| PowerShell P/Invoke 脚本 | 快速验证 EC 端口 / UEFI 变量 / NVAPI：`CreateFileW("\\.\ReadAndWritePort")` + `DeviceIoControl`；`GetFirmwareEnvironmentVariableW`（注意 GUID 传字符串）|
| `nvidia-smi` | 查看 GPU 当前时钟，辅助验证超频是否生效 |

## 🧑‍💻 IDE 推荐

### 首选：VS Code + rust-analyzer

| 扩展 | 说明 |
| --- | --- |
| `rust-lang.rust-analyzer` | 必装：补全、跳转、类型标注 |
| `tamasfe.even-better-toml` | 编辑 Cargo.toml |
| `vadimcn.vscode-lldb` | 可选：断点调试（CodeLLDB）|
| `usernamehw.errorlens` | 可选：行内错误提示 |

**关键设置**：先在终端执行 `subst X: "E:\code\神舟电脑调度器"`，然后 **在 VS Code 中打开 `X:\`**（而不是中文路径）。这样 rust-analyzer / 调试器 / 任务全部看到 ASCII 路径，不受 GNU 工具链中文路径问题影响。

建议的 `.vscode/tasks.json`（可选，自行创建）：

```json
{
  "version": "2.0.0",
  "tasks": [
    { "label": "build", "type": "shell", "command": "cmd", "args": ["/c", "build.bat"], "problemMatcher": ["$rustc"] }
  ]
}
```

### 备选：RustRover / IntelliJ IDEA Ultimate + Rust 插件

功能更全（重构、调试集成好），同样建议打开 `subst` 后的 `X:\` 目录；Toolchain 选 `stable-x86_64-pc-windows-gnu`。

> Visual Studio 2022 + Rust 扩展也能写，但默认走 MSVC 工具链，与项目的 GNU 构建方式不一致，不推荐。

### 调试小技巧

- 发布配置是 `windows_subsystem = "windows"`（无控制台）。临时调试可把 `src/main.rs` 第一行临时改成 `#![windows_subsystem = "console"]` 用 `println!/eprintln!`；或往 `%TEMP%` 写日志文件（参见历史做法：`OpenOptions::append` 写 `liteosd_dbg.log`）。
- 断点调试请用 **debug profile**（`cargo build --target x86_64-pc-windows-gnu`）：release 配置开了 `lto + strip + panic=abort`，不适合调试。
- 测试提权相关功能时注意：**UAC 提升后的进程看不到 `subst` 虚拟盘**，从 `X:\` 运行 exe 会提示「需要权限」——请把 exe 复制到真实路径（如 `C:\Users\Public\liteosd_dev\`）或使用安装版测试。

## 🗺️ 代码导读

### 模块职责

| 文件 | 职责 | 关键入口 / 函数 |
| --- | --- | --- |
| `src/main.rs` | 入口、平台识别、托盘菜单、热键、键盘钩子、提权辅助模式、watcher、启动恢复 | `main()`、`show_menu()`、`main_wndproc()`、`keyboard_hook()`、`try_elevated_mode()`、`elevate_run()`、`elevate_spawn()`、`toggle_geek()`、`toggle_boost()`、`restore_on_startup()` |
| `src/boost.rs` | 后台服务压制：提权辅助进程、SCM 服务暂停/恢复、账本与状态文件 | `launch()`、`stop()`、`run_host()` |
| `src/osd.rs` | 分层窗口 OSD：渲染、动画、Toast 样式表 | `Osd::show(Toast)`、`render()`、`look()`、`create_window()` |
| `src/ec.rs` | 神舟 EC 端口驱动访问：性能模式 + 风扇全速 | `get_mode()`、`set_mode()`、`get_fan_full()`、`set_fan_full()` |
| `src/dgpu.rs` | 神舟独显直连：UEFI `SaSetup` 读写、显示适配器状态推断 | `apply()`（提权进程内）、`state_display()` |
| `src/nvapi.rs` | 神舟超频：NVAPI `Get/SetPstates20` | `oc_state()`、`set_oc()`、`is_on()` |
| `src/wmi.rs` | 联想拯救者性能模式：极简 WMI COM 客户端（手写 vtable）| `lenovo_state()`、`lenovo_get_mode()`、`lenovo_set_mode()` |
| `src/its.rs` | 联想 ITS 调度服务模式（ThinkBook / IdeaPad 等）：读 `LenovoProcessManagement` 寄存器、提权发送服务控制码并回读校验 | `available()`、`get_mode()`、`apply(mode)`（仅提权进程）|
| `src/power.rs` | Windows 电源模式（overlay）联动：`powrprof.dll` 动态解析 | `sync_hasee(mode)`、`sync_lenovo(mode)` |
| `src/lang.rs` | 界面语言（中文 / English）全局原子标志；默认跟随系统 UI 语言 | `is_en()`、`set_en()`、`t(zh, en)`、`default_en()` |
| `src/ime.rs` | 输入法中英文状态探测（IMM32，只读前台窗口）| `query_chinese()` |
| `src/gp.rs` | GDI+ 扁平 API 运行时绑定（`LoadLibrary("gdiplus.dll")` + `GetProcAddress`）| `startup()`、`font_family()`、`make_font()`、各 `Gdip*` 包装 |
| `src/win.rs` | 手写 Win32 FFI 声明 + 结构体 + 常量 | 各类 `CreateWindowExW` / `UpdateLayeredWindow` / `Reg*` … |
| `src/tray.rs` | 托盘图标（`Shell_NotifyIconW`）| `add()`、`remove()` |
| `src/autostart.rs` | 开机自启（HKCU Run）| `is_enabled()`、`set_enabled()` |
| `src/settings.rs` | HKCU 持久化（`LastHaseeMode` / `LastLenovoMode` / `LastOc` / `LastFanFull` / `Lang`）| `load_*` / `save_*` |
| `build.rs` | 纯 Rust 生成图标 `assets/app.ico` + `VS_VERSIONINFO` 版本资源（`CompanyName=wangyunfei`，版本取自 `CARGO_PKG_VERSION`）+ 手写带 `.rsrc` 段的 COFF 对象嵌入 exe | `render_png()`、`build_version_info()`、`build_coff_resource()` |

### 启动流程

```text
main()
 ├─ try_elevated_mode()          # 含 --elev-dgpu= / --elev-oc= / --elev-its= / --elev-boost-host= 参数 → 执行敏感写入/服务压制宿主后 exit(code)
 ├─ 单实例互斥 Local\LiteOSD_SingleInstance
 ├─ gp::startup()                # GDI+
 ├─ 平台识别: ec::get_mode() 成功 → 神舟；否则 wmi::lenovo_state() → 联想拯救者；否则 its::available() → 联想 ITS
 ├─ 创建隐藏主窗口(LiteOsdMain) + OSD 分层窗口(LiteOsdPanel)
 ├─ tray::add() → disable_ime() → restore_on_startup()   # 菜单需要置前台，必须先禁 IME/TSF
 ├─ SetWindowsHookEx(WH_KEYBOARD_LL) + RegisterHotKey(Ctrl+Alt+Q)
 ├─ start_mode_watcher()         # 每 2s 轮询硬件模式
 ├─ SetTimer(TIMER_TRIM, 1000)   # 延迟裁剪工作集
 └─ 消息循环 GetMessage/Dispatch
```

### 三条主要数据流

```text
① 锁定键 OSD：
   keyboard_hook(WH_KEYBOARD_LL) ──PostMessage(WM_OSD_TOGGLE)──▶ main_wndproc
   ──▶ osd.show(Toast::Caps/Num) ──render 到 32 位 DIB──▶ SetTimer 15ms 动画
   ──▶ UpdateLayeredWindow(alpha/位置) ──▶ 结束隐藏 + KillTimer + 裁剪工作集

② 菜单操作：
   右键托盘 → WM_TRAY → show_menu()（TrackPopupMenu + TPM_RETURNCMD 返回 ID）
   ──▶ match ID：ec::set_mode / elevate_run("--elev-…") / wmi::lenovo_set_mode（ITS 后端走 elevate_run("--elev-its=档位")）
   ──▶ 成功后 power::sync_hasee / sync_lenovo 联动 Windows 电源模式（overlay；ITS 后端由调度服务原生联动，不覆盖）
   ──▶ osd.show(Toast::…) 反馈；改状态时同步 settings::save_*

③ 外部变化（硬件按键 / 厂商软件 / 插拔电）：
   watcher 线程每 2s 读 ec::get_mode() / lenovo_get_mode(its)（ITS 后端读注册表）
   ──▶ 与 KNOWN_MODE / KNOWN_LENOVO 比较，变了 → 存设置 + power::sync_*（ITS 跳过）+ PostMessage(WM_MODE_CHANGED / WM_LENOVO_CHANGED)
   ──▶ main_wndproc → osd.show(Toast::Mode / LenovoMode / LenovoSmart)

⑤ 后台服务压制（手动菜单开关）：
   菜单勾选「后台服务压制」→ boost::launch()
   ──▶ elevate_spawn("--elev-boost-host=<主进程PID>") → 提权辅助进程 run_host()
   ──▶ 先恢复同开机残留账本 → 记录正在运行的候选服务并写账本 → ControlService(STOP)
   ──▶ 写 boost_status.txt=ok 并 SetEvent(Ready)；主进程据此弹 Toast::Boost(true)
   ──▶ 辅助进程持有主进程句柄等待 Stop 事件或主进程退出
   ──▶ 关闭开关 / 退出 / 强杀主进程 → StartServiceW 逆序恢复 → 删除账本 → 退出

④ 输入法中英文 OSD：
   keyboard_hook（Shift 单按 / Ctrl+Space / Win+Space）或 ime_win_event（SetWinEventHook IME 事件）
   ──▶ PostMessage(WM_IME_CHECK)：立即采样基准状态 IME_BASE
   ──▶ SetTimer(TIMER_IME, 70ms) ×8（约 560ms 采样窗口）：每次 ime::query_chinese()
        与 IME_BASE / IME_KNOWN 比较，捕捉到真实跳变 → osd.show(Toast::Ime(zh)) 并结束窗口
   ──▶ watcher 线程每 2s 静默把 IME_KNOWN 校准为实际状态（防鼠标切换等漏事件导致缓存过期）
   ──▶ 启动时先查一次初始化 IME_KNOWN，不弹 OSD
```

### 提权辅助模式

独显直连（UEFI 变量）与超频（NVAPI `SetPstates20`）需要管理员权限，而程序本体是普通权限常驻托盘：

```text
主进程  elevate_run("--elev-dgpu=1")
          └─ ShellExecuteExW(lpVerb="runas", exe, "--elev-dgpu=1", SW_HIDE) + 等待退出码
               └─ 新进程 main() → try_elevated_mode() → dgpu::apply(true) / nvapi::set_oc(true)
                    └─ 退出码 0=成功；主进程据此弹 OSD 并更新缓存/注册表
```

后台服务压制使用同一套提权机制，但辅助进程在开关开启期间常驻：主进程 `elevate_spawn("--elev-boost-host=<主进程PID>")` 不等待退出，而是用命名事件 `Local\LiteOSD_BoostStop` / `Local\LiteOSD_BoostReady` 与辅助进程握手；辅助进程 `boost::run_host()` 暂停 5 个可牺牲系统服务后等待停止事件或主进程句柄 signaled，随后恢复并退出。账本与状态文件在 `%LOCALAPPDATA%\LiteOSD\`。

用户取消 UAC → `ShellExecuteExW` 失败 → `elevate_run`/`elevate_spawn` 返回 `None` → OSD「需要权限」。

## 🔌 协议层注意事项（改硬件相关代码前必读）

完整协议见 [README · 协议备忘](../README.md#-协议备忘逆向自厂商软件)。容易踩的坑：

- **EC（`ec.rs`）**：所有序列都要先 `SEQ` 进程内锁 + `Global\IO_Mutex` 命名互斥（与 Control Center 串行）；每次操作都是 `Write(108,222)` → `Write(104,cmd)` → 读 `104`；写命令后必须 `read_thermal()` 回读校验（最多重试 6 次）；读失败要 `invalidate_device()` 以便下次重开句柄（驱动重启场景）。
- **UEFI（`dgpu.rs`）**：`GetFirmwareEnvironmentVariableW` 的 Unicode 版 **`lpGuid` 是 GUID 字符串指针**（`"{72C5E28C-7783-43A1-8767-FAD73FCCAFA4}"`），传二进制 GUID 会返回 87；变量约 1400 字节，读取时缓冲不够会自动扩大；需先启用 `SeSystemEnvironmentPrivilege` 且在管理员进程里。
- **NVAPI（`nvapi.rs`）**：函数靠 `nvapi_QueryInterface(id)` 取；`GetPstates20` 普通权限可读（`+0x28` 核心偏移、`+0x54` 显存偏移），`SetPstates20` 非管理员返回 `-137`；入参结构 0x1cf8 字节、版本 `0x31CF8`、时钟域 `+0x1C`（0=核心 4=显存）、值 `+0x28`（kHz）。**状态校验一律用 GetPstates20 回读**。
- **WMI（`wmi.rs`）**：`IWbemServices` 的 vtable 索引不是直觉顺序——`ExecQuery=20`、`ExecMethod=24`（`GetObject=6`）；`IWbemClassObject`：`Get=4 / Put=5 / SpawnInstance=15 / GetMethod=19`；`IEnumWbemClassObject::Next=4`。改动前对照 wbemcli.idl。`SetSmartFanMode` 的入参是 `Param::Int("Data", mode)`（VT_I4）。 注意 `GetMethod` 只能在类对象上调用（不能传实例对象），无入参方法 `ppInSignature` 可能为 NULL（`ExecMethod` 传 NULL）；`Data` 返回值需兼容 `VT_BOOL` 等类型。`lenovo_state()` 在 `IsSupportSmartFan` 不可用/返回 0 时，以 `GetSmartFanMode` 读到 1..4 也判定支持；启动识别失败会在打开菜单时重试。
- **联想 ITS（`its.rs`）**：ThinkBook / IdeaPad 等非拯救者机型上 `SELECT * FROM LENOVO_GAMEZONE_DATA` 返回 `0x8004100C`（连管理员运行的 LLT 也查不到）。改读 `HKLM\SYSTEM\CurrentControlSet\Services\LenovoProcessManagement\Performance\PowerSlider`：`Version ≥ 8192` 且 `ITS_FN_Capability` 存在、服务 `LenovoProcessManagement` 运行中即视为支持；`ITS_FN_Capability & 0x10` 时读 `ITS_CurrentSettingV`，否则读 `ITS_CurrentSetting`；值 0=智能(自动) 1=安静 3=性能 4=极客（映射到内部档位 2/1/3/4）。写入需管理员：`OpenServiceW(name, SERVICE_USER_DEFINED_CONTROL=0x0100)` + `ControlService`，控制码 163/164/165/172，之后每 200ms 轮询寄存器最多 3 秒回读，失败回滚原档位；走 `--elev-its=<档位>` 提权辅助进程。**注意 `0x0040` 是 `SERVICE_PAUSE_CONTINUE`，用它会直接失败**。调度服务自带 Windows 电源 overlay 双向联动（安静→最佳能效 `961cc777…`、性能/极客→最佳性能 `ded574b5…`、智能→平衡全 0），ITS 后端不要调用 `power::sync_lenovo`，否则会把模式反向拉回智能。
- **IME 注入**：只要对隐藏主窗口调用 `SetForegroundWindow` 或弹菜单，输入法（实测搜狗）就会往进程注入 ~35 MB DLL。`disable_ime()` 在启动时已禁用本进程 IME/TSF 并解绑窗口上下文，**不要删**；如果新增需要置前台的窗口，记得一并 `ImmAssociateContextEx(hwnd, null, 0)`。
- **Windows 电源模式（`power.rs`）**：`powrprof.dll` 的 `PowerSetActiveOverlayScheme(GUID)` 按值传 16 字节 GUID（Rust `extern "system"` 与 MS x64 ABI 一致），成功返回 0；平衡 `00000000-0000-0000-0000-000000000000`、最佳性能 `ded574b5-45a0-4f42-8737-46345c09c238`。函数缺失（旧系统）时静默跳过，不要弹窗打扰。验证方法：查注册表 `HKLM\SYSTEM\CurrentControlSet\Control\Power\User\PowerSchemes\ActiveOverlayAcPowerScheme`。
- **后台服务压制（`boost.rs`）**：仅暂停/恢复运行状态（不改启动类型，不改配置），只处理 `WSearch` / `WMPNetworkSvc` / `MapsBroker` / `DiagTrack` / `RetailDemo` 且仅限当时为 `SERVICE_RUNNING` 的项；停止前先原子写账本（含系统启动时间，分钟级），恢复按逆序 `StartServiceW` 并轮询确认，失败保留账本；账本丢失/损坏时回退到辅助进程内存中的服务列表。辅助进程必须持有主进程句柄，主进程崩溃/强杀后自动恢复；`WM_CLOSE` / `WM_QUERYENDSESSION` / `WM_ENDSESSION` 需先同步收尾。
- **输入法状态（`ime.rs`）**：不要在本进程调用 `ImmGetContext` / TSF（会诱发 IME 注入）。正确做法：`GetKeyboardLayout(前台线程)` 判中文布局（`0x0804/0x0404/0x0C04/0x1004`），中文布局下 `ImmGetDefaultIMEWnd(前台窗口)` → `SendMessageTimeoutW(ime, WM_IME_CONTROL, IMC_GETCONVERSIONMODE, 0, SMTO_ABORTIFHUNG, 100, &r)`，`r & 1`（`IME_CMODE_NATIVE`）为 1 即中文（Sogou 实测中文 `0x401`、英文 `0x0`）。键盘钩子先于 IME 收到按键，**不能只延迟一次查询**（Sogou 约 44ms 翻转，系统繁忙时更晚，且启动/鼠标切换可能让缓存过期导致“按两次才显示”）：必须在 WM_IME_CHECK 先记基准 `IME_BASE`，再用 70ms×8 采样窗口比较基准与 `IME_KNOWN`，并由 watcher 每 2s 静默校准。`SetWinEventHook(0x80..0x82)` 回调只负责 PostMessage。

## 🧩 常见扩展怎么做

### 新增一个 OSD 提示样式

1. `src/osd.rs` 的 `Toast` 枚举加一个变体（如 `NetTest(bool)`）；
2. 在 `look()` 的 `match` 里加一条 `Look { glyph, glyph_px, title, subtitle, badge, badge_text, sub }`（文案用 `&'static str`，副标题控制在 ~7 个汉字内以免超出面板宽度 236px）；
3. 调用 `self.osd.borrow_mut().show(Toast::NetTest(true))` 即可——渲染、动画、淡入淡出、裁剪全部自动复用。

### 新增托盘菜单项

1. `src/main.rs` 顶部加命令 ID（`ID_XXX = 若干`）；
2. `show_menu()` 里 `AppendMenuW(menu/sub, flags, ID_XXX as usize, label.as_ptr())`（`mark(bool)` 管勾选，`MF_GRAYED` 置灰）；
3. `match cmd` 里加分支调用处理函数；
4. 状态类勾选建议“打开菜单时从硬件重新读取”（参考 `build_hasee_menu` 里 `nvapi::is_on()` / `ec::get_fan_full()` / `dgpu::state_display()`）。

### 新增一条 EC 命令

参照 `src/ec.rs` 的 `set_fan_full` 模板：加 `CMD_*` 常量 → 写 `read_xxx(dev)`（循环读直到值合法，最多 10 次）→ 写公开函数（`SEQ.lock` → `lock_io` → `device()` → 写序列（每条命令 `Sleep(10)`）→ 回读校验重试 → `unlock_io`；失败路径 `invalidate_device()`）。协议来自 Control Center 的 `ECManager`，命令号必须对照反编译结果，不要凭空试探未知命令。

### 新增需要管理员的写入操作

1. 新建模块或复用现有模块，提供幂等函数 `apply_xxx(on) -> bool`（内部自己做回读校验）；
2. `main.rs` 的 `try_elevated_mode()` 加 `--elev-xxx=` 分支，返回退出码（0 成功）；
3. 主进程处理函数调用 `elevate_run("--elev-xxx=1")`，按 `Some(0)/Some(_)/None` 分别成功 / 失败 / 用户拒绝（OSD `OpFailed` / `NeedAdmin`）。
4. 若需要开机自动恢复，加一个 `settings.rs` 键 + 在 `restore_on_startup()` 里尝试恢复（提权失败静默）。

### 新增持久化项

`src/settings.rs` 用 `get_dword(name)` / `set_dword(name, v)` 加一组 `load_xxx / save_xxx`，键都在 `HKCU\Software\LiteOSD` 下。

### 新增界面文案（多语言）

默认语言：未手动选择（`HKCU\Software\LiteOSD\Lang` 不存在）时按 `GetUserDefaultUILanguage()` 判断——主语言 ID 为 `LANG_CHINESE (0x04)` 用中文，其余语言一律 English；用户通过菜单选择后写入 `Lang` 覆盖默认。

所有用户可见文案都必须同时给出中文和英文：

- 菜单 / 托盘提示：用 `lang::t("中文", "English")` 包一层再 `wide(...)`；
- OSD：在 `src/osd.rs` 的 `look()` 里新增/修改分支，同样用 `lang::t(...)`；英文标题尽量控制在 ~14 字符内（英文标题字号已自动从 21 收到 19，面板文本框约 128 逻辑像素）；
- 若新增整类提示，优先复用现有 `Toast` 变体，确实需要新变体时同时给出中英文文案，并重新截图验收英文版。

### 修改版本号

本项目每次改动（无论修复 bug 还是新增功能）都必须递增版本号：修复升 patch，新功能升 minor。需同步更新：`Cargo.toml` 的 `version`（菜单「关于 LiteOSD vX.Y.Z」、OSD 版本提示与 exe 的 `VS_VERSIONINFO` 版本通过 `env!("CARGO_PKG_VERSION")` 自动跟随）、`Cargo.lock`（编译自动更新）、`installer/LiteOSD.iss` 的 `#define MyAppVersion`（安装包名与卸载列表显示）以及 `README.md` 的当前进度、安装包文件名和版本里程碑。

发布者固定为 `wangyunfei`：`build.rs` 的 `PUBLISHER` 与 `installer/LiteOSD.iss` 的 `MyAppPublisher` / `VersionInfoCompany` 必须一致。任务管理器 / Argus 启动项的“发布者”读取 exe 版本资源的 `CompanyName`（缺 `VS_VERSIONINFO` 时显示为空）；控制面板「程序和功能」的发布者读取安装包 `AppPublisher`。

## ✅ 手动验收清单（发版前）

| # | 场景 | 期望 |
| --- | --- | --- |
| 1 | 按 Caps Lock / Num Lock 各两次 | 底部居中 OSD 即时弹出：开=绿 / 关=灰，约 1.5s 淡出，不抢焦点 |
| 2 | 右键托盘 → 神舟电脑性能模式 → 办公 / 游戏 | 菜单勾选切换，OSD 对应颜色，重开菜单勾选正确 |
| 3 | `Ctrl+Alt+Q` 连续三次（神舟）| 办公→游戏→狂暴→办公，EC 读回一致 |
| 4 | 外部改 EC 模式（脚本或 Control Center）| 2 秒内自动弹 OSD 同步 |
| 5 | 极客模式开 / 关 | 开：`MODE=3 FAN=1` + `NvGetOC=100000` + 紫色 OSD；关：`FAN=2 NvGetOC=0`；失败会回滚 |
| 6 | 独显直连 / 超频切换 | 提权辅助进程退出码 0，回读一致，OSD 正确；测试完还原原状态 |
| 7 | 模拟重启（关程序 + 外部改回默认）后启动 | 自动恢复上次模式 / 超频 / 风扇状态并弹 OSD |
| 8 | 打开菜单后关闭 | 进程内存不增长（无 IME 注入），工作集回落到 < 0.5 MB |
| 9 | 托盘菜单 | 有「关于 LiteOSD vX.Y.Z」，点击弹版本 OSD；「神舟 / 联想」两个顶级子菜单，不支持方置灰 |
| 10 | 空闲 5–10 秒 | `Get-Process` CPU 时间增量为 0 |
| 11 | Windows 电源模式联动 | 切狂暴 / 极客 → `ActiveOverlayAcPowerScheme` 变 `ded574b5-…`（最佳性能）；切办公 → 全 0（平衡）；游戏不改动；外部切换与开机恢复同样联动 |
| 12 | 中英文切换 | 删除 `HKCU\Software\LiteOSD\Lang` 后启动：跟随系统显示语言（中文系统→中文，其他语言→English）；菜单选 English：OSD 弹 `Language / English`，菜单/托盘提示全英文，写入 `Lang=1` 重启保持；切回「中文」恢复 |
| 13 | 输入法中英文 OSD | 在任意输入框按 Shift 单按 / Ctrl+Space / Win+Space：中文 → 蓝色「中 / 中文」，英文 → 灰色「英 / 英文」；不输入文字、不抢焦点；English 界面显示 `EN / Input Method / English` |
| 14 | 后台服务压制 | 勾选「后台服务压制」：提权后 OSD 显示「服务压制 / 后台服务已暂停」，原本运行的候选服务停止、账本生成；取消勾选 / 退出 / 强杀主进程后服务恢复、辅助进程退出、账本删除；中英文 OSD 不溢出 |
| 15 | 联想 ITS 机型（ThinkBook / IdeaPad 等）| 托盘菜单「联想电脑性能模式」可用，子菜单为 安静 / 智能 / 性能 / 极客（中英均不溢出）；`Ctrl+Alt+Q` 智能→性能→安静→智能，`ITS_CurrentSettingV` 回读 0→3→1→0 且 `LastLenovoMode` 同步；`--elev-its=3/1/4` 退出码 0 并回读一致；OSD 中文「智能模式」/ 英文 `Smart Mode` 截图不溢出；Windows 电源 overlay 随模式原生变化（性能→最佳性能、安静→最佳能效、智能→平衡）；测试后还原智能模式与平衡电源模式 |

## 🚀 发版与同步流程

```bash
# 1. 改版本号（Cargo.toml + installer/LiteOSD.iss）并更新 README 里程碑
# 2. 编译 + 打包（必须在 ASCII 盘符或 build.bat 下）
build.bat
"/c/Program Files/Inno Setup 7/ISCC.exe" "installer\LiteOSD.iss"
#    产物：dist\LiteOSD-Setup-<版本>.exe

# 3. 安装自测（可选）：卸载旧版 → 静默安装新版 → 看菜单/OSD
# 4. 提交 + 打 tag
git add -A && git commit -m "<type>: <说明>"
git tag -a v<版本> -m "LiteOSD v<版本>"

# 5. 推送 Gitee（令牌在 Gitee 设置 → 安全设置 → 私人令牌，勾选 projects）
git push "https://<用户名>:<令牌>@gitee.com/<用户名>/LiteOSD.git" main:main refs/tags/v<版本>
# 6. 推送 GitHub（设备码登录后拿到的令牌）：
git push "https://x-access-token:<令牌>@github.com/Robot1937/LiteOSD.git" main:main refs/tags/v<版本>

# 7. 两平台各建 Release 并上传安装包附件：
#    GitHub：POST /repos/{owner}/{repo}/releases + POST uploads.github.com/.../assets?name=...
#    Gitee ：POST /api/v5/repos/{owner}/{repo}/releases + POST .../releases/{id}/attach_files
#    ⚠️ 中文 body/description 用 Python urlencode/JSON 提交（UTF-8），不要走 Git Bash 的 curl -d 中文参数
```

> 凭证安全：令牌只在命令行/临时文件中用完即删，不要写进代码、README、`.git/config` 或提交历史。`git remote` 只放不带凭据的地址（`origin`=GitHub，`gitee`=Gitee）。

## ❓ FAQ

| 现象 | 原因与解决 |
| --- | --- |
| `ld: cannot open output file …\xc9\xf1…` / `file format not recognized` | GNU ld 不认中文路径 → 用 `build.bat`（`subst X:`）或从 `X:\` 编译 |
| 启动报「应用程序无法启动，因为应用程序的并行配置不正确」 | Rust 1.101+ 的 windows-gnu 可能链宿主机 UCRT，引入不存在的 `api-ms-win-crt-private-l1-1-0.dll`；`build.bat` 已设 `RUSTFLAGS=-C link-self-contained=yes`（或用 MSVCRT 版 MinGW）|
| `dlltool.exe: program not found` | 旧方案依赖 windows-sys 时的报错；本项目现已零依赖，出现说明引入了需要 raw-dylib 的 crate，改用 `#[link]` 手写 |
| 后台服务压制勾选后提示「操作失败」 | 候选服务未运行或停止失败不算失败；检查 `%LOCALAPPDATA%\LiteOSDoost_status.txt`、`service_ledger.txt` 和 UAC 是否被取消；`taskkill /F /IM LiteOSD.exe` 会连同辅助进程一起结束，重启后服务会自动恢复 |
| 切换独显直连/超频提示「需要权限」 | 从 `subst` 盘符运行导致提权进程找不到 exe；复制到真实路径或安装版再试；或 UAC 被取消 |
| 打开托盘菜单后内存暴涨 30+ MB | IME（搜狗等）注入；确认 `disable_ime()` 在 `tray::add` 之后、菜单首次弹出之前被调用 |
| Gitee 简介/Release 说明乱码 | 中文经 Windows curl 变 GBK；用 Python UTF-8 重新 PATCH（仓库简介用 `PATCH /repos/{owner}/{repo}` 且需带 `name` 参数；空仓库必须先推代码才能设公开）|
| 改了 exe 编译失败 `failed to remove file` | 旧进程还在跑 → 先 `taskkill /IM LiteOSD.exe /F` 再编译 |
| 测试完硬件状态不对 | 还原：EC 模式写回 3 / 风扇全速命令 15 / `--elev-oc=1` 恢复超频 / `--elev-dgpu=1` 恢复独显直连；ITS 机型用 `--elev-its=2` 恢复智能并核对 `ITS_CurrentSettingV=0` 与 `ActiveOverlayAcPowerScheme`；检查 `HKCU\Software\LiteOSD` 各值 |

---

**Maintainer**: Robot
**Last Updated**: 2026-12-19
