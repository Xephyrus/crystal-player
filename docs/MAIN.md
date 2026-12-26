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
│   ├── 0003_session_queue.sql
│   └── 0004_session_queue_lane.sql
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
- 快捷键：Space / ← → / ↑ ↓ / M / S / N / P / F / [ ] / A（音轨循环）/ V（字幕循环）
- 已知限制（部分已由 Phase 5.1 收口）：`engine.load` 仍在 UI 线程同步等待（本地 ~15s / URL ~8s + `network-timeout`，超时会 `stop`；**后续已由 Phase 5.2 异步加载 + Cancel Load 收口**）；字母快捷键已为 Library 搜索建立 `CrystalPlayerSearch` 隔离；控制栏 Tooltip/Active 已补，主要按钮 Focus 环已在后续补全。进度/音量轨拖动与本地封面后台解析已在 5.1 完成。
- 视频嵌入：见 Phase 5.2；完整 FFmpeg 探测 / 视频帧封面仍待后续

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
- 已知限制：扫描仅覆盖 lofty 支持的音频容器，无 FFmpeg/视频帧封面；仅改标签且 size/mtime 不变时不重探测；`MpvEngine::load` 仍同步等待（后续已由 Phase 5.2 异步加载收口；快捷库 IO 队列见 5.1；快速车道的短 RPC 等待仍在 UI 线程）

#### Phase 4 后续增强（待做）

- FFmpeg 元数据探测 / 视频帧封面

### Phase 5.1 — 音频播放闭环（已完成）

- `OpenPaths` / Library·Playlist「Open Files」：只跳过明显非媒体的文档/图片/压缩包/源码扩展名；其余候选（含未列出的容器扩展名）逐个 `load`，跳过失败直到首个成功入队；其余候选同伴随队（由引擎校验）；后台仅对 lofty 能探测的音频路径 probe + upsert
- 会话队列：`0003_session_queue.sql` + `0004_session_queue_lane.sql` + `save_session_queue` / `load_session_queue`；重启恢复队列与索引（跳过缺失本地文件），不自动播放；新快照显式保存音频 / 视频 lane，旧行 `lane` 为 NULL 时回退扩展名分类
- 进度/音量轨拖动 scrub（seek 约 80ms 节流；移出窗口松开结束拖动）
- Playing 期间约每 5 秒入队自动保存进度；暂停/停止/切歌短等（约 500ms）落库以降低强杀丢点；只有 `Drop` 的最终 flush 走快速 `crystal-library-io` 全超时 barrier（同队列 FIFO 保证旧 autosave 不会覆盖新值）
- 双车道：快速 `crystal-library-io` 与慢速 `crystal-library-upsert` 使用两个 WAL 连接，upsert 不占用进度写入的 mutex；dirty 标志驱动合并的异步缓存刷新（History 同会话更新，pump 增加 `is_refreshing` 条件）
- 点播/历史行/收藏切换使用内存缓存，收藏切换异步落库（dirty 在写后置位）；续播位置从内存 `resume_positions` 读取；同步等待只剩启动缓存/会话加载与 `Drop`
- 本地封面：按路径缓存（含无封面负缓存，应用会话内），重复加载同一路径不会丢封面；scrub 与自动下一曲分别处理封面调度
- `OpenUrl`：Library Paste URL / Play Stream，仅 http(s)（scheme 统一小写、host 必填、拒绝控制字符、空格 `%20`）；主机标题 + Player / History 轻量 Stream 标识；URL 区是静态粘贴预览；未知时长流不自动续播
- 已知限制：无字幕/多音轨/均衡器；URL 非完整 HLS 控制台；`load` 含网络源仍可能阻塞 UI（后续已由 Phase 5.2 异步加载收口）；URL 框仅支持粘贴预览、无键盘输入；未知时长流不自动续播；视频面已由 Phase 5.2 收口

### Phase 5.1 复检与加固（已完成）

