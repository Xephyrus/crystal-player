# Crystal Player — 整体规划

> 详细强制规范见根目录 [AGENTS.md](../AGENTS.md)。架构 / UI / 引擎细节见同目录其它文档。  
> 本文保留产品定位、技术选型与分期路线；与 AGENTS 冲突时以 **AGENTS.md** 为准。

## 定位

基于 **Rust + GPUI + libmpv** 的跨平台桌面音视频播放器，采用 **Cargo Workspace 模块化单体**（非微服务）。

设计原则：

1. UI 与播放引擎彻底解耦（GPUI 不负责解码）。
2. 播放能力统一抽象为 `MediaEngine`。
3. 格式兼容优先（成熟引擎，不自研解码栈）。
4. 模块职责清晰。
5. 规范适度严格，避免为架构而架构。

## 技术栈

| 类别 | 技术 |
|------|------|
| 语言 | Rust |
| UI | GPUI + gpui_platform |
| 播放 | libmpv |
| 探测 / 视频帧封面 | FFmpeg（按需，非第二播放器；后续） |
| 封面 / 标签 | sidecar + lofty 嵌入图提取与缓存（Phase 3.3+） |
| 存储 | SQLite（rusqlite bundled，Phase 4） |
| 媒体库扫描 | 后台线程递归扫描 + lofty；Phase 4.1 增量指纹与 prune |
| 日志 | tracing |
| 错误 | thiserror / anyhow |

## Workspace 结构

```text
crystal-player/
├── crates/
│   ├── crystal-player-app/
│   ├── crystal-player-ui/
│   ├── crystal-player-application/
│   ├── crystal-player-domain/
│   ├── crystal-player-engine/
│   ├── crystal-player-infrastructure/
│   └── crystal-player-common/
├── docs/
│   └── decisions/
├── migrations/
│   ├── 0001_phase4_media_library.sql
│   ├── 0002_media_item_fingerprints.sql
│   └── 0003_session_queue.sql
├── resources/
│   └── demo/
│       ├── sample.wav
│       └── cover.png
├── tests/
└── scripts/
    ├── check.ps1
    ├── clean.ps1
    ├── setup-mpv-windows.ps1
    └── gen-demo-wav.ps1
```

依赖方向摘要：

```text
crystal-player-app
├── crystal-player-ui
│   └── crystal-player-application
│       ├── crystal-player-domain
│       ├── crystal-player-engine
│       │   └── crystal-player-domain
│       └── crystal-player-infrastructure
│           ├── crystal-player-domain
│           └── crystal-player-common
└── crystal-player-engine          # feature mpv 透传

* ──► crystal-player-common
```

## 分期路线

### Phase 1 — 基础工程（已完成）

- Cargo Workspace 与工程配置
- GPUI 主窗口、深色主题、侧边栏导航
- tracing / 错误类型骨架
- `MockEngine` + `AppState`
- README / ADR-001 / 架构类文档
- GitHub Actions CI（fmt + Windows clippy/test、缓存）

### Phase 1.1 — Shell / Mock 联调收口（已完成）

- `AppState` 持有 `Box<dyn MediaEngine>`，命令经抽象下发
- `MockEngine` 按墙钟推进播放进度；时长与 `MediaItem.duration` 对齐
- Load Demo 后跳转 Player；无媒体播放时控制栏展示错误文案
- 播放中定时 `cx.notify()` 刷新进度；AppState / Mock 单测补齐
- 本地 `scripts/clean.ps1` 与 slim `dev`/`test` profile，控制 `target/` 体积

### Phase 2 — 媒体引擎（音频优先，已完成）

- Cargo feature `mpv` + `libmpv2`（默认关闭，CI 不启用）
- `MpvEngine`：工作线程独占 libmpv；UI 侧命令 RPC + 缓存快照
- `create_default_engine()`：成功用 mpv，失败回退 Mock 并给出启动提示
- 播放 / 暂停 / 停止（软停止：pause+seek 0）/ seek / 音量 / 倍速 / 静音
- `load` 等待 `FileLoaded`；失败恢复快照；Ended 再播先 seek 0
- 事件通道有界；Refresh 合并；`take_runtime_error` 上浮到控制栏
- 音频优先：`vo=null`；demo 经 `resolve_demo_media_path()`
- 脚本：`setup-mpv-windows.ps1` / `gen-demo-wav.ps1`
- ADR-002：视频嵌入持续推迟；Phase 3.3 完成时仍未开始 video spike

