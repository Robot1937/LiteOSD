# AGENTS.md — LiteOSD 开发规范与自检清单

本文件面向所有参与本仓库修改的 AI 代理与开发者，是**必须遵守的硬性规则**与收尾检查表。
细节（环境搭建、IDE、扩展 recipe、完整协议说明）见 [docs/DEVELOPMENT.md](docs/DEVELOPMENT.md)，两者冲突时以本文件约束为准。

---

## 1. 项目速览

- **定位**：轻量 OSD（Caps/Num Lock、输入法中英文）+ 神舟/联想性能模式调度，单文件 exe + Inno Setup 安装包
- **技术栈**：Rust 2021（edition 2021），目标 `x86_64-pc-windows-gnu`，**零第三方 crate**，Win32 FFI 全手写
- **实测平台**：神舟 HBE6S（EC + UEFI SaSetup + NVAPI + Windows 11）；联想 ThinkBook 16 G8 IRL（21SH，ITS 调度服务）真机实测；拯救者分支（WMI `LENOVO_GAMEZONE_DATA`）仅链路自检，缺真机
- **仓库**：
  - GitHub：https://github.com/Robot1937/LiteOSD
  - Gitee：https://gitee.com/robot1937/LiteOSD
- **当前版本规则**：见第 8 节「版本与发布（强制）」

---

## 2. 硬性约束（不可违反）

1. **零第三方依赖**：`Cargo.toml` 不新增任何 crate。系统库能链接的（`user32/kernel32/gdi32/shell32/advapi32`）放 `src/win.rs` 手写声明；其余（`gdiplus.dll`、`powrprof.dll`、`imm32.dll`、`nvapi64.dll`）一律运行时 `LoadLibraryW` + `GetProcAddress` 动态解析。
2. **极低占用**：空闲 CPU 接近 0 ms、工作集 < 0.5 MB。不得新增常驻轮询线程或高频定时器，优先事件驱动；OSD 隐藏、菜单关闭后必须 `trim_working_set()`。当前并发模型只有：UI 主线程 + 2s watcher 线程 + 一次性提权辅助进程（`--elev-dgpu` / `--elev-oc` / `--elev-its`）+ 后台服务压制开启期间存活的提权辅助进程（`--elev-boost-host`，关闭/退出/主进程结束时恢复服务并退出）。
3. **禁止删除 `disable_ime()`**：`ImmDisableIME` / `ImmDisableTextFrameService` / `ImmAssociateContextEx` 用于防止搜狗等输入法因菜单置前台向本进程注入 ~35 MB。任何新增需要置前台的窗口也要解绑 IME 上下文。
4. **禁止在本进程加载/调用 IME、TSF 探测输入法**（`ImmGetContext`、`ITfThreadMgr` 等会诱发注入）。只能用 `src/ime.rs` 的跨进程只读方案。
5. **所有硬件/系统写入必须回读校验**：EC 模式/风扇、NVAPI 超频、UEFI 独显直连、联想 WMI 模式都要读回确认；失败要提示并保持/恢复原状（极客开启失败需回滚风扇与模式，超频关闭失败要回滚）。
6. **权限边界**：独显直连、超频只能走提权辅助进程（`elevate_run` + `try_elevated_mode` + `--elev-dgpu` / `--elev-oc`），联想 ITS 模式写入同样走提权辅助进程（`--elev-its=<档位>`，普通权限只读取寄存器；恢复时若 UAC 被取消静默忽略、菜单操作弹 `Toast::NeedAdmin`），后台服务压制同样走提权辅助进程（`elevate_spawn` + `--elev-boost-host=<主进程PID>`，开启期间存活，关闭/退出/主进程结束时恢复服务并退出），只暂停/恢复服务运行状态、不改启动类型，必须落盘账本并在重启后失效，常驻进程保持普通权限；用户取消 UAC 弹 `Toast::NeedAdmin`。**提权后的进程看不到 `subst` 虚拟盘**，提权功能测试必须用真实路径或安装版。
7. **神舟狂暴/极客不设电源适配器门控**（v1.4.1 起放开，靠 EC 回读判断是否被固件接受）；联想性能/极客仍按 LLT 规则要求接通电源（`≥3` 且 `!ac_connected()` → `Blocked` Toast）。
8. **全部用户可见文案必须中英双语**：
   - 菜单/托盘提示用 `lang::t("中文", "English")`；
   - OSD 在 `src/osd.rs::look()` 用 `lang::t(...)`，英文标题 ≤ ~14 字符（面板 236×96 逻辑像素、文本区约 128px，英文标题字号自动 19px）；
   - 新增任何 Toast/菜单/提示都要在中文与英文界面下实机截图确认不溢出。