- 库 IO 拆分为快速 `crystal-library-io` 与慢速 `crystal-library-upsert` 双车道；进度/会话/缓存/续播/收藏写入不再排在 Open Files probe/封面解析之后
- History 缓存随进度写入 dirty 异步刷新（同会话更新）；`is_refreshing` 与 pending upsert 计数让 UI 泵持续到缓存对齐
- `OpenPaths` 先扩展名过滤再逐个试加载直到首个可播再入队；全部失败不污染队列
- 点播/历史行/收藏切换改走内存缓存，收藏异步落库；写未完成或 dirty 未消费时缓存刷新不覆盖乐观星标
- 续播位置改为内存缓存 `resume_positions`；暂停/停止/切歌用 ~500ms brief barrier，移除每次切歌的 `resume_position_and_wait` RPC
- 拖动 seek 用按键按住时最后记录的位置收尾并清理状态，避免窗口外松开后的悬停/下一次拖动误触
- 封面按路径缓存解析结果（含负缓存，应用会话内）；重复加载同一路径会复用封面而不是丢封面
- 异步缓存刷新只接受最新请求，旧快照不会覆盖新状态
- URL scheme 大小写不敏感并规范为小写；校验 host/控制字符；未知时长 stream 不续播
- 可维护性：抽出 `state/rules.rs` 纯规则模块、`LibraryViewHandlers` 结构、去掉 URL focus 死状态；迁移由 `build.rs` 生成嵌入表
- 结构整理：`AppState` 的库/会话/打开操作拆入 `state/app_state/library.rs`，单元测试拆入 `state/app_state/tests.rs`；`AppShell` 渲染实现拆入 `shell/app_shell/render.rs`；`OpenUrl` 加载失败时写入明确的失败消息且不污染队列；快速车道 UI 等待 10 秒超时升为 error 日志，缓存读超时写 `library_message`
- 快照性能：`PlaybackSnapshot.library` / `history` 改为 `Arc<[...]>` 共享的预计算视图，只在缓存或收藏变化时重建，避免 4Hz UI 泵为整库反复分配标题/副标题字符串
- 中低风险收口：URL/`load` 本地 15s、网络 8s + `network-timeout`；控制栏 Tooltip/Active；引擎失败的领先音频文件也会被 OpenPaths 跳过

### Phase 5.2 — Windows 视频播放闭环（已完成）