### Phase 3 — 播放器 UI（3.1–3.3 已完成）

- 控制栏：进度条点击 seek、音量轨、静音、停止、±10s、上一曲 / 下一曲、倍速循环
- Player 页：真实封面（sidecar / 嵌入标签）+ now-playing + 内存队列列表（视频面仍见 ADR-002）
- Playlist 页：展示同一内存队列（持久化播放列表留待后续）
- 队列：`PlaybackQueue`、自动下一曲、Clear Queue、点击切歌
- 全屏：`Window::toggle_fullscreen` + 快捷键 `F`
- 倍速：预设循环（0.5–2.0x），命令 `SetSpeed` / `CycleSpeed*`，快捷键 `[` / `]`
- 封面：`infrastructure::resolve_cover_path`（sidecar + lofty 嵌入图缓存）；demo 含 `cover.png`
- 快捷键：Space / ← → / ↑ ↓ / M / S / N / P / F / [ ]
- 已知限制（部分已由 Phase 5.1 收口）：`engine.load` 仍在 UI 线程同步等待；加载 15s 超时后不会取消 mpv 中仍在进行的加载；字母快捷键暂无输入框上下文隔离；按钮 Tooltip 与完整 Active/Focus 视觉未补齐。进度/音量轨拖动与本地封面后台解析已在 5.1 完成。
- 待办：视频嵌入（ADR-002 spike 尚未开始）；完整 FFmpeg 探测 / 视频帧封面留待后续阶段

### Phase 3 复检与加固（已完成）

- 真实 mpv 自然 EOF 改由观察 `eof-reached` 判定：`keep-open=yes` 下不产生 `EndFile(eof)`，原实现不会进入 `Ended`、不会自动下一曲、`Ended` 后重播也无效
- 抽出纯状态机 `crystal-player-engine::state_machine`（flags → `PlaybackState`、`Stopped`/`Error` 防被动刷新覆盖），并补单测
- 进度泵最后一次 tick 也 `cx.notify()`，修复最后一首播完界面停在旧 `Playing` 帧
- `SeekBy` 在 duration 未知时正确相对前进；`LoadDemo` 加载失败不再污染队列选择
- 控制栏按钮使用显式、稳定、唯一的 Element ID；`wait_until_file_ready` 不再用旧 duration 误判 `FileLoaded`
- `setup-mpv-windows.ps1` 同时检查 DLL 与 MSVC import library，README 改为 dot-source 用法；`check.ps1` 与 CI 增加 `--features crystal-player-app/mpv` 的 clippy 检查
- 新增 opt-in 真实 mpv 冒烟测试 `crystal-player-application/tests/mpv_runtime_smoke.rs`（播放位置推进 → 自然 EOF → `Ended` 重播 → `Stopped` 保持 → 队列自动下一曲）；本机 Windows x64 已通过
- 真实 mpv 冒烟需本地 DLL + `mpv.lib`，不进入 CI；验证命令见 README / MEDIA_ENGINE

### Phase 4 — 媒体管理（已完成）

#### Phase 4 已完成内容

- SQLite（`rusqlite` bundled）+ 版本化迁移：`migrations/0001_phase4_media_library.sql` 创建 `media_items` 与 `playback_history_entries`，`PRAGMA user_version` 跟踪版本；时间戳 UTC 毫秒，进度毫秒
- 领域端口 `MediaLibrary` + `SqliteMediaLibrary` 实现；`AppState` 通过 `Arc<dyn MediaLibrary>` 访问，UI 只读 `PlaybackSnapshot`
- 后台 `crystal-library-scan` 线程递归扫描文件夹：已知音频扩展名初筛 + `lofty` 探测标题/歌手/专辑/时长，后台解析封面；按 source_path upsert
- Phase 4.1（已完成）：
  - 迁移 `0002_media_item_fingerprints.sql`：`file_size_bytes` / `mtime_ms`
  - 增量重扫：指纹匹配则跳过 lofty/封面探测；状态含 unchanged 计数
  - 扫描根 prune：仅当 `ScanReport.inventory_complete`；不完整 walk 跳过 prune 并提示
  - Library「Choose Folder」：`prompt_for_paths`（仅目录）；拒绝盘符根；扫描中不可再开 picker
  - 路径规范化（`/` 分隔，Windows ASCII 小写）保证指纹/prune 稳定