9. **默认语言跟随系统**：未设置 `HKCU\Software\LiteOSD\Lang` 时，`GetUserDefaultUILanguage()` 主语言为中文（`LANG_CHINESE=0x04`，含 zh-CN/TW/HK/SG）→ 中文，其余一律 → English；**启动时不要写 `Lang`**，仅用户手动在菜单选择时写入 `Lang=0/1` 覆盖。
10. **版本与发布不可省略**：任何改动都按第 8 节升版本并同步 GitHub + Gitee 双远端（main + 带注释 tag + 两端 Release + 安装包附件），缺一不可。
11. **仓库安全**：禁止删除/改名远程 `LiteOSD` 仓库；仅可删除用户明确点名的旧仓库。禁止 force push。禁止把令牌/密码写入仓库或任何文件——令牌通过 Windows 凭据管理器 `git credential fill` 获取。`dist/`、`target/` 已 gitignore，不得提交。
12. **平台检测**：能访问 `\\.\ReadAndWritePort` → 神舟；否则探测联想 WMI `LENOVO_GAMEZONE_DATA`。托盘中「神舟电脑性能模式」「联想电脑性能模式」是两个独立顶级子菜单，不支持方整项置灰；`Ctrl+Alt+Q` 循环切换当前命中平台。

---

## 3. 代码与构建规范

### 构建命令（必须）

```bash
build.bat                         # 自动 subst X: 映射 ASCII 盘符后 cargo build --release --target x86_64-pc-windows-gnu
"/c/Program Files/Inno Setup 7/ISCC.exe" "installer\LiteOSD.iss"
```

- GNU `ld`/`dlltool` 无法处理中文路径，**不要**在中文目录直接 `cargo build`；`build.bat` 内做 `subst X:`。
- 产物：`target\x86_64-pc-windows-gnu\release\LiteOSD.exe`、`dist\LiteOSD-Setup-<版本>.exe`。
- `build.rs` 纯 Rust 生成 `assets/app.ico`，嵌入 `VS_VERSIONINFO`（`CompanyName=wangyunfei`，版本取自 `CARGO_PKG_VERSION`）并手写 COFF `.rsrc` 嵌入 exe；不要改回 windres / `.res`（GNU ld 不接受）。
- 发布者固定 `wangyunfei`：`build.rs` 的 `PUBLISHER` 与 `installer/LiteOSD.iss` 的 `MyAppPublisher` / `VersionInfoCompany` 必须一致。任务管理器和 Argus 启动项的发布者读取 exe 版本资源的 `CompanyName`；控制面板「程序和功能」的发布者读取安装包 `AppPublisher`。

### 模块一览

| 文件 | 职责 |
| --- | --- |
| `src/main.rs` | 入口、平台识别、托盘菜单、热键、键盘钩子、提权辅助、watcher、启动恢复、语言/IME 逻辑 |
| `src/boost.rs` | 后台服务压制：提权辅助进程、服务暂停/恢复、账本落盘 |
| `src/osd.rs` | 分层窗口 OSD：渲染、动画、Toast 样式（`Toast` 枚举 + `look()`）|
| `src/win.rs` | 手写最小 Win32 FFI（类型/结构/常量/导入函数）|
| `src/gp.rs` | GDI+ 扁平 API 运行时绑定 |
| `src/ec.rs` | 神舟 EC：性能模式 + 风扇全速 |
| `src/dgpu.rs` | 神舟独显直连：UEFI `SaSetup` 读写 + 显示适配器推断 |
| `src/nvapi.rs` | 神舟超频：NVAPI `Get/SetPstates20` |
| `src/wmi.rs` | 联想拯救者性能模式：极简 WMI COM 客户端（手写 vtable）|
| `src/its.rs` | 联想 ITS 调度服务模式（ThinkBook / IdeaPad 等）：读 `LenovoProcessManagement` 寄存器 + 提权发送服务控制码并回读 |
| `src/power.rs` | Windows 电源模式 overlay 联动 |
| `src/ime.rs` | 输入法中英文状态只读探测 |
| `src/lang.rs` | 界面语言（中文/English）全局开关、系统默认判断、文案选择 |
| `src/tray.rs` | 托盘图标与悬停提示 |
| `src/autostart.rs` | HKCU Run 开机自启 |
| `src/settings.rs` | `HKCU\Software\LiteOSD` 持久化 |