- ADR-002 选定路径：Player 区域 Win32 子 HWND + libmpv `wid` / `vo=gpu`（默认仍 `vo=null`）
- `MediaEngine::set_video_target` / `PlaybackCommand::SetVideoTarget`；`dwidth`/`dheight` → `VideoSizeChanged` / `PlaybackSnapshot::has_video`
- UI：`platform::video_host` 创建/移动/显隐子窗口；离开 Player 仅隐藏并保留绑定，切到纯音频才 detach/销毁；返回 Player 直接显示复用 host；`AppShell`/`AppState` Drop 先 detach 再毁窗
- Open Files 接受常见视频扩展名（库文件夹扫描仍仅音频）；可用 `scripts/gen-demo-video.ps1` 生成测试片
- 已知限制：仅 Windows + `--features mpv`；无字幕/多音轨；子窗口圆角/主题与 GPUI 不完全一致；macOS/Linux 未做
- 复检修复：mpv 初始化 `audio-display=no` / `cover-art-auto=no` 并排除 albumart 视频轨（sidecar/嵌入封面不再触发 HWND）；attach 失败隐藏/销毁 host 并回退 GPUI 封面；detach 任一步失败返回 Err 并保留 host；`VideoTarget` 收敛为仅含 `window_handle`；真实 mpv smoke 覆盖侧载封面排除、真实视频轨检测与 `LoadDemo` 去重
- 异步化视频目标：`MediaEngine::begin_set_video_target` / `poll_video_target`，`AppState` 记录 pending/result；`AppShell` 不再在 render 中同步等待 `SetVideoTarget`，pending 经 `is_refreshing` 驱动 UI pump 轮询，result 更新 host/fallback 状态
- 二轮收口：离开 Player 仅隐藏并复用已绑定的 host（不再 detach/重建）；`VideoHost::set_bounds` 返回 `Result`，Win32 失败会记录日志而非静默忽略；Open Files 改为只跳过明显非媒体扩展名，其他容器扩展名交给引擎校验
- 测试环节：`scripts/check.ps1 -MpvSmoke` 在默认质量门后运行真实 libmpv 无头应用冒烟（侧载封面排除、真实视频轨检测）；UI `video_runtime_smoke`（`VideoHost` 子 HWND + 异步 attach/poll + 视频尺寸 + detach）随后改为手动 `-UiSmoke`；默认无 libmpv 环境仍自动跳过
- 异步媒体加载：`MediaEngine::begin_load` / `poll_load` / `has_pending_load` / `cancel_load`；`AppState` 用 `pending_load` 保存后续动作（LoadDemo、队列切换、上一/下一曲、库/历史/URL、OpenPaths 逐个重试、自动下一曲），加载完成后在 `poll_engine` 中入队/播放/续播；加载期间拒绝引擎命令，`Drop` 时取消并在超时/取消时 `stop` in-flight 加载
- 取消加载：`PlaybackCommand::CancelLoad`；`PlaybackSnapshot::is_load_pending` 驱动控制栏「加载中…」与取消按钮；取消标记 pending 为 canceled、调用引擎 `cancel_load`，worker 中止等待后丢弃该次加载 action（OpenPaths 不再重试），按当前语言显示「已取消加载。」/ `Load canceled.` 并恢复先前状态
- 维护性整理：媒体加载状态机（PendingLoad / 续作 action / 完成与失败处理）抽入 `state/app_state/loading.rs`；异步加载测试迁移为 `crates/crystal-player-application/tests/async_load_state_machine.rs`；MpvEngine 的异步 reply 轮询统一到 `poll_reply` helper；移除生产代码中的 pending-load `expect`
- 结构与测试整理：`PlaybackCommand` 分发抽入 `state/app_state/commands.rs`（`app_state.rs` 约 490 行）；`infrastructure::repositories` / `scanner` 的单元测试拆到各自 `tests.rs`；模块职责与测试分层同步到 ARCHITECTURE / README
- 继续整理：`AppShell` 视频编排抽入 `shell/app_shell/video.rs`；`AppState` 单元测试按 playback / open_paths / session 拆分，`library_io` 测试独立为 `library_io/tests.rs`
- 继续整理：mpv worker 的 `EngineCommand` 处理抽入 `mpv/worker/commands.rs`（`worker.rs` 约 536 行）；`AppState` 测试与 `AppShell` 视频逻辑职责进一步分层

### UI / UX 体验整理（已完成，Windows 本地验证）

- 中 / 英双语 UI：新增 `crystal-player-ui::i18n`（导航、Tooltip、Badge、设置、空状态与状态文案）及 `crystal-player-application::status_messages`（扫描摘要、收藏 / 历史、流媒体、取消加载、嵌入失败）；`SetLocale` 持久化设置并清除旧语言临时消息；英文扫描详情使用英文逗号/空格分隔
- 设置：`AppSettings`（语言 / 外观 / 自动·手动·随机连播）持久化到配置目录；渲染前安装 locale 与 theme；随机连播改用真实时间熵（修复 `Instant::now().elapsed()` 近似 0）
- 图标与标题栏：内嵌 Lucide SVG；自绘透明标题栏，字幕字形盒从 10px 调整为 16px（约 9.5px 有效字形），关闭键红底白图标；标题栏图标按钮命中区 46px
- 列表类型 / 缩略图：库行、历史、首页、队列均使用本地化音频 / 视频 / 流媒体 Badge（`QueueEntryView.is_stream` 新增）；队列行从库缓存补齐缩略图；`media_thumb` 改为 `ThumbSpec` 参数对象
- 视频缩略图：sidecar → lofty 嵌入图 → ffmpeg → Windows Shell (`IShellItemImageFactory`) 回退；Shell 结果写 24-bit BMP 缓存。启动时 slow lane 只为缺失缩略图的视频行调用 `update_thumbnail_path`，保留 title / duration；仓库测试验证只更新缩略图列
- 加载动画：`LoaderCircle` 通过 GPUI retained-scene `TimedTransformation::rotation` 旋转；真实 mpv 下用不可达 URL 验证过 spinner 持续旋转、居中及中文文案；视频 stage 加载期间隐藏 HWND，GPUI overlay 可见
- 验证安全性：`video_runtime_smoke` 不再把 `VideoHost` 挂到 `GetDesktopWindow()`，改用测试进程私有的隐藏离屏 popup 作为父窗口（Drop 时 `DestroyWindow`）；`check.ps1` 对真实冒烟进程增加进程树超时；UI smoke 改为手动 `-UiSmoke`，不随常规 `-MpvSmoke` 运行。经验教训见下

