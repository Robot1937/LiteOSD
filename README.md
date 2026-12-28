# LiteOSD 🖥️
> 轻量级 OSD 指示器 + 性能模式调度 · 神舟 / 联想双平台 · 单 exe · 零依赖

[![Rust](https://img.shields.io/badge/Rust-1.100-000000?logo=rust)]() [![Windows](https://img.shields.io/badge/Windows-10%2F11-0078D6?logo=windows)]() [![Win32](https://img.shields.io/badge/Win32-Pure%20API-5C2D91)]() [![Dependencies](https://img.shields.io/badge/dependencies-0-brightgreen)]() [![Size](https://img.shields.io/badge/exe-~570%20KB-orange)]() [![License](https://img.shields.io/badge/license-MIT-blue)]()

## 📋 项目简介

神舟自带 ControlCenterOSD 走 EC/MCU 通信，按 Caps Lock 要等 2–3 秒才弹提示；而 Lenovo Legion Toolkit（LLT）的模式切换又被绑死在联想硬件上。**LiteOSD 用纯 Win32 API + GDI+ 把这两件事合成一个 ~570 KB 的绿色小工具**：

- 按 **Caps Lock / Num Lock** 在屏幕底部居中弹出圆角半透明提示，即时响应
- **性能模式调度**：自动识别平台，同一份 exe / 安装包在神舟和联想笔记本上都能用
  - 神舟电脑（EC 端口驱动）：办公 / 游戏 / 狂暴 + **独显直连** + **超频模式** + **极客模式**
  - 联想拯救者（WMI `LENOVO_GAMEZONE_DATA`）：安静 / 均衡 / 性能 / 极客
  - 联想 ThinkBook / IdeaPad / YOGA 等（`LenovoProcessManagement` ITS 调度服务）：安静 / 智能 / 性能 / 极客
- 不依赖任何第三方 crate（`Cargo.lock` 无外部包），不用装运行库，开机自启常驻托盘

> **当前进度**：v1.9.4 ✅ | 神舟侧 6 项功能 + 后台服务压制全量实测通过 | 联想 ThinkBook 16 G8（21SH）ITS 真机实测通过（菜单识别 / 热键切换 / 寄存器回读 / 中英 OSD / 电源模式原生联动）| 拯救者 WMI 链路自检通过（缺真机）| 空闲 CPU 0 ms、工作集 < 0.5 MB | 单文件 exe ~610 KB | 附 [开发手册](docs/DEVELOPMENT.md) 与 [AGENTS.md](AGENTS.md)

## ✨ 核心功能

| # | 域 | 关键能力 |
|---|---|---|
| ① | ⌨️ 锁定键 OSD | Caps Lock / Num Lock 即时提示 · 开=绿色键帽 / 关=灰色键帽 · 淡入上滑 + 停留 + 淡出 · 不改焦点、鼠标可穿透 · 始终置顶（最大化窗口不遮挡）· 高 DPI 自适应 |
| ② | 🎮 神舟性能模式 | 办公 / 游戏 / 狂暴（EC 命令 17 读、写端口切）· 外部变化 2s 轮询同步 · 记住上次选择开机恢复 |
| ③ | 🖥️ 神舟独显直连 | 读写 UEFI 变量 `SaSetup`（`[0xB1]` 1=独显 0=混合）· 切换后 OSD 提示需重启 · 未提权时用显示适配器推断状态 |
| ④ | ⚡ 神舟超频模式 | NVAPI `SetPstates20`：核心 +100 MHz / 显存 +400 MHz · 重启自动恢复 |
| ⑤ | 🚀 神舟极客模式 | 一键 **狂暴 + 风扇全速（EC 14/15/16）+ 超频** 极致性能释放 · 勾选态按实际硬件状态实时计算 |
| ⑥ | 💻 联想性能模式 | 双后端：拯救者 WMI `LENOVO_GAMEZONE_DATA`（安静 / 均衡 / 性能 / 极客，含 LLT 安静→性能过渡规避）；ThinkBook / IdeaPad 等 `LenovoProcessManagement` ITS 调度服务（安静 / 智能 / 性能 / 极客，提权辅助进程 `--elev-its` 发送服务控制码并回读寄存器）|
| ⑦ | 🧰 托盘与菜单 | 「神舟电脑性能模式」「联想电脑性能模式」两个独立顶级子菜单 · 不支持的一方置灰 · 开机自启勾选 · 「关于 LiteOSD vX.Y.Z」点击弹版本 OSD · 单实例 |
| ⑧ | ⌨️ 全局热键 | `Ctrl+Alt+Q` 循环切换当前平台模式（神舟：办公→游戏→狂暴→办公；联想：安静→均衡/智能→性能→安静）|
| ⑨ | 💾 状态持久化 | `HKCU\Software\LiteOSD`：`LastHaseeMode` / `LastLenovoMode` / `LastOc` / `LastFanFull` / `Lang`，开机自动恢复 |
| ⑩ | 🔋 Windows 电源模式联动 | 切狂暴 / 极客 / 联想性能 / 极客 → Windows「最佳性能」· 切办公 / 安静 → 「平衡」· 游戏 / 均衡不改动 · 外部切换与开机恢复同步联动；联想 ITS 机型由调度服务原生双向联动（安静→最佳能效、性能/极客→最佳性能、智能→平衡），程序不再覆盖 |
| ⑪ | 🌐 中英文切换 | 菜单「显示语言 › 中文 / English」· 默认跟随系统显示语言（中文系统→中文，其余语言一律 English）· 手动选择后持久化到 `HKCU\Software\LiteOSD\Lang` 覆盖默认 · 菜单 / OSD / 托盘提示全部双语 |
| ⑫ | 🔤 输入法中英文 OSD | 输入法切中/英时底部弹提示：蓝色「中 / 中文」/ 灰色「英 / 英文」· 支持 Shift 单按、Ctrl+Space、Win+Space 与 IME WinEvent · 只读前台状态不注入 IME |
| ⑬ | 🧹 后台服务压制 | 手动菜单开关（不跟随性能模式 / 不自动识别）· 提权辅助进程暂停 `WSearch` / `WMPNetworkSvc` / `MapsBroker` / `DiagTrack` / `RetailDemo` · 账本落盘、关闭/退出/主进程异常退出自动恢复 · OSD 双语提示 |

### 托盘菜单布局

```text
神舟电脑性能模式   Ctrl+Alt+Q 循环切换 >
├── 办公模式 / 游戏模式 / 狂暴模式
├──────────
├── 独显直连        切换后需重启
├── 超频模式
├──────────
└── 极客模式        狂暴 + 风扇全速 + 超频
联想电脑性能模式 >            ← 在神舟机器上整项置灰
├── 安静模式 / 均衡模式（ITS 机型为 智能模式）/ 性能模式
└── 极客模式
✓ 后台服务压制    需管理员    ← 手动开关
──────────
✓ 开机自启
显示语言 >                    ← 中文 / English 二选一
关于 LiteOSD v1.7.0          ← 点击弹 OSD 显示当前版本
──────────
退出
```

- 左键单击托盘图标：预览当前 Caps Lock 状态
- 两种平台都可用时两个子菜单同时可用；真实机器只会命中其一（能访问神舟 EC 驱动 → 神舟；否则探测联想：优先拯救者 WMI，不可用时回退 ITS 调度服务）
- 「显示语言」切到 English 后，菜单、OSD 与托盘提示整体切换为英文（英文重开菜单即生效，OSD 弹出语言切换提示）

### 平台功能明细

#### 神舟电脑（检测到 `\\.\ReadAndWritePort` 时）

对应神舟 Control Center 的「系统模式」与系统设置：

| 功能 | 实现 / 值 | 说明 |
| --- | --- | --- |
| 办公模式 | EC 1 | 蓝色「办」/ 安静省电 |
| 游戏模式 | EC 2 | 橙色「游」/ 均衡性能 |
| 狂暴模式 | EC 3 | 红色「狂」/ 满血性能；**不受电源适配器限制**（电池下也会尝试写入，是否被 EC 固件接受以回读校验为准）|
| 独显直连 | UEFI `SaSetup` `[0xB1]=1`、`[0xB7]=0` | 切换后**重启生效**；关闭即混合输出。写入需管理员（提权辅助进程），OSD 提示「需重启」但不自动重启 |
| 超频模式 | NVAPI Pstates20 | 开启：核心 +100 MHz、显存 +400 MHz；关闭：归零。写入需管理员，重启自动恢复 |
| 极客模式 | 狂暴 + 风扇全速 + 超频 | 紫色「极」/ 全速释放；一键全开。关闭极客 = 风扇恢复正常 + 关闭超频（档位保持狂暴）；切到办公/游戏或手动关超频也会顺带关掉风扇全速 |

- **性能模式**：每 2 秒读一次 EC，硬件按键 / Control Center 等外部改动也会弹 OSD 同步；记住上次选择，启动时自动切回
- **极客模式勾选状态** = 当前是否「狂暴 + 风扇全速 + 超频」三者同时成立，实时反映硬件而非软件记忆
- **Windows 电源模式联动**：切到狂暴 / 极客 → Windows 电源模式设为「最佳性能」；切到办公 → 恢复「平衡」；游戏不改动

#### 联想电脑（未检测到神舟 EC 时：优先拯救者 WMI，其次 ITS 调度服务）

**拯救者（`root\WMI` → `LENOVO_GAMEZONE_DATA`，与 LLT 相同）**

| 模式 | SmartFanMode 值 | OSD | 说明 |
| --- | --- | --- | --- |
| 安静模式 | 1 | 蓝色「静」/ 低噪省电 | |
| 均衡模式 | 2 | 橙色「衡」/ 智能均衡 | |
| 性能模式 | 3 | 红色「性」/ 满血释放 | 电池供电时不可选（与 LLT 一致）|
| 极客模式 | 4 | 紫色「极」/ 自定义释放 | 即 LLT 的 GodMode（自定义模式）槽位，电池供电时不可选（与 LLT 一致）|

- 支持 `GetSmartFanMode` / `SetSmartFanMode(Data)` / `IsSupportSmartFan`，含 LLT 的安静→性能过渡规避（先切均衡等 500 ms 再切性能）
- **Windows 电源模式联动**：切到性能 / 极客 → 「最佳性能」；切到安静 → 「平衡」；均衡不改动
- ⚠️ 说明：LLT 的 GodMode 在模式 4 之后还会额外写入自定义风扇曲线与 CPU/GPU 功耗参数（依赖机型能力数据），本程序只做 EC 模式切换——极客模式的风扇/功耗行为沿用 EC 中已有的自定义配置（默认值或此前由 LLT 写入的配置）
- ⚠️ 拯救者 WMI 分支仍缺真机复测（链路自检通过）；ThinkBook / IdeaPad 等机型该 WMI 接口常返回 `0x8004100C`（不支持），会回退到下面的 ITS 后端

**ThinkBook / IdeaPad / YOGA 等（`LenovoProcessManagement` ITS 调度服务）**

读取 `HKLM\SYSTEM\CurrentControlSet\Services\LenovoProcessManagement\Performance\PowerSlider`（`Version ≥ 8192` 且存在 `ITS_FN_Capability`、服务运行中）：`ITS_FN_Capability & 0x10` 时读 `ITS_CurrentSettingV`，否则读 `ITS_CurrentSetting`。写入需管理员，向服务发送 SERVICE_USER_DEFINED_CONTROL 控制码：

| 模式 | 内部档位 | 服务控制码 | 寄存器值 | OSD | 说明 |
| --- | --- | --- | --- | --- | --- |
| 安静模式（省电） | 1 | 164 | 1 | 蓝色「静」/ 低噪省电 | |
| 智能模式（自动） | 2 | 163 | 0 | 橙色「智」/ 自动调度（英文 `Smart Mode`）| 对应 LLT 的 ITS Auto |
| 性能模式 | 3 | 165 | 3 | 红色「性」/ 满血释放 | 电池供电时不可选 |
| 极客模式 | 4 | 172 | 4 | 紫色「极」/ 自定义释放 | 电池供电时不可选；实测回读 `ITS_CurrentSettingV` 从 0/1/3 切到 4 一致（`ITS_CurrentSetting` 仍为 3，故按容量位选版本化值读取）|

- 写入走提权辅助进程 `--elev-its=<档位>`（打开服务 `SERVICE_USER_DEFINED_CONTROL` = `0x0100`；注意 `0x0040` 是 `SERVICE_PAUSE_CONTINUE` 会失败），发送控制码后每 200 ms 轮询寄存器最多 3 秒回读校验，失败会自动切回原档位
- **Windows 电源模式联动由调度服务原生完成**：实测切到性能/极客 → `ActiveOverlayAcPowerScheme` 变 `ded574b5-…`（最佳性能），安静 → `961cc777-…`（最佳能效），智能 → 全 0（平衡）；反向改 Windows 电源模式也会带动 ITS 模式变化。因此 ITS 后端跳过 `power::sync_lenovo`（若按拯救者规则把安静模式强制写回「平衡」，固件会把 ITS 模式反向拉回智能）
- 菜单中档位 2 显示为「智能模式 / Smart Mode」，其余与拯救者同名；开机恢复沿用 `LastLenovoMode`

## ⚡ 资源占用

实测环境：2560×1440 @150%，神舟 HBE6S（iGPU/RTX 4070 Laptop），v1.4.1 安装版：

| 项目 | 数值 |
| --- | --- |
| 空闲 CPU | **0 ms / 6 s**（模式轮询只是 2 秒一次带休眠的 EC 读）|
| 私有内存 | 约 4–5 MB（含已加载的 nvapi64 等系统库）|
| 工作集 | 空闲 **< 0.5 MB**（启动后、每次 OSD 隐藏、每次菜单关闭后自动 `SetProcessWorkingSetSize` 裁剪）|
| exe 体积 | **~570 KB**（opt-level=z + LTO + strip + panic=abort）|
| 安装包 | ~2.4 MB |

> 实测坑：托盘菜单短暂置前台会让搜狗输入法向本进程注入 ~35 MB 的 DLL，程序启动时已对本进程禁用 IME/TSF（`ImmDisableIME` / `ImmDisableTextFrameService` / `ImmAssociateContextEx`），菜单弹出后内存不增长（菜单开合后实测工作集 420 KB）。

## 🏗️ 技术栈

| 类别 | 选型 |
| --- | --- |
| 语言 | Rust 1.101（edition 2021），**零第三方 crate** |
| 图形 | Win32 分层窗口 + GDI+ 扁平 API（运行时 `LoadLibrary` 解析）|
| 窗口/输入 | 纯 Win32：`WH_KEYBOARD_LL` 键盘钩子、`UpdateLayeredWindow`、`TrackPopupMenu`、`RegisterHotKey` |
| EC 通信 | 神舟 `ioportdrv` 驱动 `\\.\ReadAndWritePort`（IOCTL 端口读写）|
| 固件变量 | UEFI `SaSetup`（`Get/SetFirmwareEnvironmentVariableW` + `SeSystemEnvironmentPrivilege`）|
| 显卡超频 | NVAPI（`nvapi64.dll` + `nvapi_QueryInterface`）|
| 联想模式 | 手写 WMI COM 客户端（拯救者 SmartFan）+ SCM 自定义控制码 / 注册表读取（ThinkBook 等 ITS 调度服务）|
| 电源模式联动 | `powrprof.dll` 的 `PowerSetActiveOverlayScheme`（运行时 `LoadLibrary` 解析，缺失时静默跳过）|
| 输入法状态 | `imm32.dll` 的 `ImmGetDefaultIMEWnd` + `WM_IME_CONTROL(IMC_GETCONVERSIONMODE)`（运行时解析，只读前台 IME 窗口）|
| 提权 | `ShellExecuteExW("runas")` 自提权辅助进程（`--elev-dgpu` / `--elev-oc` / `--elev-its` 一次性；`--elev-boost-host` 在服务压制开启期间存活）|
| 服务压制 | SCM `OpenSCManagerW` / `ControlService(STOP)` / `StartServiceW`（仅暂停/恢复运行状态，不改启动类型；账本 `%LOCALAPPDATA%\LiteOSD\service_ledger.txt`）|
| 打包 | Inno Setup 7（中文向导，含开机自启任务与卸载）|
| 构建 | `cargo build --release --target x86_64-pc-windows-gnu`（GNU 工具链，免 VS / Windows SDK）|

## 📂 目录结构

```text
神舟电脑调度器/                       ← 项目根（本地路径，仓库名 LiteOSD）
├── README.md                        ← 本文件
├── AGENTS.md                        ← 开发规范与收尾自检清单（AI 代理 / 贡献者必读）
├── LICENSE                          ← MIT
├── docs/
│   └── DEVELOPMENT.md               ← 开发手册（环境 / IDE / 代码导读 / 扩展指南 / 发版流程）
├── Cargo.toml / Cargo.lock          ← 无 external crates
├── build.bat                        ← 一键编译（自动 subst X: 映射 ASCII 盘符）
├── build.rs                         ← 生成图标 assets/app.ico + VS_VERSIONINFO 版本资源 + 手写 COFF .rsrc 嵌入 exe
├── assets/
│   └── app.ico                      ← 生成产物（安装包与 exe 共用）
├── installer/
│   ├── LiteOSD.iss                  ← Inno Setup 脚本
│   └── ChineseSimplified.isl        ← 安装向导中文语言文件
└── src/
    ├── main.rs                      ← 入口：平台识别、托盘菜单、热键、提权辅助模式、轮询、键盘钩子
    ├── boost.rs                     ← 后台服务压制：提权辅助进程、服务暂停/恢复、账本
    ├── osd.rs                       ← 分层窗口 OSD：DIB 渲染、动画、Toast 样式
    ├── ec.rs                        ← 神舟 EC 端口访问：性能模式 + 风扇全速
    ├── dgpu.rs                      ← 神舟独显直连：UEFI SaSetup 读写 + 显示适配器推断
    ├── nvapi.rs                     ← 神舟超频模式：NVAPI Get/SetPstates20
    ├── wmi.rs                       ← 联想拯救者性能模式：极简 WMI COM 客户端（纯 FFI）
    ├── its.rs                       ← 联想 ITS 调度服务模式（ThinkBook 等）：寄存器读取 + 服务控制码（提权写入）
    ├── power.rs                     ← Windows 电源模式联动：powrprof overlay API
    ├── lang.rs                      ← 界面语言（中文 / English）全局开关与文案选择
    ├── ime.rs                       ← 输入法中英文状态探测（IMM32，只读前台窗口）
    ├── gp.rs                        ← GDI+ 扁平 API 运行时绑定
    ├── win.rs                       ← 手写最小 Win32 FFI（无 windows-sys 依赖）
    ├── tray.rs                      ← 托盘图标
    ├── autostart.rs                 ← HKCU Run 开机自启读写
    └── settings.rs                  ← HKCU\Software\LiteOSD 持久化
```

## 📥 下载与安装

| 来源 | 地址 |
| --- | --- |
| GitHub Releases | https://github.com/Robot1937/LiteOSD/releases |
| Gitee Releases | https://gitee.com/robot1937/LiteOSD/releases |

下载 `LiteOSD-Setup-1.9.4.exe` 双击安装：中文向导 → 可选「开机自动启动」→ 安装到 `C:\Program Files\LiteOSD` → 启动后常驻托盘（托盘图标为蓝底白色 A；Win11 默认折叠在任务栏 `^` 溢出面板里，可拖到任务栏常显）。卸载时自动移除自启项并结束进程。

## 🎮 使用说明

| 操作 | 行为 |
| --- | --- |
| 托盘右键 → 神舟电脑性能模式 | 办公 / 游戏 / 狂暴 · 独显直连（需重启）· 超频模式 · 极客模式 |
| 托盘右键 → 联想电脑性能模式 | 安静 / 均衡 / 性能 / 极客（ThinkBook 等 ITS 机型为 安静 / 智能 / 性能 / 极客）|
| 全局热键 `Ctrl+Alt+Q` | 循环切换当前检测到的平台模式（开机自启后全局生效）|
| 托盘左键单击 | 预览当前 Caps Lock 状态 |
| 托盘右键 → 关于 LiteOSD vX.Y.Z | 点击后 OSD 提示当前版本号（编译期取自 `Cargo.toml`）|
| 托盘右键 → 后台服务压制 | 手动开关：开启后提权辅助进程暂停 `WSearch` / `WMPNetworkSvc` / `MapsBroker` / `DiagTrack` / `RetailDemo`，关闭或退出程序/注销关机时恢复；不跟随性能模式、不自动识别游戏 |
| 托盘右键 → 开机自启 / 退出 | 切换 HKCU Run 自启项 / 退出程序 |
| 模式联动 Windows 电源模式 | 神舟狂暴 / 极客、拯救者联想性能 / 极客 → 「最佳性能」；神舟办公 / 拯救者安静 → 「平衡」；游戏 / 均衡不改动；ITS 机型由联想调度服务原生联动（安静→最佳能效、性能/极客→最佳性能、智能→平衡）|
| 托盘右键 → 显示语言 | 子菜单选「中文」或「English」，即时刻切换菜单、OSD、托盘提示语言并记住选择；未选择过时默认跟随系统显示语言（中文→中文，其他→English）|
| 输入法中英文切换（Shift 单按 / Ctrl+Space / Win+Space） | 底部自动弹 OSD：中文=蓝色键帽「中」+「中文」；英文=灰色键帽「英」+「英文」（English 界面为 `EN / Input Method / English`）|

**权限说明**

- 普通权限即可使用：Caps/Num OSD、神舟性能模式、风扇全速、拯救者 WMI 联想性能模式读取；ITS 机型读取同样普通权限（写寄存器改模式除外）
- **独显直连、超频模式（及首次开启极客模式时的超频部分）、联想 ITS 模式切换需要管理员**：程序通过 UAC 以管理员身份重新运行自身执行写入（`--elev-dgpu=1` / `--elev-oc=1` / `--elev-its=<档位>`），用户拒绝授权则弹「需要权限」OSD
- **后台服务压制需要管理员**：开启时通过 UAC 启动提权辅助进程（`--elev-boost-host=<主进程PID>`），它在开启期间存活并负责暂停/恢复服务；关闭、退出程序或主进程被结束时自动恢复。用户拒绝授权则弹「需要权限」OSD
- 本机若关闭了 UAC 提示则提权静默完成；标准 UAC 设置下会弹一次授权框
- 用 `subst` 虚拟盘里的 exe 运行时，提权进程看不到该盘符（会提示需要权限）——独显直连/超频请用安装版或复制到真实路径

**已知限制**

- 神舟狂暴/极客模式在电池下是否生效由 EC 固件决定：固件接受则正常切换，拒绝则回读校验不过、OSD 提示「切换失败」并保持原模式（未在断电状态下实测）
- 联想拯救者侧只切 WMI 模式，未做 LLT 的自定义风扇曲线/功耗参数联动；ITS 侧只切调度服务档位，不写风扇曲线/功耗参数
- Windows 电源模式联动依赖 Win11 的 overlay API（`PowerSetActiveOverlayScheme`），旧版系统缺失该导出时静默跳过；只写入当前供电状态对应的电源模式
- 输入法状态通过 IMM32 读取前台窗口的默认 IME 窗口，纯 TSF 且不兼容 IMM32 的输入法可能无法读取（静默跳过、不误弹）；鼠标点击输入法状态栏切换依赖输入法派发 IME WinEvent，未派发时不会弹 OSD
- 独显直连切换后需要你自行重启电脑才会应用
- 后台服务压制只暂停上述 5 个服务的运行状态（不修改启动类型，不改打印服务链）；若主进程与提权辅助进程被一起强制结束，服务会在重启后按原启动类型自行恢复，账本在下次开启压制时也会先尝试恢复

## 🔌 协议备忘（逆向自厂商软件）

- **神舟 EC**（驱动 `ioportdrv` / `\\.\ReadAndWritePort`）：IOCTL `0x9C402004` 读端口、`0x9C402008` 写端口；序列 `Write(108,222)` → `Write(104,cmd)` → 读 `104`；cmd 17=查模式(1/2/3)，cmd 5=查供电(3=已接电源，v1.4.1 起不再作为门控)，cmd=目标值=切模式；cmd 16=查风扇全速(1=开 2=关)，cmd 14/15=开/关风扇全速（各连发两次）；跨进程互斥体 `Global\IO_Mutex`
- **神舟独显直连**：`GetFirmwareEnvironmentVariableW("SaSetup", "{72C5E28C-7783-43A1-8767-FAD73FCCAFA4}", buf, 3000)` —— **Unicode 版 lpGuid 是 GUID 字符串而非二进制指针**；变量约 1400 字节，改 `[0xB1]`/`[0xB7]` 后 `SetFirmwareEnvironmentVariableW` 写回；需 `SeSystemEnvironmentPrivilege` + 管理员
- **神舟超频**：NVAPI `nvapi_QueryInterface`：`NvAPI_Initialize(0x0150E828)`、`NvAPI_EnumPhysicalGPUs(0xE5AC921F)`、`NvAPI_GPU_GetPstates20(0x6FF81213)`、`NvAPI_GPU_SetPstates20(0x0F4DAE6B)`；结构 0x1cf8 字节、版本 0x31CF8；入参时钟域 `+0x1C`（0=核心 4=显存）与值 `+0x28`（kHz），出参核心偏移 `+0x28`、显存偏移 `+0x54`；写入需管理员（非管理员返回 -137）
- **联想**：`root\WMI` → 查询 `LENOVO_GAMEZONE_DATA` 实例 → `GetSmartFanMode` / `SetSmartFanMode(Data)` / `IsSupportSmartFan`；`IWbemServices` vtable 索引务必对照 `wbemcli.idl`（`ExecQuery`=20、`ExecMethod`=24）。`GetMethod` 只能对类对象调用（传实例对象会失败），无入参方法 `ppInSignature` 可为 NULL（`ExecMethod` 入参传 NULL）；部分机型 `IsSupportSmartFan` 返回 `VT_BOOL` 或调用失败，只要 `GetSmartFanMode` 能读到 1..4 也判定为支持
- **联想 ITS（`its.rs`）**：`HKLM\SYSTEM\CurrentControlSet\Services\LenovoProcessManagement\Performance\PowerSlider` 的 `Version`/`ITS_FN_Capability`/`ITS_CurrentSetting(V)`；写模式通过 SCM `OpenServiceW(SERVICE_USER_DEFINED_CONTROL=0x0100)` + `ControlService(code)` 发 163/164/165/172；服务同时负责与 Windows 电源 overlay 双向同步；实测 ThinkBook 16 G8 IRL（21SH，BIOS QZCN24WW）`LENOVO_GAMEZONE_DATA` 查询返回 `0x8004100C`，只能走此通路
- **Windows 电源模式**：`powrprof.dll!PowerSetActiveOverlayScheme(GUID)` 运行时解析；平衡 `00000000-0000-0000-0000-000000000000`、最佳性能 `ded574b5-45a0-4f42-8737-46345c09c238`、最佳能效 `961cc777-2547-4f9d-8174-7d86181b8a7a`（本程序未用）；可在 `HKLM\SYSTEM\CurrentControlSet\Control\Power\User\PowerSchemes\ActiveOverlayAcPowerScheme` 验证结果
- **后台服务压制**：SCM `OpenSCManagerW(SC_MANAGER_CONNECT)` → `OpenServiceW(QUERY_STATUS|STOP/START)` → `ControlService(SERVICE_CONTROL_STOP)` / `StartServiceW`，只操作运行状态；提权辅助进程通过命名事件 `Local\LiteOSD_BoostStop` / `Local\LiteOSD_BoostReady` 与主进程同步，并等待主进程句柄感知异常退出；账本 `%LOCALAPPDATA%\LiteOSD\service_ledger.txt` 记录系统启动时间（分钟）与待恢复服务名，重启后自动失效；账本丢失/损坏时辅助进程回退到内存中的已暂停服务列表
- **输入法状态**：`GetKeyboardLayout(前台线程)` 判断是否中文布局（0804 / 0404 / 0C04 / 1004）；中文布局下取 `ImmGetDefaultIMEWnd(前台窗口)` 的句柄，发 `WM_IME_CONTROL` + `IMC_GETCONVERSIONMODE`，返回值的 `IME_CMODE_NATIVE (0x1)` 位为 1 即中文（独立探针实测：Sogou 中文 `0x401` / 英文 `0x0`）；切换事件来自键盘钩子（Shift 单按、Ctrl+Space、Win+Space）与 `SetWinEventHook(0x80..0x82, EVENT_OBJECT_IME_*)`

## 🧪 实测验证摘要

开发机：神舟 HBE6S（BIOS 1.03_Hasee），2560×1440 @150%，Windows 11；每一项都通过读取真实 EC / UEFI 变量 / 原版 `NvGetOC` 回读确认：

| 功能 | 验证方式与结果 |
| --- | --- |
| Caps / Num OSD | `keybd_event` 模拟按键 + 截图：开/关两态、淡入淡出、4 种模式 OSD 全部目检通过 |
| 神舟性能模式 | 菜单与 `Ctrl+Alt+Q` 3→1→2→3 循环，EC 读回 1/2/3 一致；外部脚本改 EC 后 0.7s 内弹 OSD |
| 开机恢复 | 模拟重启（EC 改回默认 2）后启动：自动恢复为保存的 3 并弹 OSD |
| 独显直连 | 菜单切换后原版 `GetVarible()` 0→1 / 1→0 回读一致；提权辅助进程退出码 0；已还原 |
| 超频模式 | 开关后原版 `NvGetOC()` 100000→0→100000；`LastOc` 同步；启动自动恢复验证通过；已还原 |
| 极客模式 | 开启后 EC `MODE=3 FAN=1` + `NvGetOC=100000`，紫色 OSD；模拟重启后三项自动恢复；关闭后 `FAN=2 / NvGetOC=0`；已还原 |
| 托盘菜单 | 两个独立顶级子菜单；选中项勾选与硬件一致；点击外部正常关闭；菜单关闭后工作集 420 KB、无输入法注入 |
| 联想 WMI 链路 | 神舟开发机正确判定为非联想；同代码路径调用 `StdRegProv.GetStringValue` 返回 0；v1.9.3 修复 `GetMethod` 必须传类对象、无入参方法 `ppInSignature` 可为 NULL、支持 `VT_BOOL`（拯救者真机仍缺）|
| 联想 ITS 真机（ThinkBook 16 G8 IRL / 21SH，v1.9.4）| 平台判定为联想；菜单「联想电脑性能模式」可用并显示「安静模式 / ✓ 智能模式 / 性能模式 / 极客模式」（英文 `Quiet Mode / ✓ Smart Mode / Performance Mode / Geek Mode`）；`Ctrl+Alt+Q` 智能→性能→安静→智能，`ITS_CurrentSettingV` 回读 0→3→1→0，`LastLenovoMode` 与菜单勾选同步；`--elev-its=3/1/4` 提权辅助退出码 0 且寄存器回读一致，非法失败回滚；OSD 中文「智能模式」/ 英文 `Smart Mode` 截图无溢出；电源 overlay 随模式原生变为最佳性能 / 最佳能效 / 平衡；测试后已还原自动模式与平衡电源模式 |
| Windows 电源模式联动 | `Ctrl+Alt+Q` 3→1→2→3：切到办公后 `ActiveOverlayAcPowerScheme` 变为平衡 GUID，切游戏保持不变，切回狂暴变回最佳性能 GUID（`rc=0`）|
| 中英文切换 | `Lang=1` 启动后 OSD 截图检查：英文 Office / Gaming / Turbo 文案完整无溢出；`Lang` 持久化读写正常；未设置 `Lang` 时按系统语言（本机 zh-CN → 中文）|
| 输入法中英文 OSD | 本机 Sogou 实测 Shift 单按：中文 `0x401` ⇄ 英文 `0x0`，OSD 分别显示蓝色「中 / 中文」与灰色「英 / 英文」；English 界面显示 `EN / Input Method / English`，截图检查无溢出；连续 6 次切换每次均立即弹 OSD（采样窗口 + 缓存校准修复偶发需按两次）|
| OSD 置顶层级 | 前台最大化窗口（Qoder，`(-8,-8,2568,1400)`）下触发 Caps Lock：实测 OSD 位于 z-order 置顶带（索引 12，前台窗口 35），不再被最大化窗口遮挡 |
| 后台服务压制 | 实测开启：提权辅助进程暂停 `WSearch`（其余候选服务本机未运行），账本/状态文件正确；关闭、退出 `WM_CLOSE`、强杀主进程三种路径均在 ~0.5s 内恢复 `WSearch`、辅助进程退出、账本清除；中文/英文 OSD 截图无溢出；开启/关闭资源占用对照见下方专项实测 |
| 发布者/版本资源 | exe 嵌入 `VS_VERSIONINFO`：`CompanyName=wangyunfei`、`FileVersion=ProductVersion=1.9.4`；文件属性与任务管理器/Argus 启动项显示发布者 `wangyunfei`，控制面板发布者来自安装包 `AppPublisher=wangyunfei` |

### 后台服务压制开启 / 关闭对照实测（v1.9.1 安装版，本机 Windows 11）

测试环境：本机 2560×1440 @150%，前台运行游戏（QQ 飞车 2.0）作为背景负载；通过开关同一提权辅助进程链路采样，每状态连续采样 8 次（1 次/秒）取均值：

| 指标 | 关闭压制（WSearch 正常运行） | 开启压制（暂停 WSearch） | 关闭后恢复 |
| --- | --- | --- | --- |
| WSearch 服务状态 | Running × 8 | Stopped × 8 | Running × 4 |
| `SearchIndexer.exe` 进程 | 存在 × 8 | 不存在 × 8 | 存在 × 4 |
| SearchIndexer 工作集均值 | 26.3 MB | 0 MB | 27.6 MB |
| SearchIndexer 私有内存均值 | 13.0 MB | 0 MB | 13.6 MB |
| SearchIndexer 句柄数均值 | 836 | 0 | 840 |
| SearchIndexer CPU / 磁盘 IO（空闲采样） | 0% / 0 MB/s | 0% / 0 MB/s | 1.25% / 0 MB/s（重启后索引校验补偿） |
| 系统可用物理内存均值 | 25,170 MB | 25,011 MB | 25,115 MB |

结论：

- **有区别**：开启后 `WSearch` 停止，其宿主进程 `SearchIndexer.exe` 完全退出，直接释放约 26–30 MB 工作集、约 13 MB 私有内存、约 840 个句柄和 9 个线程；关闭后服务与进程自动恢复。
- **本机可测到的候选服务只有 WSearch**：`WMPNetworkSvc` 已禁用、`MapsBroker` / `RetailDemo` 本来已停止、`DiagTrack` 停留在 StartPending，因此其余 4 个候选服务没有可观测的状态变化；其他机器上正在运行的 `DiagTrack` 等服务同样会被暂停。
- **空闲 CPU / 磁盘 IO 没有可测收益**：SearchIndexer 空闲时 CPU 与磁盘 IO 本来就是 0，两种状态无差异；系统可用物理内存受前台游戏波动影响大于释放的 ~26 MB，不能据此下总体内存收益结论。
- **适用场景与局限**：收益主要来自停止后台服务进程常驻占用的内存/句柄，以及避免这些服务被系统定时唤醒时争抢 CPU/磁盘（空闲场景无法量化；本机未测游戏帧率 / 1% Low 变化）。关闭压制重新启动 WSearch 后索引器有一次约 1% CPU 的启动校验开销。该开关不是「提升空闲性能」的手段，而是释放内存/句柄并阻止这些后台服务继续活动。

## 🔨 源码编译

环境：Rust 工具链 `x86_64-pc-windows-gnu`（无需 Visual Studio / Windows SDK）。

```bash
build.bat
# 等价于：
subst X: "项目目录"
cd /d X:\
cargo build --release --target x86_64-pc-windows-gnu
subst X: /d
```

> GNU 工具链的 `ld`/`dlltool` 无法处理中文路径，`build.bat` 会自动用 `subst X:` 映射一个 ASCII 盘符来编译。`build.bat` 同时设置 `RUSTFLAGS=-C link-self-contained=yes`，避免 Rust 1.101+ 的 windows-gnu 误链宿主机 UCRT（`api-ms-win-crt-private`）导致启动报并行配置错误。

产物：`target\x86_64-pc-windows-gnu\release\LiteOSD.exe`

> 📚 新开发者请先读 **[docs/DEVELOPMENT.md](docs/DEVELOPMENT.md)**：环境搭建、IDE 配置（VS Code + rust-analyzer / RustRover）、代码导读、扩展指南、手动验收清单与发版流程。
>
> 🤖 AI 代理 / 贡献者修改代码或发版前必读 **[AGENTS.md](AGENTS.md)**：硬性约束、协议要点、测试还原要求、强制版本与双远端发布流程及收尾自检清单。

打包安装程序（需要 Inno Setup 7 的 `ISCC.exe`）：

```bash
iscc installer\LiteOSD.iss
# 输出 dist\LiteOSD-Setup-<版本>.exe
```

## 📅 版本里程碑

| 版本 | 日期 | 内容 |
| --- | --- | --- |
| v1.0.0 | 2026-12-18 | Caps Lock / Num Lock OSD + 托盘 + 开机自启 + 安装包 |
| v1.1.0 | 2026-12-18 | 神舟性能模式（办公/游戏/狂暴）+ `Ctrl+Alt+Q` + 外部变化 OSD |
| v1.2.0 | 2026-12-18 | 记住上次模式，启动自动恢复（应对重启后 EC 回落默认值）|
| v1.3.0 | 2026-12-18 | 独显直连（UEFI SaSetup）+ 超频模式（NVAPI）+ 联想性能模式（WMI）+ 平台自动识别 |
| v1.3.1 | 2026-12-18 | 托盘菜单拆分为「神舟电脑性能模式」「联想电脑性能模式」两个独立顶级子菜单 |
| v1.4.0 | 2026-12-18 | 神舟极客模式（狂暴 + 风扇全速 + 超频）+ 联想极客模式（SmartFanMode 4）|
| v1.4.1 | 2026-12-19 | 神舟狂暴 / 极客模式取消电源适配器门控 |
| v1.5.0 | 2026-12-19 | 托盘菜单新增「关于 LiteOSD vX.Y.Z」版本查看（点击弹版本 OSD）+ 新增开发手册 `docs/DEVELOPMENT.md` |
| v1.6.0 | 2026-12-19 | 联动 Windows 电源模式：狂暴 / 极客 / 联想性能 / 极客 → 最佳性能，办公 / 安静 → 平衡 |
| v1.7.0 | 2026-12-19 | 中英文切换：菜单「显示语言」子菜单，菜单 / OSD / 托盘提示双语并持久化 |
| v1.8.0 | 2026-12-19 | 输入法中英文状态 OSD：切中/英时蓝色「中」/ 灰色「英」提示（Shift 单按、Ctrl+Space、Win+Space、IME WinEvent）|
| v1.8.1 | 2026-12-19 | 显示语言默认跟随系统语言（中文系统→中文，其他语言→English），保留用户手动选择覆盖 |
| v1.8.2 | 2026-12-19 | 修复输入法中英文 OSD 偶发需按两次 Shift 才显示（基准采样 + 560ms 采样窗口 + 缓存静默校准）|
| v1.8.3 | 2026-12-19 | 修复 OSD 被最大化窗口遮挡：每次显示显式 `SetWindowPos(HWND_TOPMOST)` 重新进入置顶带 |
| v1.8.4 | 2026-12-19 | 新增 `AGENTS.md` 开发规范与自检清单（硬性约束、协议要点、验收/还原、强制双远端发布流程）|
| v1.8.5 | 2026-12-19 | 发布者改为 `wangyunfei`；exe 嵌入 `VS_VERSIONINFO`（公司名/描述/版本），修复任务管理器启动项发布者空白 |
| v1.9.0 | 2026-12-20 | 新增「后台服务压制」手动开关：提权辅助进程暂停/恢复 `WSearch` 等 5 个可牺牲系统服务，账本落盘，关闭/退出/主进程异常退出自动恢复 |
| v1.9.1 | 2026-12-20 | 加固后台服务压制恢复：账本丢失/损坏时回退到辅助进程内存中的服务列表；开机标识改用系统启动时间，避免时钟校准误判 |
| v1.9.2 | 2026-12-20 | 补充「后台服务压制开启 / 关闭对照实测」报告到 README |
| v1.9.3 | 2026-12-26 | 修复联想性能模式菜单在部分联想机型上置灰：WMI `GetMethod` 改用类对象、兼容无入参方法空签名与 `VT_BOOL`，并增加启动重试与打开菜单时懒识别 |
| v1.9.4 | 2026-12-28 | 联想 ThinkBook / IdeaPad 等机型新增 ITS 调度服务后端（`LenovoProcessManagement` 寄存器读取 + `--elev-its` 提权服务控制码 163/164/165/172，菜单 安静/智能/性能/极客，原生 Windows 电源模式联动），修复 21SH 等机型联想子菜单置灰；`build.bat` 固定 self-contained 链接 |

## 🌐 仓库

- GitHub：[https://github.com/Robot1937/LiteOSD](https://github.com/Robot1937/LiteOSD)
- Gitee：[https://gitee.com/robot1937/LiteOSD](https://gitee.com/robot1937/LiteOSD)

## 📄 开源协议

[MIT](LICENSE) © LiteOSD contributors

## 🙏 致谢

- 联想性能模式的 WMI 接口用法参考了开源项目 [Lenovo Legion Toolkit](https://github.com/LenovoLegionToolkit-Team/LenovoLegionToolkit) 的实现
- `installer/ChineseSimplified.isl` 为 Inno Setup 社区中文语言文件（来自 kira-96/Inno-Setup-Chinese-Simplified-Translation）
- 协议细节来自对 Control Center（`Control Center.exe` / `SysInfo.dll`）与本机 EC / UEFI / NVAPI 的黑盒验证

---
**Maintainer**: Robot
**Last Updated**: 2026-12-20