### 编码风格

- 保持简单，不做超出需求的抽象；不加多余兼容层。
- 注释只写「为什么」和关键约束，简洁中文即可，不复述代码。
- 硬件/协议常量集中在对应模块顶部，改动前先读本源码与 `docs/DEVELOPMENT.md`。

---

## 4. 持久化设置（`HKCU\Software\LiteOSD`）

| 值 | 类型 | 含义 |
| --- | --- | --- |
| `LastHaseeMode` | DWORD | 1 办公 / 2 游戏 / 3 狂暴（兼容旧 `LastMode`）|
| `LastLenovoMode` | DWORD | 1 安静 / 2 均衡 / 3 性能 / 4 极客 |
| `LastOc` | DWORD | 超频 0/1（重启自动恢复）|
| `LastFanFull` | DWORD | 风扇全速 0/1（极客的一部分，重启恢复）|
| `Lang` | DWORD | 仅用户手动选择语言时写入：0 中文 / 1 English；不存在表示跟随系统 |

后台服务压制为手动运行时开关（不持久化，重启默认关闭）；其恢复账本与状态文件在 `%LOCALAPPDATA%\LiteOSD\service_ledger.txt`、`boost_status.txt`。

- 启动恢复：神舟恢复 EC 模式 / OC / 风扇并联动电源模式；联想恢复模式（≥3 时仍需 AC）；恢复动作成功时同步 OSD 与电源模式；`Lang` 未设置不写回。
- 外部变化：watcher 每 2s 读 EC/联想模式，变化 → 存设置 + `power::sync_*` + OSD。

---

## 5. 协议与功能要点（改前必读，完整版见 docs/DEVELOPMENT.md）

### 神舟 EC（`src/ec.rs`）
- 驱动 `\\.\ReadAndWritePort`；IOCTL `0x9C402004` 读 / `0x9C402008` 写；序列 `Write(108,222)` → `Write(104,cmd)` → 读 `104`。
- 命令：17 查模式（1/2/3）、5 查供电（已不作为门控）、写入目标值切模式；16 查风扇全速（1 开/2 关）、14/15 开/关（各连发两次）。
- 所有操作：`SEQ` 进程内锁 + `Global\IO_Mutex`；写后回读校验最多重试 6 次；失败 `invalidate_device()`。**不要凭空试探未知命令**，必须对照 Control Center 逆向结果。

### 神舟独显直连（`src/dgpu.rs`）
- `GetFirmwareEnvironmentVariableW` / `SetFirmwareEnvironmentVariableW` 的 Unicode 版 **`lpGuid` 是 GUID 字符串**（`"{72C5E28C-7783-43A1-8767-FAD73FCCAFA4}"`），二进制 GUID 会报 87。
- 变量 `SaSetup`（约 1400 字节），`[0xB1]` 1=独显直连 / 0=混合，`[0xB7]=0`；需 `SeSystemEnvironmentPrivilege` + 管理员；改后回读校验；切换后需重启。

### 神舟超频（`src/nvapi.rs`）
- `nvapi64.dll` + `nvapi_QueryInterface`：Initialize `0x0150E828`、EnumPhysicalGPUs `0xE5AC921F`、GetPstates20 `0x6FF81213`、SetPstates20 `0x0F4DAE6B`。
- 结构 0x1cf8 字节 / 版本 `0x31CF8`；域 `+0x1C`（0 核心 / 4 显存），值 `+0x28` kHz（核心 100000 / 显存 400000）；Get 读核心 `+0x28`、显存 `+0x54`；写入需管理员（非管理员返回 -137）；状态一律用 GetPstates20 回读。