### 经验教训：Windows 真实 GPU 视频冒烟与 DWM 任务栏合成（2026-12-25）

- **现象**：任务栏窗口自身的 `PrintWindow` 能正常画出图标 / 搜索框，但屏幕没有合成它（任务栏不可见）；悬停任务栏出现黑块、反复刷新、`预览无法开始 / 重试`。重启 Explorer 无效；`Win+Ctrl+Shift+B` 重置显卡驱动可恢复。
- **排查**：事件日志记录 `video_runtime_smoke` 发生 Application Hang（Cross-process）；该测试原先将 `VideoHost` 挂到 `GetDesktopWindow()`，并使用 libmpv 的真实 `vo=gpu` 视频面。隐藏父窗口 + 进程树超时后，仍确认真实 GPU 视频面是本机 DWM 合成异常的触发源，不能仅归因于残留窗口。
- **规则**：`scripts/check.ps1 -MpvSmoke` 只跑无头 `vo=null` 的应用冒烟；真实 GPU 视频面 UI 冒烟必须显式手动 `pwsh -File .\scripts\check.ps1 -UiSmoke`，先保存工作，脚本给出黄色警告，保留隐藏离屏父窗口和进程树超时。默认质量门与 CI 不运行它。
- **恢复**：先保存工作，按 `Win+Ctrl+Shift+B` 重置显卡驱动；若任务栏恢复但仍有窗口抽影或其他 DWM 合成异常，按 `Win+L` 锁定后立即解锁（不关闭程序，安全桌面切换会重建 DWM 合成）；仍无效则注销 / 重启。实测单独重置显卡驱动后 DWM 仍有残留，锁定再解锁清掉了任务栏和 DWM 抽影；不要只重启 Explorer 就判断恢复。
- **根因复盘（2026-12-25）**：修复前的 UI 冒烟用 `GetDesktopWindow()` 作为 `VideoHost` 父窗口，并立刻 `ShowWindow` / `SetWindowPos(HWND_TOP, SWP_SHOWWINDOW)`，把真实 libmpv GPU 视频面作为可见子窗口直接挂到桌面；这是触发 DWM 缩略图 / 任务栏合成异常的原因。修复后测试使用进程私有离屏隐藏 popup 作为父窗口；重启电脑后复测 `pwsh -File .\scripts\check.ps1 -UiSmoke` 通过（1 test，约 0.52s），未再出现任务栏异常。
- **DeepSeek Harness 小黑块**：此前锁屏解锁后仍能看到，曾推断为独立现象；但重启后该黑块消失，修复后的 UI 冒烟也未使其复现。现在不再把它认定为独立的 DeepSeek Harness / Chromium 问题，更可能是同一轮 DWM 残余状态，只有重启 / 重新登录才完全恢复；若再次出现，先记录是否同时有任务栏合成异常，不要直接忽略。
- **背景记录**：对应强制规范见 [AGENTS.md](../AGENTS.md) §12.1；风险说明同步在 [README](../README.md)、[ARCHITECTURE](ARCHITECTURE.md)、[MEDIA_ENGINE](MEDIA_ENGINE.md)。

### 可靠性与维护性再整理（2026-12-25）

