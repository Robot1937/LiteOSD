# 轻量 OSD（LiteOSD）

Windows 托盘小工具，纯 Win32 API + GDI+ 实现，零第三方依赖，单个 exe 约 600 KB：

1. **锁定键 OSD**：按 Caps Lock / Num Lock 时在屏幕底部居中弹出圆角半透明提示，替代神舟自带 ControlCenterOSD 的慢速提示（自带 OSD 走 EC/MCU 通信，延迟 2–3 秒）。
2. **性能模式调度**：类似 Lenovo Legion Toolkit 的电源模式切换，**自动识别平台**，同一份 exe / 安装包在神舟和联想笔记本上都能用：
   - 神舟电脑（EC 端口驱动）：办公 / 游戏 / 狂暴，另含 **独显直连** 与 **超频模式** 开关
   - 联想电脑（WMI `LENOVO_GAMEZONE_DATA`）：安静 / 均衡 / 性能

## 平台与功能

### 神舟电脑（检测到 `\\.\ReadAndWritePort` 时）

对应神舟 Control Center 的「系统模式」与系统设置：

| 项目 | 值 | OSD / 说明 |
| --- | --- | --- |
| 办公模式 | EC 1 | 蓝色「办」/ 安静省电 |
| 游戏模式 | EC 2 | 橙色「游」/ 均衡性能 |
| 狂暴模式 | EC 3 | 红色「狂」/ 满血性能；不受电源状态限制（v1.4.1 起，电池下也会尝试写入，是否被 EC 固件接受以回读校验为准） |
| 独显直连 | UEFI 变量 `SaSetup` `[0xB1]=1` | 切换后**重启生效**；关闭即混合输出（`[0xB1]=0`） |
| 超频模式 | NVAPI Pstates20：核心 +100MHz、显存 +400MHz | 类似 CC 的「超频模式」开关 |
| 极客模式 | 狂暴 + 风扇全速 + 超频 | 紫色「极」/ 全速释放；一键极致性能释放，同样不受电源状态限制 |

- **性能模式**：常驻；每 2 秒读一次 EC，外部变化（硬件按键 / Control Center）也会弹 OSD；记住上次选择，启动时若与当前不同自动切回。
- **独显直连**：写入 UEFI 变量（GUID `{72C5E28C-7783-43A1-8767-FAD73FCCAFA4}`，变量名 `SaSetup`，字节 `[0xB1]` 1=独显直连 0=混合，`[0xB7]` 清 0），**需要管理员权限**——程序通过 UAC 弹窗（若系统关闭了 UAC 提示则静默）以管理员身份重新启动自身执行写入；写入后 OSD 提示「需重启」，不会自动重启电脑。未提权时状态用显示适配器推断（只有 NVIDIA 驱动显示 = 独显直连，出现 Intel/AMD 核显 = 混合）。
- **超频模式**：加载 `nvapi64.dll`，`GetPstates20` 读状态（无需管理员），`SetPstates20` 写入（需要管理员，同样走提权辅助进程）。重启后偏移会丢失：若上次为开启，程序启动时会静默尝试提权自动恢复。
- **极客模式**：参考 LLT 极客（GodMode）思路做的「全都要」组合键——一键同时打开 EC 狂暴模式 + EC 风扇全速（命令 14/15，状态查询 16）+ NVIDIA 超频。不做电源适配器门控（电池下也能开启；若 EC 固件拒绝狂暴写入，回读校验不过会提示切换失败并回滚）。勾选状态 = 当前是否「狂暴 + 风扇全速 + 超频」三者同时成立（被外部改动也会实时反映）。关闭极客 = 风扇恢复正常 + 关闭超频（性能档位保持狂暴）；切到办公/游戏或手动关闭超频时，也会顺带把风扇全速关掉。重启后与性能模式/超频一样会自动恢复整套极客配置（`LastFanFull`）。

### 联想电脑（未检测到神舟 EC 且 WMI 存在 `LENOVO_GAMEZONE_DATA` 时）

与 Lenovo Legion Toolkit 相同的 WMI 接口（`root\WMI`）：