### 联想 WMI（`src/wmi.rs`，拯救者）
- `root\WMI` 查询 `LENOVO_GAMEZONE_DATA`；`GetSmartFanMode` / `SetSmartFanMode(Data)`（VT_I4）/ `IsSupportSmartFan`。
- vtable 索引按 `wbemcli.idl`：`IWbemServices` ExecQuery=20、ExecMethod=24（GetObject=6）；`IWbemClassObject` Get=4 / Put=5 / SpawnInstance=15 / GetMethod=19；`IEnumWbemClassObject::Next=4`。
- `IWbemClassObject::GetMethod` 只能对类对象调用（实例对象不支持，会直接失败）；无入参方法 `ppInSignature` 可为 NULL，此时 `ExecMethod` 的入参传 NULL；`Data` 可能为 `VT_BOOL`/`VT_I4` 等，需兼容。支持判定不能只看 `IsSupportSmartFan`，`GetSmartFanMode` 读到 1..4 同样视为支持；启动时 WMI 可能未就绪，需重试并允许打开菜单时懒识别。
- 安静→性能过渡规避：当前为 1 且目标 3 时先写 2 等 500ms 再写 3；写入后最多 3×120ms 回读校验。

### 联想 ITS（`src/its.rs`，ThinkBook / IdeaPad / YOGA 等）
- 识别：拯救者 WMI 不可用时检查 `HKLM\SYSTEM\CurrentControlSet\Services\LenovoProcessManagement\Performance\PowerSlider`：`Version≥8192`、存在 `ITS_FN_Capability`、服务 `LenovoProcessManagement` 运行中 → 启用 ITS 后端（菜单档位 2 显示「智能模式 / Smart Mode」）。
- 读取：`ITS_FN_Capability & 0x10` 时读 `ITS_CurrentSettingV`，否则读 `ITS_CurrentSetting`；0=智能 1=安静 3=性能 4=极客（内部档位 2/1/3/4）。
- 写入：提权辅助进程 `--elev-its=<内部档位>`，`OpenServiceW(SERVICE_USER_DEFINED_CONTROL=0x0100)` + `ControlService` 发 163(智能)/164(安静)/165(性能)/172(极客)；每 200ms 轮询寄存器最多 3 秒回读校验，失败回滚原档位。**`0x0040` 是 PauseContinue，不是 UserDefinedControl**。
- 电源模式：调度服务自带 Windows overlay 双向联动（安静→最佳能效 `961cc777…`、性能/极客→最佳性能 `ded574b5…`、智能→平衡全 0），ITS 后端**不要**调用 `power::sync_lenovo`，否则会把模式反向拉回智能。

### Windows 电源模式联动（`src/power.rs`）
- 动态解析 `powrprof.dll!PowerSetActiveOverlayScheme(GUID)`（按值传 16 字节 GUID，成功返回 0）；缺失时静默跳过。
- GUID：平衡 `00000000-0000-0000-0000-000000000000`，最佳性能 `ded574b5-45a0-4f42-8737-46345c09c238`。
- 映射：神舟办公(1)→平衡、狂暴(3)/极客→最佳性能、游戏(2)不动；联想安静(1)→平衡、性能(3)/极客(4)→最佳性能、均衡(2)不动。
- 触发点：菜单/热键切换、极客开启、启动恢复、watcher 检测到外部切换。验证：`HKLM\SYSTEM\CurrentControlSet\Control\Power\User\PowerSchemes\ActiveOverlayAcPowerScheme`。