- 双 lane 会话：`session_queue_snapshot` 同时保存活跃与非活跃队列（活跃在前），恢复时按显式 lane 拆回（旧库 NULL 行回退扩展名分类）并重新选中当前项，避免切换音频 / 视频后重启丢失另一队列；新增双 lane 往返测试。
- `LoadDemo` 不再在加载前交换队列 lane：先在目标 lane 查找已有行，加载成功才切 lane；失败 / 取消不改变当前 lane 与选择，新增失败回滚与跨 lane 复用测试。
- `AppState` 新增 `queue.rs`（lane / queue views / 连播 / 重名标题）与 `session.rs`（队列持久化与恢复），`app_state.rs` 保持核心协调；`AppShell` 新增 `chrome.rs` 承载标题栏 / 外观解析，`render.rs` 只保留渲染主体。
- 本地化收敛：视频嵌入 / 宿主错误改由 `status_messages` 统一输出并用于 `poll_engine`，移除 UI 与 application 的重复实现；新增 `AppSettings` TOML 往返与旧配置缺省 `advance_mode` 测试。
- 体验优化：Library / History / Favorites / 首页最近播放 / Player·Playlist 队列 / Settings 增加纵向滚动与有界 `min_h(0)` flex 容器，长列表和窗口缩小时不再被裁切；Home / Settings / Playlist / Player / Library 主要文本按钮补 Active 按压反馈。
- 键盘导航：新增 `Alt+1`…`Alt+7` 页面跳转（首页 / 播放器 / 媒体库 / 播放列表 / 历史 / 收藏 / 设置）；从沉浸式全屏跳转到非 Player 页面时自动退出全屏。
- 双队列页签：Playlist 标题旁显示「音频队列 (n) / 视频队列 (n)」页签，`PlaybackCommand::SelectQueueLane` 只切换活动队列视图并持久化活动 lane；不加载媒体、不丢失另一队列。Next / Previous / Clear 跟随活动页签；当活动页签与正在播放媒体 lane 不同，EOF 自动连播暂不触发，避免在浏览另一队列时自动启动无关条目。
- 引擎确认 lane：未列扩展名的容器可能先进入音频队列；加载成功后若引擎报告视频轨，则把该行从音频 lane 移到视频 lane（移除重复、不丢其他队列项）并选中，队列 Badge 按 lane 显示视频；`PlaybackQueue::remove_by_source` 保持移除后的选择索引正确。会话快照显式记录 lane（`SessionQueueLane` + 0004 migration），旧库 NULL 行回退扩展名分类，重启不再误分。
- 设置保存失败反馈：`persist_settings` 现在返回 `PlaybackCommandError::Settings`，三类设置命令在内存中应用后若写盘失败，控制栏显示本地化的「设置已应用，但保存失败…重启后可能丢失」状态；`AppSettings::save_to` 可测试错误路径，日志仍保留。
- 队列编辑（第 1 项）：`PlaybackQueue` 新增 `remove` / `move_item` / `insert_at`，保持当前选择索引；`PlaybackCommand` 新增 `RemoveQueueIndex` / `MoveQueueIndex` / `PlayQueueIndexNext` / `QueueLibraryItem` / `QueueHistoryItem`。队列行有下一首播放 / 上移 / 下移 / 移除按钮，Library / Favorites / History 行有添加到队列 / 下一首播放按钮；命令成功后通过 `dispatch_playback` 保留成功状态消息，队列修改持久化。新增队列编辑与库/历史入队测试。
- 媒体库搜索 / 排序 / 筛选（第 2 项）：`LibraryEntryView` 增加 `duration_secs`；Library 工具栏新增点击聚焦搜索框（`CrystalPlayerSearch` 键盘上下文隔离全局播放快捷键）、全部/收藏筛选、默认/标题 A→Z/Z→A/时长升序/降序循环排序；标题显示可见/总数，无匹配有专属空状态。`LibrarySort` / `LibraryFilter` 与过滤/排序纯函数带单元测试；`AppShell` 保存查询、搜索模式、排序与筛选状态。
- 播放偏好与窗口持久化（第 3 项）：`AppSettings` 新增 `volume` / `is_muted` / `playback_speed` / `last_section` / `window_geometry` / `window_maximized`，旧配置缺省字段使用默认值；新增 `WindowGeometry` 与数值归一化。音量 / 静音 / 倍速命令同步内存设置；导航更新 last_section。`AppShell` 跟踪非最大化 bounds 并在窗口关闭 / Drop 时写盘；`startup.rs` 在打开窗口前按可用显示器 visible bounds clamp 恢复位置、大小与最大化状态。
- 扫描取消与进度（第 4 项）：scanner 新增 `ScanPhase` / `ScanProgress` / `scan_media_folder_with_progress`；枚举与 probe 循环检查 cooperative cancel，取消时 `inventory_complete=false`。`AppState` 共享 mutex 聚合最新进度、`CancelLibraryScan` 命令与 `scan_cancelling/scan_cancelled` 消息；`PlaybackSnapshot.scan_progress` 驱动 Library 阶段文字、processed/total 计数、进度条和取消按钮。新增 scanner 取消/progress 与 app 状态进度/取消完成测试。
- 剩余错误本地化（第 5 项）：`status_messages` 新增 `user_error` / `library_error_message` / `engine_runtime_error` / `engine_startup_notice` 与已知校验详情映射；`dispatch_playback`、pending load 完成/失败、AutoAdvance play 失败、扫描失败、启动库不可用、运行引擎错误、流媒体失败、Open Files 跳过详情统一使用本地化文案。UI 文件夹选择错误不再硬编码 `Folder picker failed`。新增中英文结构化错误映射测试；原始诊断仍进入 tracing 日志。
- 拖放 / 命令行 / 文件关联入口（第 6 项）：窗口根元素 `.on_drop(ExternalPaths)` → `AppShell::open_dropped_files` → `OpenPaths`；`main` 收集位置参数（忽略 `-` 开头 flag），`startup::startup_paths_from_args` 提供可测试纯函数，`AppShell::open_startup_paths` 在窗口创建后入队。OS 文件关联 / Open With 可使用命令行参数；真正的注册表关联注册、单实例转发留待 Phase 6 安装包处理。新增 CLI 参数解析测试与 README 用法。
- 视频扫描与视频库（第 7 项）：scanner 枚举改为 `has_openable_media_extension`，音频走 lofty，视频走 `probe_video_file`（stem 标题、fingerprint、sidecar/嵌入/ffmpeg/Shell 封面，时长未知）；视频与音频共用进度、取消、fingerprint 跳过与 prune 逻辑；Library 扫描后的视频行原生显示 Video Badge 并可按库内条目播放。新增 scanner/app 视频扫描测试并更新已知限制与 ADR 文档。
- 字幕与多音轨（第 8 项）：domain 新增 `MediaTrack` / `MediaTrackKind`；`MediaEngine` 新增 `tracks` / `select_audio_track` / `select_subtitle_track` / `add_subtitle_file`（默认不支持错误）。MockEngine 支持 `with_tracks` 测试夹具与选择 / 添加字幕；MpvEngine 缓存 `track-list`，worker 新增 SelectAudioTrack(aid) / SelectSubtitleTrack(sid 或 no) / AddSubtitleFile(sub-add select)；`PlaybackSnapshot.tracks` 驱动 Player 轨道按钮、关闭/循环字幕与加载字幕后端命令。新增 track 选择 / 外部字幕测试。
- 长列表虚拟化与无障碍（第 9 项）：Library / Favorites / Queue 从全量 `children` 迁移到 `uniform_list`（固定行高、可视窗口范围渲染，行高由首项测量；Library 字幕单行截断，Queue 行含 bottom margin）；History / Home 保留有界滚动。`icon_button`、Settings 外观图标、队列操作按钮、Library/Favorites/Queue 行区域新增 aria_label（tooltip 或标题）。后续补充主要按钮 Focus ring / Tab / Enter·Space 键盘激活；仍非全量手工 Tab 审计。
- 安装打包 / 诊断 / 数据管理（第 10 项）：新增受控 `scripts/package-windows.ps1`（release 构建、staging exe / resources / libmpv DLL、version.json / VERSION.txt / README.txt / SHA256SUMS.txt / zip，`-SkipBuild` / `-NoZip` / `-OutputDir` / `-MpvLibraryDir`）；新增 `docs/PACKAGING.md` 说明手动升级与当前边界。新增 application `diagnostics` 模块（版本 / 平台 / 数据目录 / 数据库 / 设置路径 + as_text），`APP_VERSION` 常量，Settings「数据与诊断」卡片（复制诊断信息到剪贴板、打开数据目录）。表单编译 / 打包脚本 smoke 已验证；正式安装器 / 签名 / 自动更新仍待后续。
- 后续优化：主要 UI 按钮补齐 Focus ring 与 Tab 聚焦（`.focusable().tab_stop(true).focus_visible(accent)`，GPUI 自动处理 Enter/Space 键盘点击）；诊断复制成功提示从 library_message 改为 status_message（Settings 页底部可见）。
- 后续优化：History 列表迁移到 `uniform_list`（`history-list`，行含底部间距、可选择区域 focusable 与 aria_label）；Home 最近播放仅展示 8 条无需虚拟化，文档已更正上限说明。
- 后续优化：新增全局轨道快捷键 `A`（音轨循环）与 `V`（字幕关闭 → 首条 → … → 关闭），绑定在 `CrystalPlayerShell` context；纯函数 `next_audio_track_id` / `next_subtitle_track_selection` 覆盖单音轨 no-op、循环与关闭逻辑。
- Demo 音频：`LoadDemo` 改为流式打开 `DEMO_MEDIA_URL`（`https://xephyrus.github.io/audio/Sia-Unstoppable.mp3`）并使用品牌封面，复用音频车道已有 URL 队列行；本地 `resolve_demo_media_path()` 仅保留给本地扫描 / 离线 Open Files / 测试夹具。失败提示移除旧的「本地 demo 文件缺失」专用分支，统一走本地化媒体加载错误。
- 体验版反馈修复：标题栏关闭按钮恢复透明正常态、仅 hover 变红；标题栏改用标准 Lucide `Minus` / `Square` / `Copy` / `X`；最大化 / 恢复通过 Win32 `IsZoomed` + `ShowWindowAsync` 实现闭环。视频舞台全屏切换 settle 显示 loading overlay；右下角全屏按钮及 native cutout 仅 hover 显示；native host / mpv 子窗口补 `WM_NCHITTEST` 透明与 `SWP_FRAMECHANGED` 让点击 / hover 穿透（恢复点击画面播放 / 暂停）。Library / History / Queue 行统一为全宽固定高度卡片（80 / 68px 含间距），操作按钮统一 32px，修复虚拟列表行无间隙、宽度不一致。
- 全屏按钮 hover 修复：按钮 `occlude` 会阻断祖先命中，group_hover 在指针进入按钮时失效（tooltip 可见但按钮透明）。改为 `AppShell::render` 用 `window.mouse_position()` 与 `video_host_bounds` 计算 `video_stage_hovered`，渲染全屏按钮透明度和 native cutout 都使用该权威状态；hover 回调仅负责唤醒重绘。
- 视频舞台彻底去除 native cutout：Win32 子 HWND 位于 GPUI 绘制层之上，区域挖洞必然露出底层背景并截断 GPUI Tooltip。已移除 `player-stage-fullscreen` 覆盖按钮、`video_stage_hovered` / `on_video_hover`、所有 `overlay_cutout` 使用（统一传 0，不设置窗口 region）；全屏按钮改为 GPUI 控制区的 `player-inline-fullscreen`，Tooltip 与其它控件同层。沉浸全屏使用 `F` / `Esc` 退出；loading overlay 与点击穿透保留。
- 全屏退出与按钮位置：全屏 / 退出全屏按钮在舞台控制条最右侧（音量百分比之后），尺寸与其它 `icon_button` 一致；沉浸全屏时控制条默认透明，悬停后恢复不透明。`Esc` 的 `ExitFullscreen` 绑定为全局 context，切换全屏后 `cx.focus_self(window)` 重新聚焦根 shell；`F` / `Esc` 与退出按钮三路均可退出。
- 沉浸控制条黑带最终修复：传输条改为绝对定位底部叠层，不再占据布局高度（解决 opacity 0 仍留下黑带的问题）；`immersive_chrome_visible` 成为权威状态，同时控制 GPUI 条透明度与 HWND 底部 100px cutout。指针在底部热区时显示条并临时 cutout，离开即撤销；全屏期间 progress pump 持续运行以便暂停时轮询鼠标位置。沉浸条容器背景透明，全屏 / 退出按钮保持传输条最右侧。
- Queue 标题重叠修复（仅 Queue / Player·Playlist 队列组件）：标题文字使用 min_w(0) + ellipsis，缩窄窗口时音频 / 视频 Tag 仍紧邻标题且不与 32px 操作按钮重叠。已回退 Library / History / Favorites 的标题 flex 与 overflow 改动，避免把 Tag 推向右端破坏原有布局。
- 沉浸控制条过渡重做（参考 CONTROL_BAR.md）：固定高度底部浮层 + overflow_hidden/occlude，bar 由可中断 spring（进入 320/32，退出 380/36，真实 dt clamp+4 子步）驱动 translate_y = 100px*(1-progress) 抬起/收回，内容透明度按 spring 值分段映射；native cutout 高度 = 100px*progress 使用同一 spring 值（不再固定 100px 或离散归零），揭示区域与控制条同帧展开/收起，修复黑底先出现、滞后消失。浮层 occlude 修复全屏点击倍速等控件同时触发舞台 TogglePlayPause 的问题；倍速文字改 FONT_CAPTION，高度 CONTROL_HIT=32px 与图标按钮一致。

