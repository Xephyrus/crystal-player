# Crystal Player

[![CI](https://github.com/Xephyrus/crystal-player/actions/workflows/ci.yml/badge.svg)](https://github.com/Xephyrus/crystal-player/actions/workflows/ci.yml)
[![Rust](https://img.shields.io/badge/Rust-stable-orange?logo=rust)](https://www.rust-lang.org/)
[![GPUI](https://img.shields.io/badge/UI-GPUI%200.3-4F8CFF)](https://gpui.rs/)
[![libmpv](https://img.shields.io/badge/engine-libmpv-brightgreen)](https://mpv.io/)
[![SQLite](https://img.shields.io/badge/db-SQLite-003B57?logo=sqlite&logoColor=white)](https://www.sqlite.org/)
[![License](https://img.shields.io/badge/license-MIT-blue.svg)](./Cargo.toml)

基于 **Rust + GPUI + libmpv** 的跨平台桌面音视频播放器（模块化单体架构）。

当前已完成 **Phase 3（播放控制、内存队列、倍速、真实封面）**、**Phase 4 / 4.1（媒体库、扫描、历史/续播、收藏、增量 prune）**、**Phase 5.1（音频闭环：打开文件、会话队列、拖动 seek、进度自动保存、简易 URL）** 与 **Phase 5.2（Windows 视频闭环：HWND `wid` 嵌入、异步媒体加载、Cancel Load）**；此外完成了 **UI 体验升级（简体中文 / English 双语、设置持久化、Lucide 图标、自定义标题栏、统一缩略图、加载动画）**。字幕/多音轨、均衡器、跨平台视频等仍待后续。默认构建使用 `MockEngine`（CI 无需 DLL）；启用 `--features mpv` 且本机有 libmpv 时，走工作线程中的 `MpvEngine`（默认 `vo=null`，检测到真实视频轨后才切到 `vo=gpu` + 子 HWND；媒体加载与视频目标绑定均为非阻塞 `begin_*` / `poll_*`；Windows x64 已通过真实 mpv 的音频、视频嵌入与 UI 冒烟验证，详见 [ADR-002](docs/decisions/ADR-002-VIDEO-RENDERING-STRATEGY.md)）。

## 下载与首次使用（v0.1.0，Windows x64）

> **平台支持：v0.1.0 仅提供 Windows 10/11 x64 发行包。** macOS / Linux 目前没有可用发行版，也不在本版本的发行范围内；源码中的非 Windows 接口不代表这些平台已经完成适配。

### 下载地址

前往 [GitHub Releases](https://github.com/Xephyrus/crystal-player/releases/latest) 下载：

```text
player-0.1.0-windows-x64.zip
```

当前是无安装器的免安装包：

1. 将 ZIP 解压到任意可写目录；
2. 保持 `CrystalPlayer.exe`、`libmpv-2.dll` 和 `resources/` 在同一目录结构内，不要只移动 exe；
3. 双击 `CrystalPlayer.exe` 启动。

首次启动会在 `%APPDATA%\crystal-player` 创建设置、媒体库数据库与封面缓存；卸载（删除程序目录）不会自动删除该数据目录。也可以把媒体文件拖入窗口，或使用命令行：

```powershell
CrystalPlayer.exe --open "F:\Media\clip.mp4" "F:\Music\song.mp3"
```

### 基本操作

- **打开媒体**：点击「打开文件」、把文件拖到窗口，或使用上面的 `--open`；媒体库页面可扫描文件夹。
- **播放控制**：`Space` 播放 / 暂停，`←` / `→` 后退 / 前进 10 秒，`↑` / `↓` 调整音量，`M` 静音，`S` 停止，`N` / `P` 下一曲 / 上一曲，`[` / `]` 切换倍速。
- **队列**：媒体加入后可在「播放列表」或播放器右侧切换音频 / 视频队列、重排、移除或下一项播放；非播放器页面底栏文件名在悬停时会以全宽 Tooltip 显示完整名称。
- **视频**：视频在「播放器」页按原始比例显示；`F` 进入全屏，`Esc` / `F` 退出全屏。视频页面右下角的相机按钮可将当前帧保存为自定义封面。
- **媒体库、历史与收藏**：媒体库支持搜索、排序、收藏；播放历史保留进度，下次打开可继续播放。
- **页面导航**：左侧栏切换页面，或使用 `Alt+1`…`Alt+7` 跳转 首页 / 播放器 / 媒体库 / 播放列表 / 历史 / 收藏 / 设置。
- **字幕 / 音轨**：播放器下方按钮可切换音轨、字幕轨或加载外部字幕。
- **界面语言与主题**：设置页可切换简体中文 / English、浅色 / 深色 / 跟随系统。

**v0.1.0 已知限制**：仅 Windows x64；无安装器、代码签名或自动更新；macOS / Linux 视频与发行包尚未支持。完整实现状态与边界见下方「当前阶段」与「已知限制」。

## 目标

- 本地音视频播放、多音轨 / 多字幕
- 播放列表、媒体库、历史与断点续播
- 现代化一致的桌面 UI
- Windows / macOS / Linux

## 技术栈

| 分类 | 技术 |
|------|------|
| 语言 | Rust (stable) |
| UI | GPUI 0.3 + gpui_platform |
| 播放引擎 | libmpv（feature `mpv`）/ MockEngine（默认） |
| 媒体探测 | FFmpeg（按需，后续） |
| 封面 / 缩略图 | sidecar + lofty 嵌入图 + ffmpeg 视频帧；Windows 无 ffmpeg 时回退 Shell 缩略图 |
| 数据库 | SQLite（rusqlite bundled，Phase 4） |
| 媒体库扫描 | 后台线程递归扫描 + lofty；size/mtime 增量跳过；不完整 walk 不 prune |
| 日志 | tracing |
| 错误 | thiserror |

## 仓库结构

```text
crystal-player/
├── crates/
│   ├── crystal-player-app/               # 进程入口；透传 feature mpv
│   ├── crystal-player-ui/                # GPUI 视图、主题、组件、Windows VideoHost
│   │   └── tests/video_runtime_smoke.rs  # 可选真实 mpv + HWND 视频嵌入冒烟测试
│   ├── crystal-player-application/       # 用例、命令、AppState
│   │   ├── tests/async_load_state_machine.rs # DeferredLoadEngine 异步加载状态机测试
│   │   └── tests/mpv_runtime_smoke.rs    # 可选真实 mpv 冒烟测试（默认跳过）
│   ├── crystal-player-domain/            # 领域模型（无 GPUI / 无引擎依赖）
│   ├── crystal-player-engine/            # MediaEngine + Mock + Mpv（feature）
│   ├── crystal-player-infrastructure/    # 封面解析、SQLite 媒体库/历史、后台扫描；build.rs 生成迁移嵌入表
│   └── crystal-player-common/            # 常量、demo 路径解析
├── migrations/                           # SQLite schema migrations（user_version）
│   ├── 0001_phase4_media_library.sql
│   ├── 0002_media_item_fingerprints.sql  # size/mtime 增量扫描指纹
│   ├── 0003_session_queue.sql            # 会话播放队列持久化
│   ├── 0004_session_queue_lane.sql       # 会话条目显式音频 / 视频 lane（旧行 NULL 回退扩展名）
│   └── 0005_thumbnail_custom.sql         # 用户自定义封面标记与旧封面迁移
├── docs/                                 # 规划与 ADR
├── resources/
│   ├── audio/                            # 可选本地 Sia-Unstoppable.mp3（不入库；Load Demo 直接流式播放托管 URL）
│   ├── demo/                             # sample.wav + cover.png（离线 / CI 回退）
│   ├── icons/app.ico                     # Windows 可执行文件图标
│   └── images/                           # logo.png / thumb-video.png / thumb-audio.png
└── scripts/
    ├── check.ps1                         # fmt / check / clippy / test；-MpvSmoke 无头冒烟；-UiSmoke 手动 GPU 冒烟
    ├── clean.ps1                         # 清理 target/
    ├── setup-mpv-windows.ps1             # 检查 libmpv DLL + MSVC import library
    ├── package-windows.cmd / .ps1        # Windows release staging 与 ZIP 打包
    ├── fetch-demo-audio.ps1              # 下载可选 demo MP3（不入库）
    ├── gen-demo-wav.ps1                  # 生成 demo WAV
    └── gen-demo-video.ps1                # 生成 demo MP4（需要 ffmpeg）
```

### 主要模块拆分

- **应用状态**：`state/app_state.rs` 负责核心协调；`app_state/commands.rs` 处理 `PlaybackCommand` 分发；`app_state/loading.rs` 承载 `PendingLoad` 状态机与完成/失败续作；`app_state/queue.rs` 负责音频 / 视频队列 lane、视图与连播；`app_state/session.rs` 负责双 lane 会话持久化 / 恢复；`app_state/library.rs` 负责媒体库缓存、扫描与打开动作。
- **UI Shell**：`shell/app_shell.rs` 负责输入/进度泵/动作；`app_shell/render.rs` 负责 GPUI 渲染（自定义标题栏、标题栏图标）；`app_shell/video.rs` 负责 Windows 视频 host 的绑定、显隐与失败回退；`i18n/` 提供中/英文案，`settings.rs` 持久化语言、外观与播放模式。
- **通用 UI**：`components/common/` 提供 `media_thumb`（列表缩略图/类型占位）、`loading_spinner`（旋转加载图标与视频加载 overlay）、`icon_button`；`components/icons/` 为内嵌 Lucide SVG 图标。
- **mpv 后端**：`mpv/worker.rs` 保留工作线程与事件循环；`mpv/worker/commands.rs` 处理 `EngineCommand`；`mpv/handle.rs` 通过 `poll_reply` 统一异步回复轮询。
- **测试组织**：`AppState` 单元测试按 `tests/{playback,open_paths,session}.rs` 分组；异步加载状态机测试为 `tests/async_load_state_machine.rs`；`library_io`、infrastructure 的仓储/扫描测试各自使用独立 `tests.rs`；真实 libmpv 无头测试通过 `scripts/check.ps1 -MpvSmoke` 运行，打开真实 GPU 视频面的 UI 嵌入冒烟需手动 `-UiSmoke`。

## 环境要求

1. Rust stable（与 `rust-toolchain.toml` 一致）
2. Windows：MSVC + Windows SDK
3. 构建产物默认在仓库 `target/`；勿把 `CARGO_TARGET_DIR` 指到无关目录
4. 脚本优先 **PowerShell 7（`pwsh`）**
5. 真实播放还需本机 **libmpv**：运行 DLL（`mpv-2.dll` 等）以及 MSVC 链接用的 import library（`mpv.lib` 等）

## 快速开始

默认（Mock）：

```powershell
cargo run -p crystal-player-app
```

拖放文件到任意窗口区域，或把文件作为启动参数传入（也是系统文件关联 / “打开方式”的入口）：

```powershell
cargo run -p crystal-player-app -- --open "F:\Media\clip.mp4" "F:\Music\song.flac"
```

位置参数中的文件会走与 `Open Files` 相同的 `OpenPaths` 校验 / 入队流程；以 `-` 开头的参数会被忽略，`--open` 后面的路径仍会被收集。文件类型关联注册留给安装包阶段（Phase 6）。

真实 libmpv（含 Windows 视频嵌入）：

```powershell
# 在当前 pwsh 会话里 dot-source，PATH / LIB 才会保留到后续命令
. .\scripts\setup-mpv-windows.ps1
cargo run -p crystal-player-app --features mpv
```

脚本会同时检查 DLL 与 MSVC import library，并把所在目录加入当前进程的 `PATH` / `LIB`。如果只拿到 DLL（例如只有 Scoop 的 `mpv` 包），`cargo build --features mpv` 会在链接阶段报 `LNK1181: mpv.lib`，需要补一个 libmpv dev 包中的 import library 或把它的目录加入 `LIB`。shinchiro 的 `mpv-dev` 包带 `libmpv.dll.a`（MinGW）但不含 MSVC `mpv.lib`，可从 DLL 导出生成，步骤见 [docs/MEDIA_ENGINE.md](docs/MEDIA_ENGINE.md#windows-libmpv-准备)。

真实 libmpv 运行冒烟验证（需要已准备 DLL + import library；普通测试不依赖 libmpv）：

```powershell
. .\scripts\setup-mpv-windows.ps1
$env:CRYSTAL_MPV_SMOKE = '1'
cargo test -p crystal-player-application --features crystal-player-engine/mpv --test mpv_runtime_smoke -- --nocapture
```

也可以一键先跑默认质量门，再跑真实 libmpv 的音频 / 视频轨无头冒烟：

```powershell
pwsh -File .\scripts\check.ps1 -MpvSmoke
```

应用层测试用临时生成的 4 秒 WAV / `cover.png` 走真实 `MpvEngine`，覆盖播放后位置推进、自然 EOF 到 `Ended`、`Ended` 后重播、`Stopped` 不被被动刷新覆盖、队列自动下一曲、侧载封面不误判为视频，以及真实 lavfi 视频轨检测。UI 层 `video_runtime_smoke` 在私有隐藏 / 离屏测试窗口下创建 `VideoHost` 子 HWND，验证异步 attach/poll、真实视频尺寸出现和 detach；它**不随 `-MpvSmoke` 自动运行**，需要显式 `pwsh -File .\scripts\check.ps1 -UiSmoke`。该测试会打开真实 GPU 视频面，在部分 Windows / 显卡驱动上曾导致 DWM 缩略图与任务栏合成异常（重启 Explorer 甚至不一定恢复）；请先保存工作，若异常先按 `Win+Ctrl+Shift+B` 重置显卡驱动，若任务栏恢复但仍有窗口抽影或其他 DWM 合成异常，再按 `Win+L` 锁定后解锁，最后才注销 / 重启。真实冒烟进程均有进程树超时保护；没有设置 `CRYSTAL_MPV_SMOKE=1` 时测试立即跳过。

> 真实 mpv 冒烟测试需要 DLL + import library，**不在 CI 中运行**；CI 只对 `mpv` feature 做不链接的 clippy 检查。

**Load Demo** 流式打开托管音频 `https://xephyrus.github.io/audio/Sia-Unstoppable.mp3`，加入音频队列并跳转 Player，封面使用本地品牌封面并在后台解析后更新；本地可选 MP3 与 `resources/demo/sample.wav` 仅用于本地扫描 / 离线 Open Files / 测试夹具，不再是 Load Demo 的加载路径。控制栏支持进度/音量轨点击与拖动、静音、±10s、上一曲 / 下一曲、倍速循环；Player / Playlist 可点选队列项、Clear Queue 或 Open Files。快捷键：`Space` 播放/暂停，`←`/`→` seek，`↑`/`↓` 音量，`M` 静音，`S` 停止，`N`/`P` 下一曲/上一曲，`[`/`]` 倍速，`A` 切换音轨，`V` 循环字幕（关闭 → 字幕 → 关闭），`F` 全屏，`Esc` 退出全屏；`Alt+1`…`Alt+7` 依次跳转 首页 / 播放器 / 媒体库 / 播放列表 / 历史 / 收藏 / 设置（从全屏跳到非 Player 页面会先退出全屏）。

## UI 体验

- **语言**：默认简体中文；Settings 可切换 English，所有导航、空状态、按钮、Tooltip、Badge、状态文案由 `crystal-player-ui::i18n` 或 `status_messages` 输出。设置持久化到 `%APPDATA%\crystal-player\settings.toml`；切换语言会清掉旧语言的临时状态消息，避免混排。
- **外观 / 播放模式**：Settings 提供浅色 / 深色 / 系统 / 默认外观图标按钮，以及自动 / 手动 / 随机三种连播策略；音频与视频各自保留独立内存队列，不会混播或混洗。除语言 / 外观 / 连播模式外，音量、静音、倍速、上次页面、非最大化窗口 bounds 与最大化状态在正常关闭窗口时写入 `settings.toml`；启动时按有效值恢复并 clamp 音量 / 倍速，失效或越界的窗口几何回退到居中默认大小。
- **双队列页签**：Playlist 标题旁提供「音频队列 (n) / 视频队列 (n)」页签，点击只切换当前查看的队列（`SelectQueueLane`），不加载媒体、不丢失另一队列；Next / Previous / Clear 与 Player 队列跟随活动页签。若当前查看的 lane 与正在播放媒体类型不同，EOF 自动连播会暂不跨 lane 触发，切回播放 lane 后再继续。
- **队列编辑**：Player / Playlist 的每个队列行提供「下一首播放 / 上移 / 下移 / 移除」图标按钮（`PlayQueueIndexNext` / `MoveQueueIndex` / `RemoveQueueIndex`），当前行或边界按钮自动禁用；Library / Favorites / History 行提供「添加到队列」与「下一首播放」（`QueueLibraryItem` / `QueueHistoryItem`），操作后状态栏显示本地化反馈，队列修改立即写入会话快照。
- **Library 工具栏**：点击搜索框后进入搜索模式（输入标题 / 艺术家 / 专辑，Enter 确认，Esc 清除）；「全部 / 收藏」筛选与「默认 / 标题 A→Z / 标题 Z→A / 时长短→长 / 时长长→短」循环排序按钮。筛选后标题显示 `(可见/总数)`，无匹配时显示专用空状态；搜索模式通过 `CrystalPlayerSearch` key context 隔离播放快捷键，避免输入字母触发静音 / 切歌等全局动作。
- **错误文案本地化**：`status_messages::user_error` 把 `PlaybackCommandError`（无媒体、队列越界、引擎初始化 / 加载 / 播放 / 状态 / 音量 / 速度、媒体库不可用 / 存储 / NotFound、URL 校验、扫描前置校验与设置保存错误）映射为当前语言的主提示；已知校验详情完整翻译，非常规底层诊断作为原文后缀保留用于排障。目录选择失败、引擎启动提示、运行时引擎错误、流媒体失败与 Open Files 跳过详情也走同一映射。
- **拖放 / 命令行**：窗口根元素接受操作系统文件拖放（`ExternalPaths` → `open_dropped_files` → `OpenPaths`）；启动时收集位置参数并经 `open_startup_paths` 走同一校验入队流程，为文件关联 / “打开方式”提供入口。单实例转发与安装包注册的文件关联仍在后续阶段。
- **音轨与字幕**：Player 舞台下方显示真实后端轨道按钮（`player-audio-track` / `player-subtitle-track`），音轨按钮循环切换；字幕按钮循环「关闭 → 各字幕 → 关闭」；`player-add-subtitle` 打开系统文件选择器，经 mpv `sub-add` 加载外部字幕并自动选中。`MediaEngine::tracks` 返回音轨 / 字幕列表（id、类型、标题、语言、编码、是否选中、是否外部），MPV 通过 `track-list/N/*` 读取。
- **数据与诊断**：Settings 新增「数据与诊断」卡片，显示应用版本、数据目录、媒体库数据库路径；「复制诊断信息」写入剪贴板并显示本地化提示，「打开数据目录」调用系统文件管理器 reveal。Windows 打包直接双击 `scripts/package-windows.cmd`（或 `scripts/package-windows.ps1`）即可：自动检测 libmpv、清理并 staging `dist/windows-x64`、生成 `version.json` / SHA256 / `player-<version>-windows-x64.zip`；说明见 [docs/PACKAGING.md](docs/PACKAGING.md)。
- **容器分类以引擎为准**：未列出的容器扩展名在入队时先按音频处理；一旦引擎实际识别出视频轨，加载成功后该行从音频 lane 移到视频 lane 并选中（不重复），列表 Badge 也更新为视频。会话快照显式保存 lane，避免重启后被扩展名重新误分类。
- **设置保存反馈**：语言 / 外观 / 连播模式在内存中先应用；若写入 `settings.toml` 失败，控制栏状态区会显示当前语言的本地化错误并提示重启后可能丢失，而不是只写日志。
- **标题栏**：自绘透明标题栏含品牌「水晶播放器」与最小化 / 最大化·还原 / 关闭按钮；使用标准 Lucide `Minus` / `Square` / `Copy` / `X` 图标（46px 命中区）。关闭按钮通常与其他标题栏按钮一致，仅 hover 时变红；最大化 / 恢复通过 Win32 `IsZoomed` + `ShowWindowAsync(SW_MAXIMIZE / SW_RESTORE)` 实现闭环并同步图标与提示。
- **图标与操作**：播放、队列、收藏、窗口控制均使用内嵌 Lucide SVG；收藏为 star / star-filled / star-off；操作按钮有 Tooltip / Hover / Active 状态。
- **品牌字标**：仅侧栏的「水晶播放器」使用逐字插值的冰蓝（`#D8F4FF`）→ 深石板灰（`#526273`）渐变文本（GPUI HighlightStyle runs，无大图 / 无蓝色下划线）；浅色主题使用更深的冰蓝→深石板灰范围保证对比度。标题栏字标保持普通 `text_secondary()` 文本。
- **错误 Toast**：状态 / 错误从底部状态文字升级为右上角 Toast 栈（`toast-host`）。错误为红色边框 + `CircleAlert`，普通消息为 accent + `Info`；重复消息合并为 `×N`，最多显示 3 条，较早消息折叠计数 `TOAST_MORE`，可单条关闭或全部关闭。AppState 新增 `status_is_error` 标记，dispatch / pending load / auto-advance / scan / engine runtime 错误均正确分类；Toast 不参与页面布局，不遮住底部控制条。
- **缺失文件同步**：`MediaLibrary::remove_media_by_path` + `LibraryIoJob::RemoveMediaByPath` 支持删除失效库行；播放 / 恢复库或历史条目、以及在资源管理器 reveal 前检查本地文件，缺失时从 library_cache / history_cache / resume 同步清理并写回 SQLite，返回本地化 `MissingFile` 错误。Library / Favorites 行新增 `library-reveal-{id}`（Lucide FolderOpen）「在文件资源管理器中显示」按钮，用于验证路径并定位文件。
- **视频当前画面设为封面**：新增 `PlaybackCommand::CaptureFrameAsCover`、`MediaEngine::save_video_frame`（libmpv `screenshot-to-file <path> video`）、`prepare_video_capture_cover_path`（PNG 缓存）与 `LibraryIoJob::SetThumbnail`；Player 传输条新增 `player-capture-cover` 相机按钮，保存后同步当前播放项 / 队列 / Library / History 缩略图并写回数据库。
- **Seek 稳定性**：libmpv 初始化启用 `hr-seek=yes`、`hr-seek-framedrop=yes`，Seek 使用 `seek <seconds> absolute+exact`（由 libmpv flush 解码器并落到精确帧；framedrop 丢弃目标前的中间帧，避免画进 HWND 闪抖）。GPUI 无 RenderImage 路径，视频帧由 libmpv GPU surface 管理。
- **占位图**：`thumb-video.png` / `thumb-audio.png` 由 logo.png / sound.png 裁透明边、缩放至 256×256 的优化 RGBA PNG（约 22KB / 20KB，四角 alpha=0），替换视频 Clapperboard 图标与大尺寸 sound.png 列表占位；音画无封面时都显示对应 PNG 占位，保持透明背景不被压黑。
- **Idle Player**：没有当前媒体时 Player 舞台居中显示 200px 的 `thumb-video.png`（三角水晶 LOGO，来源 logo.png）而非音频封面 / 文字占位。
- **队列缩略图 Tooltip**：播放器 / 播放列表队列的**缩略图/标题区域** hover 时，在缩略图**右侧**（对齐标题列，`queue-title-tip-{index}`）显示文件名；提示放在标题区域内部并限制宽度与 56px 高度，最多 3 行、每行最多 11 个字符，超出部分加 `…`，不会覆盖右侧四个操作按钮，也不会伸进视频舞台。缩略图与标题保留 `aria_label`（完整文件名）。
- **审查修复批次**：mpv 加载失败的 preflight 路径会先 `clear_media`，避免旧音频继续播放而 UI 变 Idle；沉浸条的 scrub 改由窗口级鼠标监听驱动，不再因 `occlude()` 丢 mouse_move/mouse_up；延迟流续播保存不可变 `(source, target)`，pending 期间跳过自动保存/暂停写进度，`Stop` 取消 pending；AutoAdvance / Next / Prev 先验证目标条目再切队列 lane；全屏 Toast 只按实测 Toast 栈矩形在右上角挖孔（不再整宽 140px 黑带）；错误 Toast 不再 3 秒自动消失，普通信息 Toast 保留 3 秒自动过期；`NullMediaScanner.inventory_complete=false` 且测试/生产都显式注入端口；队列 `is_current` 明确为“有引擎媒体时按源匹配，无媒体时为选中的队列行”；搜索反向选区滚动、清除按钮键盘焦点、轨道按钮收缩省略与缩略图索引缓存一并修正。
- **最新三项修复**：非 Player 页底部播放条文件名改为单行 `truncate()` 省略；数据库迁移 `0005_thumbnail_custom.sql` 增加 `thumbnail_custom` 标志并把旧的 `*.capture.png` 标记为用户封面，自动 `update_thumbnail_path` 不再覆盖自定义封面、扫描/时长回填的 `upsert_scanned_media` 保留自定义缩略图，截图封面改用 `set_user_thumbnail_path` 写入；启动时 `recover_captured_video_covers` 若发现 `<hash>.capture.png` 仍存在，会把被旧版本重置的封面自动恢复为用户封面；Player 顶部标题不再提供 Tooltip（避免与视频 HWND / 舞台绘制叠加）；非 Player 页底部播放条文件名保持单行省略，悬停使用全宽单行 Tooltip 展示完整文件名，不限制宽度、不换行。
- **视频时长探测**：扫描视频时新增 `probe_video_duration`（`probe_video_file` 写入真实的 `duration`）：Windows 优先通过 Shell `IShellItem2::GetUInt64(PKEY_Media_Duration)` 读取 `System.Media.Duration`（支持 AVI/MP4 等，无需 ffmpeg），非 Windows 或无 Shell 属性时回退解析 `ffmpeg -i` 的 `Duration:`；启动时对 `duration IS NULL` 的既有视频行执行一次慢速 upsert 回填。EFSC-1004.avi 等旧库条目会在下次启动后更新时长，无需重新扫描。
- **手动移除媒体库条目**：`PlaybackCommand::RemoveLibraryItem(id)` 只从 `media_items` / library cache / favorites 中注销条目并写回 SQLite，**不删除磁盘文件、保留历史记录**；Library / Favorites 行新增 `library-remove-{id}`（Lucide Trash2）按钮，提示「从媒体库移除（不会删除文件）」，完成后 Toast 告知「原文件仍然保留」。
- **循环播放模式**：`PlaybackAdvanceMode::Loop`（设置页第四个「循环播放」按钮，持久化 `loop`）。队列末尾自动回到第一项继续播放（由 `PendingLoadAction::AutoAdvance { wrap: true }` 在加载成功后 `select(0)`）；单条目队列即单曲循环，播放中段仍按顺序前进。
- **中文输入 / 光标 / 搜索框样式**：Library 搜索输入从 `key_char` 手写拼接切换为 GPUI `EntityInputHandler` + `ElementInputHandler`。在 Search 输入框绘制时调用 `window.handle_input(...)`，中文 IME 组字 / 提交经 `replace_and_mark_text_in_range` / `replace_text_in_range` 写入 `library_query`；canvas 自绘选区、下划组字、插入光标，支持 Backspace / Delete / 方向键 / Home / End / Shift 选区 / Ctrl+A/C/X/V。普通 keydown 不再插入 `key_char`，避免与 WM_CHAR 重复。**光标以 530ms 显示 / 530ms 隐藏周期闪动**（独立 timer 任务，仅在搜索激活时运行；输入、移动或选区变化会把相位重置为可见），有选区时隐藏光标。搜索框按 HTML input 的焦点语义实现：固定 36px 高、卡片表面随焦点切换（聚焦时 `bg_card` + accent 边框）、16px 搜索图标、24px 内联清除按钮（无内容时隐藏）；placeholder 与输入统一 `FONT_CAPTION` 12px、固定 18px 行盒并垂直居中，不再被 placeholder 撑开。失焦（点击外部、切换焦点、Enter/Escape）后自动退出编辑态并恢复普通背景 / 边框 / 静态文本，但保留已输入的值与筛选结果；重新聚焦才显示 accent 边框和闪动光标。
- **标题栏字标恢复普通样式**：侧栏保留品牌渐变，标题栏的「水晶播放器」恢复 `theme.text_secondary()` 普通文本（无渐变）。
- **浅色模式优化**：`Theme` 提供 `is_light()` / `on_accent()`；新增 `LIGHT_ACCENT = #2E6BD6`（白字选中态对比更清晰），加深 `LIGHT_TEXT_PRIMARY/SECONDARY/MUTED`、`LIGHT_BORDER`，微调 `LIGHT_BG_PRIMARY/SECONDARY/TERTIARY`；`icon_button_themed` 在 accent 背景自动使用白色前景，settings 选中按钮 / library filter 选中 chip / 收藏 hover 同样改用 on-accent；浅色侧栏字标使用可读的深冰蓝→深石板灰范围（`#2E7F9A` → `#334A5C`）。
- **长列表**：Library / Favorites / History / Player·Playlist 队列已切换为 GPUI `uniform_list` 虚拟化，只渲染可视范围并固定行高滚动；每个 Item 为全宽卡片（Library 80px / History·Queue 68px 含 8px 间距），操作按钮与文本倍速按钮（`1.00x`）统一 32px 高度，行内收藏 / 入队 / 下一首 / 删除图标尺寸一致；Queue（播放器 / 播放列表共用队列组件）标题可收缩并省略，视频 / 音频 Tag 不再与操作按钮重叠；Library / History / Favorites 保持原标题与 Tag 紧邻布局。Home 最近播放（最多 8 条）与 Settings 仍使用 `flex_1 + min_h(0) + overflow_y_scroll`。整体避免窗口缩小时内容被裁掉；大库滚动不再每帧构建全部行。
- **视频舞台交互**：窗口模式的传输条在视频下方，全屏按钮位于音量区之后；沉浸全屏默认隐藏传输条且**不占布局高度**（因此不会留下常驻黑带），视频铺满窗口。指针进入屏幕底部 100px 热区时显示绝对定位的底部传输条，并仅在此时临时给 native HWND 底部切出同高区域，让 GPUI 控制条覆盖视频；离开热区立即撤销 cutout 并隐藏。沉浸传输条是固定 100px 高的底部浮层容器（overflow_hidden + occlude）：内部控制条由可中断 spring 驱动 translate_y（进入 k=320/c=32、退出 k=380/c=36，真实 dt clamp 1/30s + 4 子步）从下方抬起/收回，内容透明度按 spring 值分段映射（content_opacity=clamp((x-0.12)/0.68)）；bar translate_y = 100px*(1-progress)，native bottom cutout 高度 = 100px*progress 使用同一 spring 值，因此揭示区域与控制条同帧展开 / 收起，不会先出现黑底或滞后消失；浮层 occlude 阻止全屏倍速等按钮点击穿透到舞台 toggle（修复全屏下误触暂停/播放）；倍速文字使用 FONT_CAPTION，高度仍为 32px 与图标控件齐平；全屏期间 progress pump 保持活动，暂停状态也会轮询底部热区。全屏 / 退出按钮在传输条最右侧（Lucide `Maximize` / `Minimize2`），`Esc` 全局退出，`F` 仍可用。全屏 / 最大化布局收敛期间隐藏 native 画面并显示 `loading_overlay`；native HWND / mpv 子窗口使用 `WS_EX_TRANSPARENT` + `WM_NCHITTEST` + `SWP_FRAMECHANGED`，保留点击视频区域播放 / 暂停。
- **无障碍标签与键盘激活**：统一 `icon_button` 使用 Tooltip 文本作为 `aria_label`；队列行操作、Library/Favorites 行可选择区域也带 aria_label（标题）。Settings 外观图标按钮同样带 aria_label。主要按钮（icon_button、Settings 选项 / 外观 / 诊断按钮、Player 轨道按钮、Library 筛选 / 扫描 / 行播放、队列行与操作按钮、Home / Playlist 按钮）已加 `.focusable().tab_stop(true).focus_visible(accent border)`；GPUI 对聚焦点击元素自动合成键盘 Enter / Space 点击。仍有个别次要控件未逐一审查。
- **缩略图**：列表、队列、历史和首页最近播放共用 `media_thumb`；优先 sidecar / 嵌入封面 / ffmpeg 视频帧，Windows 无 ffmpeg 时回退 Shell 缩略图（BMP 缓存）。启动时只在后台补缺视频缩略图，不重写音频元数据或时长；队列行会从库缓存补齐缩略图。缺失时显示音频默认 `sound.png` 或视频 / 流媒体类型图标。
- **加载态**：媒体加载与扫描状态使用旋转的 `LoaderCircle`；音频 / 视频加载期间控制栏显示「加载中…」与取消按钮，视频 stage 隐藏 HWND 并显示遮罩 spinner，避免被 libmpv 画面盖住。

## 媒体库与播放历史（Phase 4 / 4.1）

- **Library 页**：`Open Files`、`Scan Music Folder`、`Scan Demo`、`Choose Folder`（拒绝盘符根；扫描进行中不可再开 folder picker）。后台扫描识别音频（lofty 元数据）与常见视频容器（标题取文件 stem，解析 sidecar / 嵌入 / ffmpeg / Windows Shell 封面，时长未知）；状态含 imported / unchanged / skipped / pruned。扫描中显示实时阶段与计数（枚举已发现 N 个 / 正在扫描 processed/total + 进度条），并提供 `Cancel scan` 协作取消；取消后不会 upsert / prune 部分结果。
- **增量与清理（4.1）**：size/mtime 指纹跳过未变更文件；仅 `inventory_complete` 时 prune；路径规范化（`/`，Windows 小写）。
- **点击播放 / 收藏 / SQLite / 断点续播**：同 Phase 4（见 [ADR-003](docs/decisions/ADR-003-LOCAL-LIBRARY-PERSISTENCE.md)）。播放中约每 5 秒异步自动保存进度；暂停/停止/切歌入队后 brief 等待约 500ms 落库（非全量同步 barrier）。

## 音频闭环（Phase 5.1）

- **Open Files**：多选时只跳过明显非媒体的文档/图片/压缩包/源码等扩展名；其余候选（含未列出的音视频容器扩展名）交给引擎 `load` 校验，跳过失败项直到首个成功后入队；其余候选随队（播放时再由引擎校验）；后台仅对 lofty 可探测的音频路径 probe + upsert；会话队列异步持久化。
- **会话队列**：迁移 `0003_session_queue.sql` + `0004_session_queue_lane.sql`；重启恢复音频 / 视频两个 lane 的队列、当前索引与活动 lane（跳过已缺失的本地文件），**不自动播放**；新快照显式保存每条目的 lane，旧库行保持 `NULL` 并回退扩展名分类。
- **Open URL**：Library 页 Paste URL / Play Stream（仅 `http://` / `https://`，scheme 统一小写、空格编码为 `%20`、必须有主机名、拒绝控制字符）；粘贴的 URL 仅做静态预览，不提供键盘文本输入；入队播放，历史与会话以 URL 为 key；Player / History 显示轻量 Stream 标识与主机标题。未知时长的网络流不做自动续播。
- **拖动 scrub**：进度条与音量轨支持按住拖动；进度 seek 约 80ms 节流；在窗口外松开时用“按键仍按住时最后记录的位置”收尾并清除拖动状态，不会用之后的悬停位置。
- **双车道库 IO**：快速车道 `crystal-library-io` 串行处理进度 / 会话 / 列表缓存 / 会话恢复 / 收藏写入；慢速车道 `crystal-library-upsert` 独立负责 Open Files 的 probe + 封面 + upsert（生产环境双 WAL 连接）。暂停/停止/切歌进度入队后 brief 等待约 500ms；Playing 自动保存仍纯异步；只有 `Drop` 最终 flush 与启动缓存/会话加载走最长 10s barrier。续播位置读内存 `resume_positions`。收藏写未完成或仍有 dirty 时，缓存刷新不覆盖乐观星标。进度/收藏/upsert 完成后置 dirty，由 `playback_snapshot` 合并异步刷新；UI pump 在 `is_playing() || is_scanning || is_refreshing` 时运行。

质量检查（与 CI 一致；测试与 clippy 默认不链接 libmpv，另对 `mpv` feature 做一次不链接的 clippy check）：

```powershell
pwsh -File .\scripts\check.ps1
```

```powershell
pwsh -File .\scripts\clean.ps1
```

## 文档索引

| 文档 | 说明 |
|------|------|
| [AGENTS.md](AGENTS.md) | AI / 协作者最高规范 |
| [docs/MAIN.md](docs/MAIN.md) | 阶段路线图 |
| [docs/ARCHITECTURE.md](docs/ARCHITECTURE.md) | 分层与运行时 |
| [docs/UI_GUIDELINES.md](docs/UI_GUIDELINES.md) | UI / Token |
| [docs/MEDIA_ENGINE.md](docs/MEDIA_ENGINE.md) | 引擎与线程模型 |
| [docs/PACKAGING.md](docs/PACKAGING.md) | Windows 打包、升级与诊断 |
| [docs/decisions/](docs/decisions/) | ADR（含 ADR-002 视频策略、ADR-003 媒体库持久化） |

与 AGENTS 冲突时以 **AGENTS.md** 为准。

## CI

- **Format**（Ubuntu）：`cargo fmt --check`
- **Clippy & Test**（Windows）：缓存；不加 `--features mpv` 运行测试
- **Feature 编译检查**（Windows）：`cargo clippy --workspace --all-targets --locked --features crystal-player-app/mpv -- -D warnings`（只检查，不链接 DLL/libmpv）
- **Release**（`.github/workflows/release.yml`）：推送 `v*` 标签时运行 Windows x64 构建、打包并上传 `player-<version>-windows-x64.zip` 到对应 GitHub Release；工作流已预留多平台矩阵结构，目前只有 Windows 一个启用项。

## 当前阶段

- **v0.1.0**：首个公开 Windows x64 发行版；提供免安装 ZIP（EXE + libmpv + resources），此版本仅支持 Windows。
- Phase 1 / 1.1：骨架与 Mock 联调 — **已完成**
- Phase 2：libmpv feature、工作线程、音频优先、健壮性收口、ADR-002 — **已完成**
- Phase 3.1：控制栏进度/音量、Player 占位页、快捷键 — **已完成**
- Phase 3.2：内存播放队列、上一曲/下一曲、全屏 — **已完成**
- Phase 3.3：倍速控制、sidecar/嵌入封面 — **已完成**（视频面仍见 ADR-002）
- Phase 3 复检与加固：真实 mpv EOF/重播/状态机/队列/刷新修复与冒烟验证 — **已完成**
- Phase 4：SQLite 媒体库、音频扫描/元数据、播放历史与断点续播、收藏 — **已完成**
- Phase 4.1：增量重扫（size/mtime）、扫描根 prune、Choose Folder、路径规范化与盘符根拒绝 — **已完成**
- Phase 5.1：Open Files / 会话队列 / 拖动 scrub / 进度自动保存 / 简易 http(s) Stream / 双车道库 IO 与 Stream 轻量 UI — **已完成**
- Phase 5.1 复检与加固：History 同会话刷新、OpenPaths 回滚、拖动/封面/URL 修复、缓存竞态与可维护性重构 — **已完成**
- Phase 5.1 中低风险收口：OpenPaths 跳过不可播、URL/`load` 超时收紧、切歌 brief 落库、收藏乐观态保护、控制栏 Tooltip/Active — **已完成**（完整异步 `load` 已随后落地）
- Phase 5.2：Windows 视频闭环（HWND `wid` 嵌入、Open Files 视频与未列扩展名交给引擎、音视频切换、异步媒体加载、Cancel Load、控制栏 Loading 态）— **已完成**（视频需 Windows + `--features mpv`）
- UI 体验：简体中文 / English 双语、设置持久化、Lucide 图标、自定义标题栏、缩略图（Shell / ffmpeg / 嵌入 / sidecar）、加载动画与视频 stage 预览、库行 / 队列类型 Badge、双队列页签、长列表滚动、Active 反馈、`Alt+1`…`Alt+7` 页面导航 — **已完成**（Windows UI 已验证；macOS/Linux 仅编译路径）
- Phase 5 后续：字幕 / 多音轨、均衡器、截图、可视化；跨平台视频 / Render API；FFmpeg 元数据探测；完整 HLS 控制台 — **待做**
- Phase 6：Windows 打包脚本（目录 / zip / version manifest / SHA256）、手动升级与诊断面板 — **已提供最小可用流程**；正式安装器 / 代码签名 / 自动更新 / 下载页仍 **规划中**（见 MAIN）

## 已知限制

- 视频嵌入仅 **Windows + `--features mpv`**：Player 区域用子 HWND + libmpv `wid` 显示画面；纯音频仍用封面；详见 [ADR-002](docs/decisions/ADR-002-VIDEO-RENDERING-STRATEGY.md)。macOS/Linux 视频界面尚未实现。内嵌音轨 / 字幕切换与外部字幕加载已支持；字幕延迟 / 样式 / 渲染选项与高级音轨延迟尚未实现。
- 媒体库文件夹扫描识别常见音频容器（lofty 元数据）与常见视频扩展名（`.mp4` / `.mkv` / `.webm` 等，视频时长与编码元数据暂不探测，标题取文件 stem）；未列出的容器仍通过 Open Files 交给引擎验证。视频缩略图依赖 sidecar / ffmpeg（若 PATH / `FFMPEG_PATH` 可用）或 Windows Shell 缩略图提供器；无提供器时显示 clapperboard 占位。FFmpeg 媒体元数据探测仍未接入。
- 界面语言目前仅简体中文 / English 两种；错误类别与已知校验文案已本地化，非常规引擎 / 存储底层诊断可能仍作为英文原文后缀保留，用于排障。
- 仅改标签且 size/mtime 不变时，增量扫描不会重新探测元数据；文件夹 walk 不完整时跳过 prune（避免误删）。
- 库列表、点播、历史行、收藏切换、续播位置都命中内存缓存；快速车道的同步边界只剩启动时的缓存/会话加载与 `Drop` 的最终 flush（仍在 UI 线程等待短 RPC，但不会等待 probe/upsert，且等待有 10 秒超时与 error 日志；缓存读超时会写 library_message）；切歌与暂停/停止同用约 500ms brief barrier。
- `MpvEngine` 的加载已改为非阻塞 `begin_load` / `poll_load`：`AppState` 保存 pending load 动作并在 UI pump 中完成入队/播放/续播，不再阻塞 UI 线程；加载期间除 `CancelLoad` / `SetVideoTarget` 外的引擎命令（播放/暂停/切歌等）会被拒绝，直到加载结束或超时。控制栏在加载显示 `Loading…` 与 `Cancel Load` 按钮（`PlaybackCommand::CancelLoad`）：取消会中止 worker 等待、丢弃 pending 动作（包括 OpenPaths 后续候选）并恢复先前播放状态。超时仍为本地约 15s / URL 约 8s（`network-timeout` 对齐），超时或退出时 `cancel_load` / `stop` 会中止 in-flight 加载。URL 仅有轻量 Stream 标识，无专用 HLS 控制台。
- 字母快捷键已有 Library 搜索态 `CrystalPlayerSearch` key context 隔离；控制栏与主要按钮已有 Tooltip / Active / Focus ring，Tab 顺序仍由 GPUI 自动管理、未做完整手工遍历。

## 许可证

MIT（workspace `Cargo.toml`）。链接 libmpv 时另须遵守对应 mpv 构建许可证（常见 GPL / LGPL）。