### 输入法中英文 OSD（`src/ime.rs` + `src/main.rs`）
- 读状态：`GetKeyboardLayout(前台线程)` 判中文布局（`0x0804/0x0404/0x0C04/0x1004`，否则英文）；中文布局取 `ImmGetDefaultIMEWnd(前台窗口)`，`SendMessageTimeoutW(ime, WM_IME_CONTROL, IMC_GETCONVERSIONMODE, 0, SMTO_ABORTIFHUNG, 100, &r)`，`r & 1`（`IME_CMODE_NATIVE`）= 中文。
- 触发：键盘钩子检测 Shift 单按（期间无其他键、无 Ctrl/Alt/Win）、Ctrl+Space、Win+Space；外加 `SetWinEventHook(0x80..0x82, EVENT_OBJECT_IME_*)`。
- 防「按两次才显示」：`WM_IME_CHECK` 立即采样基准 `IME_BASE`，再用 `TIMER_IME` 70ms × 8 采样窗口比较 `IME_BASE` 与 `IME_KNOWN`；watcher 每 2s 静默校准 `IME_KNOWN`（采样窗口进行中跳过）。不要退回单次 80ms 查询 + 纯缓存判断。
- OSD：中文蓝底「中」/「中文」，英文灰底「英」/「英文」；English 界面 `EN / Input Method / English`。

### 后台服务压制（`src/boost.rs`）
- 手动菜单开关，不跟随性能模式、不自动识别游戏；候选服务固定 5 个：`WSearch` / `WMPNetworkSvc` / `MapsBroker` / `DiagTrack` / `RetailDemo`（不含打印服务链）。
- 主进程 `elevate_spawn` 提权启动 `--elev-boost-host=<主进程PID>`；通过命名事件 `Local\LiteOSD_BoostStop` / `Local\LiteOSD_BoostReady` 同步，辅助进程持有主进程句柄等待退出。
- 只对当时 `SERVICE_RUNNING` 的服务发 `ControlService(STOP)`，先原子写账本再停；恢复时按逆序 `StartServiceW` 并轮询确认，失败保留账本供下次重试；账本丢失/损坏时回退到辅助进程内存中的服务列表，避免外部误删后无法恢复。
- 账本记录系统启动时间（分钟，优先 `NtQuerySystemInformation(3)` 精确 BootTime，避免时钟校准误判）与待恢复服务名；重启后账本自动失效（服务按原启动类型自启）；关闭、退出、`WM_QUERYENDSESSION` / `WM_ENDSESSION`、主进程被强杀均由辅助进程恢复；退出程序前必须同步等待恢复完成。

### OSD / 菜单 / 托盘
- 分层窗口：`WS_EX_LAYERED|TRANSPARENT|TOPMOST|TOOLWINDOW|NOACTIVATE`，不抢焦点、鼠标穿透；`UpdateLayeredWindow` + `SetTimer(15ms)` 动画；结束隐藏 + `KillTimer` + 裁剪工作集。
- **置顶层级**：每次 `Osd::show()` 末尾必须 `SetWindowPos(hwnd, HWND_TOPMOST, 0,0,0,0, SWP_NOMOVE|SWP_NOSIZE|SWP_NOACTIVATE)` 重新进入置顶带，否则最大化窗口会遮挡 OSD；不要删除这一步。
- 新增 Toast：`Toast` 加变体 → `look()` 加双语分支 → 实机截图验证（中文 + 英文）。
- 菜单顺序：神舟子菜单 / 联想子菜单 / 后台服务压制（手动开关，需管理员）/ 分隔 / 开机自启 / 显示语言子菜单（中文 | English）/ `关于 LiteOSD vX.Y.Z`（`env!("CARGO_PKG_VERSION")`）/ 分隔 / 退出；用 `TPM_RETURNCMD`，关闭后 `DestroyMenu` + `trim_working_set()`。

---

## 6. 常见改动 recipe（速查）