- Library 页：Scan Music Folder / Scan Demo / Choose Folder、状态文案（imported/unchanged/skipped/pruned）、媒体列表、点击播放（库内标题/封面覆盖引擎基础元数据）
- History 页：最近 100 条记录倒序展示、点击按保存位置续播
- 收藏：`favorite_media` 表（FK 级联删除）、Library 行 ☆/★ 按钮切换、Favorites 页展示并可播放/取消收藏
- 断点续播：暂停/停止/切歌/替换加载与 `AppState` 析构时保存；重新加载时仅当进度 > 5 秒且距结尾 > 5 秒（duration 已知时）才自动 seek
- 扫描进行时扩展 UI 进度泵（playing 或 scanning）并轮询扫描结果
- 架构记录：`docs/decisions/ADR-003-LOCAL-LIBRARY-PERSISTENCE.md`
- 已知限制：扫描仅覆盖 lofty 支持的音频容器，无 FFmpeg/视频帧封面；仅改标签且 size/mtime 不变时不重探测；`MpvEngine::load` 仍同步等待（库列表/续播/会话 IO 已在 5.1 串行化）

#### Phase 4 后续增强（待做）

- FFmpeg 元数据探测 / 视频帧封面

### Phase 5.1 — 音频播放闭环（已完成）

- `OpenPaths` / Library·Playlist「Open Files」：多选本地音频入队并播放；后台 probe + upsert 入库
- 会话队列：`0003_session_queue.sql` + `save_session_queue` / `load_session_queue`；重启恢复队列与索引（跳过缺失本地文件），不自动播放
- 进度/音量轨拖动 scrub（seek 约 80ms 节流；移出窗口松开结束拖动）
- Playing 期间约每 5 秒入队自动保存进度；暂停/停止/切歌/`Drop` 经同一 `crystal-library-io` 串行队列 barrier 等待落库（避免异步覆盖）
- 列表缓存 / 续播查询 / 会话恢复与进度、会话、Open Files upsert 共用该串行 worker；UI 持有内存缓存，点播/收藏优先命中缓存
- 本地封面：每首本地曲目只解析一次（含无封面负缓存）；scrub 与自动下一曲分别处理封面调度
- `OpenUrl`：Library Paste URL / Play Stream，仅 http(s)（空格 `%20`）；主机标题 + Player / History 轻量 Stream 标识
- 已知限制：无字幕/多音轨/均衡器；URL 非完整 HLS 控制台；`load` 含网络源仍可能阻塞 UI；视频面仍见 ADR-002

### Phase 5 — 高级功能（规划）

- 字幕 / 多音轨、均衡器、截图、可视化等（视频相关继续延后）
- URL / 流媒体：`load` 异步化、缓冲状态与更完整的流媒体 UI

### Phase 6 — 发布与优化

- 安装包、动态库分发、硬解与性能、自动更新
- **CI / 产物分发（后续）**
  - 继续强化跨平台 CI（缓存、并行、按需矩阵）
  - 通过 GitHub Actions 构建并将可执行文件 / 安装包托管在 **GitHub Releases（或 Actions Artifacts）**
  - 增加小型前端引导页，方便用户选择平台并下载对应编译产物（不在本阶段实现）

## 五条强制规则（摘要）

1. 禁止 UI 耦合业务（直接 SQLite / FFmpeg / libmpv 指针）。
2. 业务只依赖 `MediaEngine` 抽象。
3. 媒体相关耗时操作必须后台化。
4. UI 必须使用统一 Design Token。
5. 复杂决策必须写 ADR。

## 相关文档

| 文档 | 内容 |
|------|------|
| [AGENTS.md](../AGENTS.md) | AI / 协作者最高规范 |
| [ARCHITECTURE.md](ARCHITECTURE.md) | 分层与模块 |
| [UI_GUIDELINES.md](UI_GUIDELINES.md) | GPUI 与组件 |
| [MEDIA_ENGINE.md](MEDIA_ENGINE.md) | 引擎与渲染风险 |
| [decisions/](decisions/) | ADR |