- 品牌 / Toast / 缺失文件 / 截图封面 / 占位图 / 队列 tooltip（最新体验优化批次）：品牌标题改逐字冰蓝→深石板灰 `StyledText::with_highlights` 渐变并去除蓝色下划线；状态/错误改右上角 Toast 栈（错误 `CircleAlert` 红边、信息 `Info`，重复 `×N`、最多 3 条、overflow 计数、单条/全部关闭），AppState 增加 `status_is_error` 并移除底部 inline 红字；`MediaLibrary::remove_media_by_path` + `RemoveMediaByPath` 清理缺失文件（播放/恢复/ reveal 时），Library/Favorites 增加 FolderOpen reveal 按钮；`CaptureFrameAsCover` + `save_video_frame`（mpv `screenshot-to-file`）+ `prepare_video_capture_cover_path` + `SetThumbnail`，Player 添加 Camera 按钮；libmpv Seek 改 `absolute+exact` 并启用 `hr-seek=yes`；后续将误设的 `hr-seek-framedrop=no` 改回 `yes`，避免精确 Seek 时把目标前的中间帧画进 HWND 造成闪抖；生成 256px 透明 `thumb-video.png` / `thumb-audio.png` 用于无封面占位与 idle Player 200px 三角形 logo；队列缩略图 hover 显示截断到 56 字符的文件名 Tooltip。

- 第六批体验修复：视频时长探测（Windows Shell `PKEY_Media_Duration` + ffmpeg 回退 + 启动回填 duration=NULL 行，修复 AVI 等缺少时长）；媒体库手动移除条目（`RemoveLibraryItem`，Trash 按钮，不删磁盘文件且保留历史）；设置新增 `PlaybackAdvanceMode::Loop` 循环播放（队尾回第一项）；Library 搜索改 GPUI `EntityInputHandler`（IME 中文输入 / 组字 / 光标 / 选区 / Ctrl+A/C/X/V，移除 key_char 重复插入）；标题栏字标改回普通 `text_secondary()`，仅侧栏保留渐变；浅色模式新增 `on_accent()`、更深的 `LIGHT_ACCENT`/文本/边框 token，并调整浅色侧栏字标渐变。

### Phase 5 — 高级功能（规划）

- 字幕 / 多音轨基础切换已完成；字幕延迟 / 样式 / 字体选项、音轨延迟、均衡器、截图、可视化仍待做；跨平台视频 / Render API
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