- **新增 OSD 提示**：`src/osd.rs` 加 `Toast` 变体与 `look()` 双语分支 → 调用 `self.osd.borrow_mut().show(Toast::Xxx)`。
- **新增菜单项**：`src/main.rs` 顶部加 ID → `build_*_menu`/`show_menu` 加 `AppendMenuW`（文案必须 `lang::t`）→ `match cmd` 分支处理。
- **新增持久化项**：`src/settings.rs` 加 `load_xxx/save_xxx`（`get_dword`/`set_dword`）。
- **新增需管理员写入**：模块提供幂等 `apply_xxx`（含回读）→ `try_elevated_mode()` 加 `--elev-xxx=` 返回 0/2 → 主进程 `elevate_run` 按 `Some(0)/Some(_)/None` 弹对应 Toast 并更新缓存/设置。
- **新增 EC 命令**：照 `set_fan_full` 模板（`SEQ` + `lock_io` + 写序列 + 回读重试 + `invalidate_device`），命令号必须有逆向依据。
- **改版本号**：`Cargo.toml` 的 `version` + `installer/LiteOSD.iss` 的 `MyAppVersion` 两处必须同步，并更新 README 当前进度 / 安装包名 / 里程碑。

---

## 7. 测试与验证方法

### 常用验证手段（本机 Windows 11，2560×1440 @150%）

- **编译验证**：`build.bat` 必须 0 error、最好 0 warning。
- **OSD 截图**：PowerShell `System.Drawing.Graphics.CopyFromScreen` 截底部居中区域（裁剪 700×430，起点 `(ScreenWidth/2-350, ScreenHeight-430)`）后用看图确认；也可采样键帽像素（蓝色 `47,123,246` 中文 / 灰色系英文）判断 OSD 是否弹出。
- **热键模拟**：PowerShell `user32!keybd_event` 注入 `Ctrl+Alt+Q`（循环模式）或 Shift 单按；测试 IME 需保证前台是真正接受输入法的输入框（本机 Qoder 输入框可，Chrome/记事本可能不响应 Shift 切换）。
- **注册表验证**：
  - 模式/设置：`HKCU\Software\LiteOSD`（`LastHaseeMode` 等）
  - 电源模式：`HKLM\SYSTEM\CurrentControlSet\Control\Power\User\PowerSchemes\ActiveOverlayAcPowerScheme`
  - 安装版本：卸载项 `DisplayVersion`
- **安装测试**：
  ```powershell
  Start-Process -FilePath 'dist\LiteOSD-Setup-X.Y.Z.exe' -ArgumentList '/VERYSILENT','/SUPPRESSMSGBOXES','/NORESTART','/CLOSEAPPLICATIONS'
  ```
  等 ~8s 后核对 `DisplayVersion` 与运行进程（`tasklist | grep -i liteosd`）。
- **提权测试**：用真实路径（如复制到 `C:\Users\Public\`）或安装版，不要用 `subst` 盘。

### 测试后必须还原（防止污染用户环境）

- EC 模式恢复原值（通常 3 狂暴 / `LastHaseeMode` 对齐）、风扇全速关闭、超频/独显直连恢复原状态、Windows 电源模式恢复原值
- 输入法恢复中文、窗口/焦点尽量还原
- 删除 `C:\Users\Public` 下自建的临时脚本、截图、日志；结束测试启动的进程；恢复安装版进程运行

### 发版前手动验收（与 docs/DEVELOPMENT.md 清单一致）

1. Caps/Num Lock 各按两次：OSD 即时弹出、绿/灰、不抢焦点
2. 神舟菜单 办公/游戏 切换：勾选/OSD/回读一致
3. `Ctrl+Alt+Q` 连续三次：办公→游戏→狂暴→办公，EC 读回一致
4. 外部改 EC 模式：2s 内自动弹 OSD 同步
5. 极客开/关：`MODE=3 FAN=1` + `NvGetOC=100000`；关：`FAN=2 NvGetOC=0`；失败回滚
6. 独显直连/超频：提权辅助进程退出码 0，回读一致，测试后还原
7. 模拟重启恢复：模式/超频/风扇自动恢复并弹 OSD
8. 开关菜单后内存不增长、工作集 < 0.5 MB（无 IME 注入）
9. 菜单含「关于 LiteOSD vX.Y.Z」、两个独立平台子菜单、不支持方置灰
10. 空闲 5–10s CPU 时间增量为 0
11. 电源模式联动：狂暴/极客/联想性能/极客 → 最佳性能；办公/安静 → 平衡；游戏/均衡不动；外部切换/启动恢复同样联动
12. 显示语言：删除 `Lang` 启动跟随系统（中文系统→中文，其余→English）；菜单切 English 弹 `Language / English` 并持久化；中文恢复
13. 输入法中英文 OSD：Shift 单按 / Ctrl+Space / Win+Space 在中文/英文间切换，每次均立刻弹对应 OSD（连续多次不漏），中英文界面均不溢出
14. 后台服务压制：菜单勾选后提权弹「服务压制 / 后台服务已暂停」，原本运行的候选服务变为 Stopped 且生成账本；取消勾选、退出程序、强杀主进程后服务自动恢复、辅助进程退出、账本删除；中英文 OSD 不溢出
15. 联想 ITS 机型：菜单「联想电脑性能模式」可用（安静/智能/性能/极客）；`Ctrl+Alt+Q` 回读 `ITS_CurrentSettingV` 与 `LastLenovoMode` 一致；中英 OSD「智能模式 / Smart Mode」不溢出；电源 overlay 原生联动；测试后 `--elev-its=2` 还原智能模式

---

## 8. 版本与发布（强制，每次改动都执行）

> 不允许只改代码不升版本；不允许只推一个远端；不允许漏 tag、漏 Release 或漏安装包附件；网络失败必须重试到成功。

1. **升版本号**：修复升 patch、新功能升 minor。同步更新：
   - `Cargo.toml` → `version`
   - `installer/LiteOSD.iss` → `#define MyAppVersion`
   - `Cargo.lock`（编译自动更新）
   - `README.md` → 当前进度、安装包文件名、版本里程碑（必要时功能表与实测摘要）
   - `docs/DEVELOPMENT.md` / 本文件（协议/模块/验收项有变化时）
