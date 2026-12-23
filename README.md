# Crystal Player

[![CI](https://github.com/Xephyrus/crystal-player/actions/workflows/ci.yml/badge.svg)](https://github.com/Xephyrus/crystal-player/actions/workflows/ci.yml)
[![Rust](https://img.shields.io/badge/Rust-stable-orange?logo=rust)](https://www.rust-lang.org/)
[![GPUI](https://img.shields.io/badge/UI-GPUI%200.3-4F8CFF)](https://gpui.rs/)
[![libmpv](https://img.shields.io/badge/engine-libmpv-brightgreen)](https://mpv.io/)
[![SQLite](https://img.shields.io/badge/db-SQLite-003B57?logo=sqlite&logoColor=white)](https://www.sqlite.org/)
[![License](https://img.shields.io/badge/license-MIT-blue.svg)](./Cargo.toml)

基于 **Rust + GPUI + libmpv** 的跨平台桌面音视频播放器（模块化单体架构）。

当前已完成 **Phase 3（播放控制、内存队列、倍速、真实封面）**、**Phase 4（SQLite 媒体库、扫描、历史/续播、收藏）** 与 **Phase 4.1（增量重扫、删除清理、任意目录导入）**；Phase 5 高级功能待做。默认构建使用 `MockEngine`（CI 无需 DLL）；启用 `--features mpv` 且本机有 libmpv 时，走工作线程中的 `MpvEngine`（`vo=null`，Windows x64 已通过真实 mpv 运行冒烟验证；视频内嵌仍见 ADR-002）。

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
│   ├── crystal-player-infrastructure/    # 封面解析、SQLite 媒体库/历史、后台扫描
│   └── crystal-player-common/            # 常量、demo 路径解析
├── migrations/                           # SQLite schema migrations（user_version）
│   ├── 0001_phase4_media_library.sql
│   └── 0002_media_item_fingerprints.sql  # size/mtime 增量扫描指纹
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

**Load Demo** 会通过 `resolve_demo_media_path()` 定位 `resources/demo/sample.wav`，解析 sidecar `cover.png` 后加入内存队列并跳转 Player。控制栏支持进度条 seek、音量轨、静音、±10s、上一曲 / 下一曲、倍速循环；Player / Playlist 可点选队列项或 Clear Queue。快捷键：`Space` 播放/暂停，`←`/`→` seek，`↑`/`↓` 音量，`M` 静音，`S` 停止，`N`/`P` 下一曲/上一曲，`[`/`]` 倍速，`F` 全屏。无媒体 / 加载失败时控制栏显示错误文案。

## 媒体库与播放历史（Phase 4 / 4.1）

- **Library 页**：`Scan Music Folder`（用户 Music 目录）、`Scan Demo`（`resources/demo`）、`Choose Folder`（系统目录选择器，拒绝盘符根目录；扫描进行中不可再开 picker）。后台线程递归扫描常见音频容器，`lofty` 读标题/歌手/专辑/时长并解析封面；按规范化源路径 upsert。状态文案含 imported / unchanged / skipped / pruned；扫描期间进度泵轮询结果。
- **增量与清理（4.1）**：`media_items.file_size_bytes` / `mtime_ms` 指纹跳过未变更文件；仅在文件夹 walk 完整（`inventory_complete`）时 prune 扫描根下已删除条目（收藏 FK 级联）。路径统一为 `/` 分隔（Windows 另做 ASCII 小写），避免 picker/shell 大小写与分隔符导致重复行或指纹失效。
- **点击播放**：Library 行加入内存队列并播放（库内标题/时长/封面覆盖引擎基础元数据）；History 行按保存位置续播。
- **收藏**：行右侧 ☆/★ 切换（`favorite_media`，删媒体时级联）；Favorites 页可播放或取消收藏。
- **SQLite**：`crystal_player.db` 位于应用数据目录（Windows：`%APPDATA%\crystal-player\`）。Schema 由 `migrations/` + `PRAGMA user_version` 管理；时间戳 UTC 毫秒，进度毫秒。见 [ADR-003](docs/decisions/ADR-003-LOCAL-LIBRARY-PERSISTENCE.md)。
- **历史与断点续播**：暂停/停止/切歌/替换加载与 `AppState` 析构时保存本地文件进度；再次加载仅在进度大于 5 秒且距结尾超过 5 秒（duration 已知时）自动 seek。History 最多 100 条，按最近播放倒序。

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
- Phase 4 后续：数据库 worker、FFmpeg 探测 / 视频帧封面 — **待做**
- Phase 5：字幕 / 多音轨、均衡器、截图、流媒体等 — **规划中**
- Phase 6：安装包、Release 产物与下载页 — **规划中**（见 MAIN）

## 已知限制

- 视频嵌入尚未实现：当前为音频优先（`vo=null`），Player 页只有封面与占位信息，详见 [ADR-002](docs/decisions/ADR-002-VIDEO-RENDERING-STRATEGY.md)。
- 媒体库扫描只覆盖 `lofty` 能探测的本地音频容器；FFmpeg 探测、视频帧封面尚未接入。
- 仅改标签且 size/mtime 不变时，增量扫描不会重新探测元数据；文件夹 walk 不完整时跳过 prune（避免误删）。
- 除后台扫描外，较小的数据库读取/写入（Library/History 缓存、保存进度）仍在 UI 线程同步执行，后续应迁入数据库 worker。
- `MpvEngine::load` 与 `LoadDemo` 路径的 lofty 封面解析仍在 UI 线程同步执行，慢文件或网络源可能阻塞界面（扫描线程内的封面解析已在后台）。
- 加载超时 15 秒后不会主动取消 mpv 中仍在进行的加载；字母快捷键暂无文本输入上下文隔离。
- 进度/音量轨当前只支持按下点击定位，未实现拖动；按钮 Tooltip 与完整 Active/Focus 状态尚未补齐。

## 许可证

MIT（workspace `Cargo.toml`）。链接 libmpv 时另须遵守对应 mpv 构建许可证（常见 GPL / LGPL）。
