# Crystal Player

[![CI](https://github.com/Xephyrus/crystal-player/actions/workflows/ci.yml/badge.svg)](https://github.com/Xephyrus/crystal-player/actions/workflows/ci.yml)
[![Rust](https://img.shields.io/badge/Rust-stable-orange?logo=rust)](https://www.rust-lang.org/)
[![GPUI](https://img.shields.io/badge/UI-GPUI%200.3-4F8CFF)](https://gpui.rs/)
[![libmpv](https://img.shields.io/badge/engine-libmpv-brightgreen)](https://mpv.io/)
[![SQLite](https://img.shields.io/badge/db-SQLite-003B57?logo=sqlite&logoColor=white)](https://www.sqlite.org/)
[![License](https://img.shields.io/badge/license-MIT-blue.svg)](./Cargo.toml)

基于 **Rust + GPUI + libmpv** 的跨平台桌面音视频播放器（模块化单体架构）。

当前已完成 **Phase 3（播放控制、内存队列、倍速、真实封面）**、**Phase 4 / 4.1（媒体库、扫描、历史/续播、收藏、增量 prune）** 与 **Phase 5.1（音频闭环：打开文件、会话队列、拖动 seek、进度自动保存、简易 URL）**；视频嵌入、字幕/多音轨、均衡器等仍待后续。默认构建使用 `MockEngine`（CI 无需 DLL）；启用 `--features mpv` 且本机有 libmpv 时，走工作线程中的 `MpvEngine`（`vo=null`，Windows x64 已通过真实 mpv 运行冒烟验证；视频内嵌仍见 ADR-002）。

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
| 封面 / 标签 | sidecar 文件 + lofty 嵌入图提取与缓存（Phase 3.3） |
| 数据库 | SQLite（rusqlite bundled，Phase 4） |
| 媒体库扫描 | 后台线程递归扫描 + lofty；size/mtime 增量跳过；不完整 walk 不 prune |
| 日志 | tracing |
| 错误 | thiserror |

## 仓库结构

```text
crystal-player/
├── crates/
│   ├── crystal-player-app/               # 进程入口；透传 feature mpv
│   ├── crystal-player-ui/                # GPUI 视图、主题、组件
│   ├── crystal-player-application/       # 用例、命令、AppState
│   │   └── tests/mpv_runtime_smoke.rs    # 可选真实 mpv 冒烟测试（默认跳过）
│   ├── crystal-player-domain/            # 领域模型（无 GPUI / 无引擎依赖）
│   ├── crystal-player-engine/            # MediaEngine + Mock + Mpv（feature）
│   ├── crystal-player-infrastructure/    # 封面解析、SQLite 媒体库/历史、后台扫描；build.rs 生成迁移嵌入表
│   └── crystal-player-common/            # 常量、demo 路径解析
├── migrations/                           # SQLite schema migrations（user_version）
│   ├── 0001_phase4_media_library.sql
│   ├── 0002_media_item_fingerprints.sql  # size/mtime 增量扫描指纹
│   └── 0003_session_queue.sql            # 会话播放队列持久化
├── docs/                                 # 规划与 ADR
├── resources/
│   └── demo/
│       ├── sample.wav                    # Load Demo 样例
│       └── cover.png                     # Demo sidecar 封面
└── scripts/
    ├── check.ps1                         # fmt / check / clippy / test
    ├── clean.ps1                         # 清理 target/
    ├── setup-mpv-windows.ps1             # 检查 libmpv DLL + MSVC import library
    └── gen-demo-wav.ps1                  # 生成 demo WAV
```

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

真实 libmpv（音频优先）：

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

该测试用临时生成的 4 秒 WAV 走真实 `MpvEngine`，覆盖播放后位置推进、自然 EOF 到 `Ended`、`Ended` 后重播、`Stopped` 不被被动刷新覆盖，以及队列自动下一曲。没有设置 `CRYSTAL_MPV_SMOKE=1` 时会立即跳过。

> 真实 mpv 冒烟测试需要 DLL + import library，**不在 CI 中运行**；CI 只对 `mpv` feature 做不链接的 clippy 检查。

**Load Demo** 会通过 `resolve_demo_media_path()` 定位 `resources/demo/sample.wav`，加入内存队列并跳转 Player；封面在后台解析后更新。控制栏支持进度/音量轨点击与拖动、静音、±10s、上一曲 / 下一曲、倍速循环；Player / Playlist 可点选队列项、Clear Queue 或 Open Files。快捷键：`Space` 播放/暂停，`←`/`→` seek，`↑`/`↓` 音量，`M` 静音，`S` 停止，`N`/`P` 下一曲/上一曲，`[`/`]` 倍速，`F` 全屏。无媒体 / 加载失败时控制栏显示错误文案。

## 媒体库与播放历史（Phase 4 / 4.1）

- **Library 页**：`Open Files`、`Scan Music Folder`、`Scan Demo`、`Choose Folder`（拒绝盘符根；扫描进行中不可再开 folder picker）。后台扫描 + lofty 元数据；状态含 imported / unchanged / skipped / pruned。
- **增量与清理（4.1）**：size/mtime 指纹跳过未变更文件；仅 `inventory_complete` 时 prune；路径规范化（`/`，Windows 小写）。
- **点击播放 / 收藏 / SQLite / 断点续播**：同 Phase 4（见 [ADR-003](docs/decisions/ADR-003-LOCAL-LIBRARY-PERSISTENCE.md)）。播放中约每 5 秒异步自动保存进度；暂停/停止/切歌入队后 brief 等待约 500ms 落库（非全量同步 barrier）。

## 音频闭环（Phase 5.1）

- **Open Files**：多选时先按音频扩展名丢掉 txt/pdf 等；再对候选逐个 `load`，跳过引擎失败项直到首个成功再入队；其余音频扩展名同伴直接入队（播放时再由引擎校验）；后台仅对接受的路径 probe + upsert；会话队列异步持久化。
- **会话队列**：迁移 `0003_session_queue.sql`；重启恢复队列与当前索引（跳过已缺失的本地文件），**不自动播放**。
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
| [docs/decisions/](docs/decisions/) | ADR（含 ADR-002 视频策略、ADR-003 媒体库持久化） |

与 AGENTS 冲突时以 **AGENTS.md** 为准。

## CI

- **Format**（Ubuntu）：`cargo fmt --check`
- **Clippy & Test**（Windows）：缓存；不加 `--features mpv` 运行测试
- **Feature 编译检查**（Windows）：`cargo clippy --workspace --all-targets --locked --features crystal-player-app/mpv -- -D warnings`（只检查，不链接 DLL/libmpv）

## 当前阶段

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
- Phase 5.1 中低风险收口：OpenPaths 跳过不可播、URL/`load` 超时收紧、切歌 brief 落库、收藏乐观态保护、控制栏 Tooltip/Active — **已完成**（完整异步 `load` 仍待做）
- Phase 5 后续：字幕 / 多音轨、均衡器、截图、可视化；FFmpeg 探测 / 视频帧封面；URL `load` 异步化与完整 HLS 控制台 — **待做**
- Phase 6：安装包、Release 产物与下载页 — **规划中**（见 MAIN）

## 已知限制

- 视频嵌入尚未实现：当前为音频优先（`vo=null`），Player 页只有封面与占位信息，详见 [ADR-002](docs/decisions/ADR-002-VIDEO-RENDERING-STRATEGY.md)。
- 媒体库扫描只覆盖 `lofty` 能探测的本地音频容器；FFmpeg 探测、视频帧封面尚未接入。
- 仅改标签且 size/mtime 不变时，增量扫描不会重新探测元数据；文件夹 walk 不完整时跳过 prune（避免误删）。
- 库列表、点播、历史行、收藏切换、续播位置都命中内存缓存；快速车道的同步边界只剩启动时的缓存/会话加载与 `Drop` 的最终 flush（仍在 UI 线程等待短 RPC，但不会等待 probe/upsert，且等待有 10 秒超时与 error 日志；缓存读超时会写 library_message）；切歌与暂停/停止同用约 500ms brief barrier。
- `MpvEngine::load`（含 Open URL）仍在 UI 线程等待 `FileLoaded`；本地最长约 15s、URL 约 8s（`network-timeout` 对齐），超时会 `stop` 中止 in-flight 加载，完整异步 load 仍待后续；URL 仅有轻量 Stream 标识，无专用 HLS 控制台。
- 字母快捷键暂无文本输入上下文隔离；控制栏按钮已有 Tooltip 与 Active 按压缩放，Focus 环仍未补齐。

## 许可证

MIT（workspace `Cargo.toml`）。链接 libmpv 时另须遵守对应 mpv 构建许可证（常见 GPL / LGPL）。