2. **构建与打包**：`build.bat` 成功；ISCC 生成 `dist\LiteOSD-Setup-X.Y.Z.exe`；本机静默安装并确认 `DisplayVersion`。
3. **提交与打 tag**（中文 conventional commit，只 add 相关文件）：
   ```bash
   git add <changed files>
   git commit -m "feat|fix|docs: <说明>"
   git tag -a vX.Y.Z -m "LiteOSD vX.Y.Z"
   ```
4. **推送双远端**（GitHub 必须走本机代理，Clash 127.0.0.1:7897；Gitee 直连）：
   ```bash
   https_proxy=http://127.0.0.1:7897 http_proxy=http://127.0.0.1:7897 GIT_TERMINAL_PROMPT=0 git push origin main refs/tags/vX.Y.Z
   GIT_TERMINAL_PROMPT=0 git push gitee main refs/tags/vX.Y.Z
   ```
5. **创建 Release 并上传安装包**（两端都要）：
   - 令牌从 Windows 凭据管理器取：`printf 'protocol=https\nhost=github.com\n\n' | git credential fill`（`gitee.com` 同理）。**令牌不得写入仓库或落盘文件**。
   - 用 **Python + UTF-8** 调 API（避免 Git Bash/Windows curl 传中文变 GBK 乱码）：
     - GitHub：`POST https://api.github.com/repos/Robot1937/LiteOSD/releases`，附件上传到 `uploads.github.com/repos/.../releases/{id}/assets?name=LiteOSD-Setup-X.Y.Z.exe`（`Content-Type: application/octet-stream`）。代理偶发 EOF/000，必须重试并先按 tag GET 幂等检查。
     - Gitee：`POST https://gitee.com/api/v5/repos/robot1937/LiteOSD/releases`（表单/JSON 带 `access_token`），附件用 `https://gitee.com/api/v5/repos/robot1937/LiteOSD/releases/{id}/attach_files` 的 multipart 上传；创建响应可能不含 `upload_url`，用 `GET .../releases/tags/vX.Y.Z` 取 `id`。
6. **验证 Release**：两端按 tag 查询，确认 tag、正文（中文无乱码）、附件文件名与大小正确。
7. **回复用户**：给出改动内容、版本号、实测/自检结果、两端 Release 链接。

---

## 9. 踩坑速查（历史教训）