| 模式 | SmartFanMode 值 | OSD |
| --- | --- | --- |
| 安静模式 | 1 | 蓝色「静」/ 低噪省电 |
| 均衡模式 | 2 | 橙色「衡」/ 智能均衡 |
| 性能模式 | 3 | 红色「性」/ 满血释放；电池供电时不可选（与 LLT 一致） |
| 极客模式 | 4 | 紫色「极」/ 自定义释放；即 LLT 的 GodMode（自定义模式）槽位，电池供电时不可选（与 LLT 一致） |

- 支持 `GetSmartFanMode` / `SetSmartFanMode(Data)` / `IsSupportSmartFan`，并包含 LLT 的安静→性能过渡规避（先切均衡等 500ms 再切性能）。
- 说明：LLT 的极客（GodMode）在切到模式 4 之后还会额外写入自定义风扇曲线与 CPU/GPU 功耗参数（依赖机型能力数据），本程序只做 EC 模式切换——极客模式的风扇/功耗行为沿用 EC 中现有的自定义配置（默认值或此前由 LLT 写入的配置）。
- 外部变化由 2 秒轮询同步并弹 OSD；记住上次选择并在启动时恢复。
- 未做 LLT 的 Windows 电源计划 / 电源模式联动，仅切换硬件模式。

### 托盘菜单布局

右键托盘图标会直接看到两个互相独立的顶级子菜单：

- **神舟电脑性能模式**：办公 / 游戏 / 狂暴 + 独显直连 + 超频模式 + 极客模式（当前机器不支持神舟硬件时置灰）
- **联想电脑性能模式**：安静 / 均衡 / 性能 / 极客模式（当前机器不支持联想硬件时置灰）

Ctrl+Alt+Q 循环切换作用于当前检测到的平台。

## 交互

- 托盘右键 →「神舟电脑性能模式」/「联想电脑性能模式」两个独立子菜单（当前模式带勾选）；或全局热键 **Ctrl+Alt+Q** 循环切换（神舟：办公→游戏→狂暴→办公；联想：安静→均衡→性能→安静，未接电源跳过性能）。
- 左键单击托盘图标：预览当前 Caps Lock 状态。
- 菜单含「开机自启」（勾选即当前状态）与「退出」；单实例运行。
- 托盘图标为蓝底白色 A。Win11 默认折叠在任务栏 `^` 溢出面板里，可拖到任务栏常显。

## 资源占用（实测 2560×1440 @150%，神舟平台）

| 项目 | 数值 |
| --- | --- |
| 空闲 CPU | 0 ms / 6 s（模式轮询只是 2 秒一次带休眠的 EC 读） |
| 私有内存 | 约 4–5 MB（包含已加载的 nvapi64 等系统库） |
| 工作集 | 空闲 < 0.5 MB（启动后、每次 OSD 隐藏、每次菜单关闭后自动 `SetProcessWorkingSetSize` 裁剪） |
| exe 体积 | 约 600 KB（opt-level=z + LTO + strip + panic=abort） |

> 注：打开托盘菜单时不能让它激活输入法（实测置前台会让搜狗 IME 向本进程注入约 35 MB 的 DLL），程序启动时已对本进程禁用 IME/TSF，因此菜单弹出后内存不增长。

## 目录结构

```
src/
  main.rs       入口：平台识别、单实例、托盘菜单、热键、提权辅助模式、轮询、键盘钩子
  osd.rs        分层窗口 OSD：DIB 渲染、淡入淡出动画、Toast 样式
  ec.rs         神舟 EC 端口访问 + 性能模式读写
  dgpu.rs       神舟独显直连：UEFI SaSetup 变量读写 + 显示适配器状态推断
  nvapi.rs      神舟超频模式：NVAPI Get/SetPstates20
  wmi.rs        联想性能模式：极简 WMI COM 客户端（纯 FFI）
  gp.rs         GDI+ 扁平 API 运行时绑定（LoadLibrary + GetProcAddress）
  win.rs        手写最小 Win32 FFI（无 windows-sys 依赖）
  tray.rs       托盘图标
  autostart.rs  HKCU Run 开机自启读写
  settings.rs   HKCU\Software\LiteOSD 持久化（LastHaseeMode/LastLenovoMode/LastOc/LastFanFull）
build.rs        生成应用图标 assets/app.ico，并手写 COFF .rsrc 资源嵌入 exe
installer/      Inno Setup 脚本与中文语言文件
assets/app.ico  生成产物（安装包与 exe 共用）
dist/           安装包输出目录
```

