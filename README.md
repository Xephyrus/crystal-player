# Crystal Player

[![CI](https://github.com/Xephyrus/crystal-player/actions/workflows/ci.yml/badge.svg)](https://github.com/Xephyrus/crystal-player/actions/workflows/ci.yml)
[![Rust](https://img.shields.io/badge/Rust-stable-orange?logo=rust)](https://www.rust-lang.org/)
[![GPUI](https://img.shields.io/badge/UI-GPUI%200.3-4F8CFF)](https://gpui.rs/)
[![libmpv](https://img.shields.io/badge/engine-libmpv-brightgreen)](https://mpv.io/)
[![SQLite](https://img.shields.io/badge/db-SQLite-003B57?logo=sqlite&logoColor=white)](https://www.sqlite.org/)
[![License](https://img.shields.io/badge/license-MIT-blue.svg)](./Cargo.toml)

基于 **Rust + GPUI + libmpv** 的跨平台桌面音视频播放器（模块化单体架构）。

当前处于 **Phase 1.1：Shell 骨架 + Mock 播放联调**。可运行深色主窗口、侧边栏导航与底部控制栏；真实媒体播放（libmpv）尚未接入，由 `MockEngine` 驱动进度与状态。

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
| 播放引擎 | libmpv（Phase 2+） |
| 媒体探测 | FFmpeg（按需，Phase 2+） |
| 数据库 | SQLite（Phase 4+） |
| 日志 | tracing |
| 错误 | thiserror |

## 仓库结构

```text
crates/
  crystal-player-app/             # 进程入口、窗口启动
  crystal-player-ui/              # GPUI 视图、主题、组件
  crystal-player-application/     # 用例、命令、AppState
  crystal-player-domain/          # 领域模型（无 GPUI / 无引擎依赖）
  crystal-player-engine/          # MediaEngine 抽象 + MockEngine
  crystal-player-infrastructure/  # 数据库 / 扫描等占位
  crystal-player-common/          # 跨 crate 常量
docs/                             # 规划与设计文档
scripts/
  check.ps1                       # 本地质量检查（fmt / check / clippy / test）
  clean.ps1                       # 清理 target/ 构建产物
```

## 环境要求

1. Rust stable（与 `rust-toolchain.toml` 一致）
2. Windows 上需 MSVC 工具链（Visual Studio Build Tools，含 C++ 工作负载）及可用的 Windows SDK
3. 构建产物默认落在仓库 `target/`；勿将 `CARGO_TARGET_DIR` 指到无关目录
4. 脚本优先使用 **PowerShell 7（`pwsh`）**

## 快速开始

```powershell
cargo run -p crystal-player-app
```

窗口内可切换侧边栏页面。点击 **Load Demo** 会加载演示媒体并跳转到 Player；**Play / Pause** 驱动 Mock 播放，控制栏显示状态、`position / duration` 与错误提示。

质量检查：

```powershell
pwsh -File .\scripts\check.ps1
```

清理本地构建产物（`target/`，体积可能很大）：

```powershell
pwsh -File .\scripts\clean.ps1
```

## 文档索引

| 文档 | 说明 |
|------|------|
| [AGENTS.md](AGENTS.md) | AI / 协作者最高规范（架构、命名、禁止事项） |
| [docs/MAIN.md](docs/MAIN.md) | 整体规划与阶段路线图 |
| [docs/ARCHITECTURE.md](docs/ARCHITECTURE.md) | 架构与模块设计 |
| [docs/UI_GUIDELINES.md](docs/UI_GUIDELINES.md) | GPUI UI 与组件规范 |
| [docs/MEDIA_ENGINE.md](docs/MEDIA_ENGINE.md) | libmpv / FFmpeg / 渲染规范 |
| [docs/decisions/](docs/decisions/) | ADR 决策记录 |

与 AGENTS 冲突时，以 **AGENTS.md** 为准。

## CI

推送到 GitHub 后，Actions 会运行：

- **Format**（Ubuntu）：`cargo fmt --check`
- **Clippy & Test**（Windows）：带 Cargo 缓存；同一 job 内先 clippy 再 test，避免重复冷编译

详见 [`.github/workflows/ci.yml`](.github/workflows/ci.yml)。

## 当前阶段说明

- Phase 1：Workspace、主题、Shell、日志、MockEngine — **已完成**
- Phase 1.1：引擎抽象收口、Mock 进度、控制栏反馈与 AppState 测试 — **已完成**
- Phase 2：libmpv 集成与播放控制
- Phase 3：完整播放器 UI
- Phase 4+：媒体库、历史、高级功能
- Phase 6（规划）：GitHub 托管编译产物 + 小型下载引导页（见 [docs/MAIN.md](docs/MAIN.md)）

## 许可证

MIT（见 workspace `Cargo.toml`）