- **中文路径**：GNU ld/dlltool 失败 → 必须 `subst X:`（`build.bat` 已封装）；提权进程看不到 subst 盘符。
- **资源嵌入**：windres 不可用、GNU ld 拒绝 `.res` → 已在 `build.rs` 手写 COFF `.rsrc`，不要更换方案。
- **输入法注入**：菜单置前台会让搜狗往进程注入 ~35 MB → `disable_ime()` 不可删；探测 IME 必须用跨进程 `WM_IME_CONTROL`，不要 `ImmGetContext`。
- **UEFI GUID**：`Get/SetFirmwareEnvironmentVariableW` 的 Unicode `lpGuid` 传字符串不是二进制。
- **WMI vtable**：索引对照 `wbemcli.idl` 核对，不要凭直觉。
- **Ime OSD 缓存错位**：单次延迟查询 + 纯缓存判断会在启动偏差/延迟/鼠标切换后失效，表现为「按两次 Shift 才显示」；保持基准采样 + 8×70ms 窗口 + watcher 校准。
- **Windows 电源模式**：只作用于当前供电状态对应 overlay；`PowerSetActiveOverlayScheme` 缺失时静默跳过。联想 ITS 机型由 LenovoProcessManagement 原生联动，不要再覆盖。
- **联想 ITS 控制码**：`OpenServiceW` 打开服务必须用 `SERVICE_USER_DEFINED_CONTROL=0x0100`；`0x0040` 是 `SERVICE_PAUSE_CONTINUE`，会导致 `ControlService` 失败。
- **Rust 1.101+ UCRT 链接**：windows-gnu 默认可能链宿主机 UCRT，引入不存在的 `api-ms-win-crt-private-l1-1-0.dll`，启动报「并行配置不正确」；`build.bat` 已设 `RUSTFLAGS=-C link-self-contained=yes`。
- **GitHub 凭据**：Windows 凭据管理器必须只留一条 github.com 凭据（重复会导致 GCM 弹选择账户窗口）；现用 Fine-grained PAT（仅 LiteOSD 仓库 Contents 读写）。
- **GitHub 网络**：代理节点偶发切换导致 SSL EOF/超时，重试即可；推送/API 都需带 `https_proxy=http://127.0.0.1:7897`。
- **Gitee 中文乱码**：不要用 curl 命令行直接传中文；用 Python `urllib` UTF-8。
- **Gitee 仓库安全**：历史误删过 `LiteOSD`（已恢复）；只允许删除用户明确点名的旧仓库，不确定时先问。
- **后台服务压制**：提权辅助进程必须持有主进程句柄，主进程被强杀时自动恢复；账本必须先落盘再停服务，记录开机时间防止重启后误启动已自启的服务；不要把打印服务（Spooler/PrintNotify）纳入，以免中断打印任务；强杀全部 `LiteOSD.exe`（如卸载/更新脚本）会同时杀掉辅助进程，依赖账本在下次开启时恢复。
- **PowerShell 探针**：脚本变量 `$pid` 是只读保留变量，改用 `$procId`；WinForms 消息循环脚本在本环境可能无输出，需要交互式输入法测试时优先把前台切到真实输入框（如 Qoder 输入框）再注入按键。

---

## 10. 收尾自检（Definition of Done）

- [ ] 需求已实现且符合第 2 节全部硬性约束（零依赖、低占用、未破坏 `disable_ime`、写入有回读、权限走提权辅助）
- [ ] 所有新增/修改文案中英双语，中/英界面截图均不溢出
- [ ] 相关文档已更新：`README.md`（功能/实测/里程碑/安装包名）、`docs/DEVELOPMENT.md`（协议/模块/验收项）、必要时本 `AGENTS.md`
- [ ] `build.bat` 通过且无警告；版本号在 `Cargo.toml`、`installer/LiteOSD.iss`、README 三处一致
- [ ] 后台服务压制开启/关闭/异常退出后服务均已恢复、账本已清理（无残留停止的服务）
- [ ] 实机验证通过；测试后已还原所有硬件/系统/输入法状态并清理临时文件
- [ ] 已提交、打带注释 tag、推送 GitHub + Gitee（main + tag 均成功）
- [ ] 两端 Release 已创建并上传 `LiteOSD-Setup-X.Y.Z.exe`，已核对附件
- [ ] 本机已安装新版本并确认运行（或明确告知用户未做安装测试）
