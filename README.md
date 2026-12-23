# Crystal Player

[![CI](https://github.com/Xephyrus/crystal-player/actions/workflows/ci.yml/badge.svg)](https://github.com/Xephyrus/crystal-player/actions/workflows/ci.yml)
[![Rust](https://img.shields.io/badge/Rust-stable-orange?logo=rust)](https://www.rust-lang.org/)
[![GPUI](https://img.shields.io/badge/UI-GPUI%200.3-4F8CFF)](https://gpui.rs/)
[![libmpv](https://img.shields.io/badge/engine-libmpv-brightgreen)](https://mpv.io/)
[![SQLite](https://img.shields.io/badge/db-SQLite-003B57?logo=sqlite&logoColor=white)](https://www.sqlite.org/)
[![License](https://img.shields.io/badge/license-MIT-blue.svg)](./Cargo.toml)

基于 **Rust + GPUI + libmpv** 的跨平台桌面音视频播放器（模块化单体架构）。

当前处于 **Phase 3.3：倍速与真实封面（已落地）**。默认构建使用 `MockEngine`（CI 无需 DLL）；启用 `--features mpv` 且本机有 libmpv 时，走工作线程中的 `MpvEngine`（`vo=null`，视频内嵌见 ADR-002）。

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
| 数据库 | SQLite（Phase 4+） |
| 日志 | tracing |
| 错误 | thiserror |

## 仓库结构

```text
crystal-player/
├── crates/
│   ├── crystal-player-app/               # 进程入口；透传 feature mpv
│   ├── crystal-player-ui/                # GPUI 视图、主题、组件
│   ├── crystal-player-application/       # 用例、命令、AppState
│   ├── crystal-player-domain/            # 领域模型（无 GPUI / 无引擎依赖）
│   ├── crystal-player-engine/            # MediaEngine + Mock + Mpv（feature）
│   ├── crystal-player-infrastructure/    # 封面解析等；数据库 / 扫描后续
│   └── crystal-player-common/            # 常量、demo 路径解析
├── docs/                                 # 规划与 ADR
├── resources/
│   └── demo/
│       ├── sample.wav                    # Load Demo 样例
│       └── cover.png                     # Demo sidecar 封面
└── scripts/
    ├── check.ps1                         # fmt / check / clippy / test
    ├── clean.ps1                         # 清理 target/
    ├── setup-mpv-windows.ps1             # 检查 libmpv DLL
    └── gen-demo-wav.ps1                  # 生成 demo WAV
```

## 环境要求

1. Rust stable（与 `rust-toolchain.toml` 一致）
2. Windows：MSVC + Windows SDK
3. 构建产物默认在仓库 `target/`；勿把 `CARGO_TARGET_DIR` 指到无关目录
4. 脚本优先 **PowerShell 7（`pwsh`）**
5. 真实播放还需本机 **libmpv** DLL

## 快速开始

默认（Mock）：

```powershell
cargo run -p crystal-player-app
```

真实 libmpv（音频优先）：

```powershell
pwsh -File .\scripts\setup-mpv-windows.ps1
cargo run -p crystal-player-app --features mpv
```

**Load Demo** 会通过 `resolve_demo_media_path()` 定位 `resources/demo/sample.wav`，解析 sidecar `cover.png` 后加入内存队列并跳转 Player。控制栏支持进度条 seek、音量轨、静音、±10s、上一曲 / 下一曲、倍速循环；Player / Playlist 可点选队列项或 Clear Queue。快捷键：`Space` 播放/暂停，`←`/`→` seek，`↑`/`↓` 音量，`M` 静音，`S` 停止，`N`/`P` 下一曲/上一曲，`[`/`]` 倍速，`F` 全屏。无媒体 / 加载失败时控制栏显示错误文案。

质量检查（与 CI 一致，**不**启用 `mpv`）：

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
| [docs/decisions/](docs/decisions/) | ADR（含 ADR-002 视频策略） |

与 AGENTS 冲突时以 **AGENTS.md** 为准。

## CI

- **Format**（Ubuntu）：`cargo fmt --check`
- **Clippy & Test**（Windows）：缓存；不加 `--features mpv`

## 当前阶段

- Phase 1 / 1.1：骨架与 Mock 联调 — **已完成**
- Phase 2：libmpv feature、工作线程、音频优先、健壮性收口、ADR-002 — **已完成**
- Phase 3.1：控制栏进度/音量、Player 占位页、快捷键 — **已完成**
- Phase 3.2：内存播放队列、上一曲/下一曲、全屏 — **已完成**
- Phase 3.3：倍速控制、sidecar/嵌入封面 — **已完成**（视频面仍见 ADR-002）
- Phase 4+：媒体库 / 历史等
- Phase 6（规划）：Release 产物与下载页（见 MAIN）

## 许可证

MIT（workspace `Cargo.toml`）。链接 libmpv 时另须遵守对应 mpv 构建许可证（常见 GPL / LGPL）。