## 编译

环境：Rust 工具链 `x86_64-pc-windows-gnu`（无需 Visual Studio / Windows SDK）。

```
build.bat
```

脚本会通过 `subst X:` 把项目目录映射成 ASCII 盘符再调用 cargo（GNU 工具链的 `ld`/`dlltool` 无法处理中文路径）。产物在 `target\x86_64-pc-windows-gnu\release\LiteOSD.exe`。注意：用 `subst` 虚拟盘里的 exe 运行时，UAC 提权进程看不到该盘符，独显直连/超频会提示需要权限——测试这些功能请用安装版或复制到真实路径。

## 打包安装程序

需要 Inno Setup 7（`ISCC.exe`）：

```
iscc installer\LiteOSD.iss
```

输出 `dist\LiteOSD-Setup-<版本>.exe`。安装选项含「开机自动启动」，卸载时会移除自启项并结束进程。

## 协议备忘

- **神舟 EC**（驱动 `ioportdrv` / `\\.\ReadAndWritePort`）：IOCTL `0x9C402004` 读端口、`0x9C402008` 写端口；序列 `Write(108,222)` → `Write(104,cmd)` → 读 `104`；cmd 17=查模式(1/2/3)，cmd 5=查供电(3=已接电源)，cmd=目标值=切模式；cmd 16=查风扇全速(1=开 2=关)，cmd 14=开风扇全速 / 15=关（各连发两次）；跨进程互斥体 `Global\IO_Mutex`。
- **神舟独显直连**：`GetFirmwareEnvironmentVariableW("SaSetup", "{72C5E28C-7783-43A1-8767-FAD73FCCAFA4}", buf, 3000)`（Unicode 版 lpGuid 是 GUID 字符串！），变量约 1400 字节，改 `[0xB1]`/`[0xB7]` 后 `SetFirmwareEnvironmentVariableW` 写回；需 `SeSystemEnvironmentPrivilege` + 管理员。
- **神舟超频**：NVAPI `nvapi_QueryInterface` 取 `NvAPI_Initialize(0x0150E828)`、`NvAPI_EnumPhysicalGPUs(0xE5AC921F)`、`NvAPI_GPU_GetPstates20(0x6FF81213)`、`NvAPI_GPU_SetPstates20(0x0F4DAE6B)`；结构 0x1cf8 字节，版本 0x31CF8，入参时钟域 `+0x1C`（0=核心 4=显存）与值 `+0x28`（kHz），出参核心偏移 `+0x28`、显存偏移 `+0x54`；写入需管理员。
- **联想**：`root\WMI` → 查询 `LENOVO_GAMEZONE_DATA` 实例 → `GetSmartFanMode` / `SetSmartFanMode(Data)` / `IsSupportSmartFan`。

## 实现要点

- **即时响应**：`WH_KEYBOARD_LL` 低级键盘钩子，回调里只做判断 + `PostMessage`，不阻塞系统输入。
- **零空闲开销**：OSD 是 `WS_EX_LAYERED | WS_EX_TRANSPARENT | WS_EX_TOPMOST | WS_EX_NOACTIVATE | WS_EX_TOOLWINDOW` 弹窗；内容渲染一次到 32 位预乘 DIB，动画帧只改 `UpdateLayeredWindow` 的 `SourceConstantAlpha` 和坐标，结束后隐藏窗口并 `KillTimer`。
- **框架无关**：不依赖任何 crate，`Cargo.lock` 里没有第三方包；WMI COM 也是手写 vtable 调用（索引对照 Wine 的 `wbemcli.idl` 核对）。

## 开源协议

[MIT](LICENSE) © LiteOSD contributors

## 致谢

- 联想性能模式的 WMI 接口用法参考了开源项目 [Lenovo Legion Toolkit](https://github.com/BartoszCichecki/LenovoLegionToolkit) 的实现。
- `installer/ChineseSimplified.isl` 为 Inno Setup 社区中文语言文件（来自 kira-96/Inno-Setup-Chinese-Simplified-Translation）。
