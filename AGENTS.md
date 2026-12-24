# AGENTS.md

# Crystal Player - AI Agent Development Guidelines

> 本文件是 Crystal Player 项目的最高级别 AI 开发规范。
> 所有 AI 编程助手在参与本项目开发时，必须遵守本文件中的架构约束、编码规范、命名规范、UI 规范和工程要求。
>
> 项目定位：基于 Rust + GPUI + libmpv 构建的现代化跨平台桌面音视频播放器。

---

# 1. 项目基本信息

## 1.1 项目目标

开发一个基于 Rust 和 GPUI 的跨平台桌面音视频播放器，提供完整的本地音视频播放、媒体管理和播放体验。

核心目标：

- 支持常见音频、视频容器和编码格式。
- 支持本地音视频文件播放。
- 支持多音轨和多字幕。
- 支持播放列表和媒体库管理。
- 支持播放历史和断点续播。
- 支持倍速、音量、静音、全屏等播放控制。
- 支持硬件解码（取决于平台和解码器能力）。
- 支持 Windows、macOS、Linux。
- 提供现代化、一致性的桌面 UI。
- 保持代码结构清晰，方便长期维护和功能扩展。

## 1.2 技术栈

| 分类 | 技术 | 用途 |
|---|---|---|
| 编程语言 | Rust | 核心业务开发 |
| UI 框架 | GPUI | 桌面 UI |
| 媒体引擎 | libmpv | 音视频播放 |
| 媒体处理 | FFmpeg | 媒体探测、封面提取等 |
| 数据库 | SQLite | 媒体信息、历史、配置 |
| 数据序列化 | Serde | 数据序列化 |
| 异步任务 | Tokio / GPUI Task | 后台任务 |
| 日志 | tracing | 日志与诊断 |
| 错误处理 | thiserror / anyhow | 错误管理 |
| 配置文件 | TOML | 应用配置 |
| 构建管理 | Cargo Workspace | 多 Crate 管理 |

技术选型约束：

1. 优先使用现有技术栈，不随意替换核心依赖。
2. 不得为了实现简单功能引入大型第三方框架。
3. 引入新依赖前，必须评估维护状态、许可证、跨平台支持和依赖体积。
4. 不得同时引入多个媒体引擎承担重复的播放职责。
5. 所有新增依赖必须添加到合理的 Workspace 或 Crate 配置中。
6. 不得擅自升级 GPUI、libmpv 等核心依赖。
7. 依赖版本以当前项目 Cargo.lock 和 Cargo.toml 为准。

---

# 2. AI Agent 基本行为规范

## 2.1 开始任务前

在修改代码之前，必须：

1. 阅读项目根目录的 AGENTS.md。
2. 检查当前 Cargo Workspace 结构。
3. 阅读涉及模块的现有代码。
4. 理解现有类型、接口和调用关系。
5. 检查是否已经存在可以复用的实现。
6. 确认本次修改影响的模块范围。
7. 评估是否涉及架构、数据库或公共接口变更。

禁止：

- 不阅读现有代码就直接重写模块。
- 不理解现有架构就新增平行实现。
- 重复创建已有功能。
- 擅自删除已有功能。
- 擅自修改公共接口。
- 未经必要性评估就增加依赖。
- 为了满足个人编码偏好而大规模重构。

## 2.1.1 文本文件编码与 Shell（强制）

项目文本文件统一按 **UTF-8**（优先无 BOM）读写与提交，避免中文或其它非 ASCII 内容损坏。

必须遵守：

1. `.md` / `.rs` / `.toml` / `.ps1` / `.sql` 等文本资源一律 UTF-8；不得用错误代码页另存覆盖。
2. **能使用 PowerShell 7（`pwsh`）时优先使用 `pwsh`**，不要默认用 Windows PowerShell 5.1（`powershell.exe`）。仅在环境确实没有 `pwsh` 时再回退。
3. 在 Windows 上尤其注意：默认控制台 / Windows PowerShell 5.1 的代码页常不是 UTF-8；批量替换或脚本改写整文件时必须显式指定 UTF-8，或改用精确补丁。
4. 批量重命名、全局替换后抽查含中文的段落，确认无 `U+FFFD` 或成片乱码。
5. 发现编码已损坏时：停止继续批量改写；恢复或按规范重写该文件后再继续。

## 2.2 开发原则

遵循以下优先级：

1. 正确性优先于代码简洁性。
2. 可维护性优先于短期开发速度。
3. 复用现有架构优先于重新设计。
4. 明确职责优先于过度抽象。
5. 稳定性优先于不必要的技术创新。
6. 用户体验优先于纯技术实现便利。
7. 跨平台兼容性必须纳入设计考虑。

## 2.3 修改代码的要求

每次修改必须：

- 尽量控制修改范围。
- 遵循现有代码风格。
- 保持模块职责清晰。
- 避免不必要的代码重复。
- 处理可能出现的错误。
- 考虑资源释放和生命周期。
- 考虑并发安全。
- 必要时补充测试。
- 必要时更新相关文档。

禁止：

- 使用大量临时变量掩盖复杂逻辑。
- 创建没有实际价值的抽象层。
- 将多个不相关的业务功能放进同一个文件。
- 使用全局可变状态解决模块通信问题。
- 忽略编译器和 Clippy 的有效警告。
- 提交未完成的 TODO 作为已实现功能。

## 2.4 完成任务后的反馈

每次完成开发任务后，必须说明：

1. 本次实现的功能。
2. 修改或新增的文件。
3. 关键实现方案。
4. 是否涉及架构调整。
5. 执行过的检查和测试。
6. 尚未解决的问题或已知限制。

不得声称执行过实际上没有执行的测试、构建或验证。

---

# 3. 项目架构规范

## 3.1 总体架构

采用 Cargo Workspace + 模块化单体架构。

项目采用四层职责划分：

- Presentation Layer：界面展示层。
- Application Layer：应用业务协调层。
- Domain Layer：领域模型层。
- Infrastructure Layer：基础设施层。

架构原则：

- UI 不直接操作数据库。
- UI 不直接操作 libmpv。
- Domain 不依赖 GPUI。
- Domain 不依赖具体媒体引擎。
- Application 不直接依赖具体数据库实现。
- Infrastructure 负责具体技术实现。
- 所有跨模块通信必须具有清晰的接口。

## 3.2 推荐目录结构

```text
crystal-player/
├── AGENTS.md
├── Cargo.toml
├── Cargo.lock
├── rust-toolchain.toml
├── rustfmt.toml
├── clippy.toml
│
├── docs/
│   ├── MAIN.md
│   ├── ARCHITECTURE.md
│   ├── UI_GUIDELINES.md
│   ├── MEDIA_ENGINE.md
│   └── decisions/
│
├── crates/
│   ├── crystal-player-app/
│   ├── crystal-player-ui/
│   ├── crystal-player-application/
│   ├── crystal-player-domain/
│   ├── crystal-player-engine/
│   ├── crystal-player-infrastructure/
│   └── crystal-player-common/
│
├── migrations/
├── resources/
├── tests/
└── scripts/
```

如果实际项目结构与上述结构存在差异，应优先遵循已经建立并验证的项目结构，不得为了匹配示例而进行不必要的目录迁移。

## 3.3 Crate 职责

### crystal-player-app

应用程序入口。

负责：

- GPUI 初始化。
- 应用启动。
- 窗口创建。
- 全局依赖装配。
- 应用生命周期管理。

禁止：

- 实现具体业务逻辑。
- 直接实现媒体播放功能。
- 承担复杂 UI 页面代码。

### crystal-player-ui

负责：

- GPUI 页面。
- UI 组件。
- 主题系统。
- 页面布局。
- 用户交互。
- 快捷键绑定。

禁止：

- 直接访问 SQLite。
- 直接调用 libmpv FFI。
- 直接处理复杂媒体业务。
- 在 UI 线程执行耗时操作。

### crystal-player-application

负责：

- 应用用例。
- 命令处理。
- 业务协调。
- 应用状态。
- 事件分发。
- 服务编排。

### crystal-player-domain

负责：

- 媒体领域模型。
- 播放领域模型。
- 播放列表。
- 媒体库。
- 字幕模型。
- 音轨模型。
- 业务规则。
- 领域错误。

禁止依赖 GPUI、SQLite、libmpv 等具体技术实现。

### crystal-player-engine

负责：

- MediaEngine 抽象。
- 媒体引擎管理。
- libmpv 适配。
- 播放命令。
- 播放事件。
- 引擎资源生命周期管理。

### crystal-player-infrastructure

负责：

- SQLite 数据访问。
- Repository 实现。
- 文件系统访问。
- 媒体文件扫描。
- 元数据提取。
- 缓存管理。
- 平台相关实现。

### crystal-player-common

负责真正跨模块复用的基础类型、常量和通用工具。

禁止将业务逻辑随意放入 common。

## 3.4 依赖方向

依赖关系必须保持清晰：

```text
crystal-player-app
    ├── crystal-player-ui
    └── crystal-player-application

crystal-player-ui
    └── crystal-player-application

crystal-player-application
    ├── crystal-player-domain
    └── crystal-player-engine

crystal-player-engine
    └── crystal-player-domain

crystal-player-infrastructure
    ├── crystal-player-domain
    └── crystal-player-engine

多个模块
    └── crystal-player-common
```

具体依赖应通过 Trait、构造函数或依赖注入完成。

禁止循环依赖。

---

# 4. Rust 编码规范

## 4.1 基础要求

统一使用 Rust 官方推荐编码风格。

必须遵守：

- 使用 rustfmt 格式化。
- 使用 Clippy 检查。
- 合理使用类型系统。
- 优先使用不可变变量。
- 避免不必要的 Clone。
- 优先使用借用而非复制。
- 避免过度使用 Arc 和 Mutex。
- 优先使用明确的返回类型。
- 避免过度复杂的泛型设计。
- 避免过长的函数和过大的模块。

## 4.2 命名规范

### 文件和目录

- Rust 源码文件与目录：统一使用 `snake_case`。
- **项目文档（`docs/` 下 Markdown、根目录规范文档）**：文件名统一使用 **大写字母**；单词之间用 `_` 连接，例如 `ARCHITECTURE.md`、`UI_GUIDELINES.md`、`MEDIA_ENGINE.md`。ADR 使用 `ADR-NNN-TITLE-WITH-DASHES.md` 且标题段为大写，例如 `ADR-001-MEDIA-ENGINE-SELECTION.md`。
- 资源图片等非文档资源仍按既有约定（如 kebab-case），不强制大写。

### Struct / Enum / Trait / Type Alias

使用 PascalCase。

### Function / Method / Variable

使用 snake_case。

### Constant / Static

使用 SCREAMING_SNAKE_CASE。

### 布尔变量

优先使用 `is_` / `has_` / `can_` / `should_` 前缀。

## 4.3 函数设计

每个函数应尽量只完成一个明确的职责。复杂逻辑拆分成职责明确的私有函数。

## 4.4 错误处理

统一使用：

- thiserror：模块级错误类型。
- anyhow：应用入口和顶层错误上下文。

禁止在正式业务逻辑中随意使用 unwrap() 和 expect()。

## 4.5 Unsafe 规范

Unsafe 代码必须严格控制，必须提供 Safety 注释，说明指针生命周期、所有权和线程安全约束。

## 4.6 注释和文档

公共 API 必须具有文档注释。注释重点解释为什么这样设计、边界条件和 Unsafe 约束。

---

# 5. GPUI UI 开发规范

## 5.1 基本原则

GPUI 是唯一的桌面 UI 框架。

禁止：

- 擅自引入其他桌面 UI 框架。
- 为了方便而将整个 UI 实现为 Web 页面。
- 直接在 View 中实现复杂业务逻辑。
- 在 UI 线程执行文件扫描和媒体解码。
- 在组件内部直接访问数据库。
- 直接在组件内部操作 libmpv 指针。

## 5.2 页面结构

```text
views/
├── home/
├── player/
├── library/
├── playlist/
├── history/
├── favorites/
└── settings/
```

## 5.3 组件规范

通用组件统一放在 `components/`。命名使用 PascalCase（如 `PlaybackControls`、`IconButton`）。

## 5.4 主题系统

所有颜色、尺寸、间距、圆角和字体必须通过 Design Tokens 管理。

```text
theme/
├── colors.rs
├── spacing.rs
├── typography.rs
├── radius.rs
├── sizes.rs
└── tokens.rs
```

深色主题基准：`BG_PRIMARY=#111318`，`ACCENT=#4F8CFF` 等（见 docs/UI_GUIDELINES.md）。

## 5.5 UI 交互规范

组件需考虑 Default / Hover / Active / Focused / Disabled / Loading。图标按钮提供 Tooltip；空列表提供 Empty State。

## 5.6 UI 状态管理

```text
AppState
├── NavigationState
├── PlaybackState
├── PlaylistState
├── LibraryState
└── SettingsState
```

GPUI 的 Entity、View 和 Context 只应出现在 UI 相关模块。

---

# 6. 音视频引擎规范

## 6.1 核心原则

项目采用 libmpv 作为主要播放引擎。FFmpeg 主要负责媒体探测、封面提取等。不得引入第二套播放引擎。

## 6.2 引擎抽象

所有播放操作必须通过统一 `MediaEngine` 接口。具体接口以 `crates/crystal-player-engine` 为准。

## 6.3 媒体引擎与 UI 解耦

媒体引擎必须运行在独立工作线程或经过验证的后台环境。UI 发送命令，接收事件更新状态。

## 6.4 播放状态

使用 `PlaybackState` 枚举，不要用多个布尔值拼凑矛盾状态。

## 6.5 播放事件

统一使用 `PlayerEvent`。进度等高频事件必须节流。

## 6.6 视频渲染

GPUI 与 libmpv 的视频渲染需要独立适配层与 ADR 验证，禁止假设普通 Image 组件可承担高性能视频。

## 6.7 格式兼容性

不得只通过扩展名判断可播放性。

---

# 7. 并发和异步规范

| 线程 | 职责 |
|---|---|
| UI Thread | GPUI 界面和交互 |
| Media Thread | 媒体引擎控制 |
| Scanner Thread | 文件扫描 |
| Database Worker | 数据库读写 |
| Background Tasks | 封面、元数据和缓存 |

不允许 UI 线程执行阻塞式操作。优先消息通信。不得假设 Tokio Runtime 与 GPUI Executor 可随意混用。

---

# 8. 数据库规范

使用 SQLite。表名 snake_case 复数。时间 UTC 时间戳，进度毫秒。Schema 变更必须 Migration。禁止 UI 直接写 SQL。

---

# 9. 日志规范

统一使用 tracing。禁止用 println! / eprintln! 代替正式日志。

---

# 10. 测试规范

核心领域逻辑必须有单元测试。测试命名描述行为，例如 `should_reject_invalid_volume`。

---

# 11. Git 规范

分支：`main` / `develop` / `feature/*` / `fix/*` / `refactor/*` / `release/*` / `hotfix/*`。

提交：Conventional Commits，例如 `feat(player): add playback speed control`。

---

# 12. 代码检查与构建规范

```bash
cargo fmt --all -- --check
cargo check --workspace --all-targets
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
```

本地可用 `pwsh -File .\scripts\check.ps1`。

远程 CI 使用 GitHub Actions（`.github/workflows/ci.yml`）：`fmt` 与编译检查并行；Clippy 与 Test 在同一 job 内顺序执行并启用 Cargo 缓存以复用 `target/`。CI 使用 `--locked`，提交前保持 `Cargo.lock` 与清单一致。

### 12.1 Windows 真实 GPU 视频冒烟与 DWM（经验教训）

- `scripts/check.ps1 -MpvSmoke` 只允许运行无头 `vo=null` 的应用冒烟；不得把打开真实 GPU 视频面的 UI 嵌入冒烟加入默认质量门或自动验证流程。
- `video_runtime_smoke` 只能通过显式手动 `pwsh -File .\scripts\check.ps1 -UiSmoke` 运行；运行前必须提示先保存工作并告知可能触发 Windows DWM / 任务栏异常。测试必须使用进程私有的隐藏或离屏父窗口，不得挂到 `GetDesktopWindow()`，真实冒烟必须带进程树超时。
- 已观察到的故障：Windows 任务栏窗口自身的 `PrintWindow` 内容正常，但屏幕没有合成它（任务栏不可见 / 透明）；悬停时出现黑块、闪烁刷新或“预览无法开始”，重启 Explorer 可能无效。这是真实 GPU 视频面触发 DWM 缩略图 / 任务栏合成异常的表现。
- 恢复优先级：先保存工作，按 `Win+Ctrl+Shift+B` 重置显卡驱动；若任务栏恢复但仍有窗口抽影或其他 DWM 合成残留，按 `Win+L` 锁定后立即解锁（不关闭程序，安全桌面切换会重建 DWM 合成）；仍无效则注销并重新登录或重启。不要把这种情况误判为普通 Explorer 窗口残留。
- **根因复盘**：修复前的 `video_runtime_smoke` 使用 `GetDesktopWindow()` 作为 `VideoHost` 父窗口，并立刻 `ShowWindow` / `SetWindowPos(HWND_TOP, SWP_SHOWWINDOW)`，把带真实 libmpv GPU 视频面的可见子窗口直接挂到桌面合成层；这会使 DWM 缩略图 / 任务栏合成异常。修复后父窗口改为测试进程私有的离屏隐藏 popup（`-32000, -32000`, `WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE`）并在 Drop 时销毁。`2026-12-25` 重启后复测 `-UiSmoke` 通过（1 test，约 0.52s），未再出现任务栏异常。排查 / 修改该测试时必须保留私有父窗口，禁止再挂到 `GetDesktopWindow()` 或任何可见桌面窗口。
- **关于 DeepSeek Harness 小黑块**：此前锁定解锁恢复 DWM 后仍观察到最小化 DeepSeek Harness 出现小黑块，当时推断为独立问题；但 `2026-12-25` 重启后该现象消失，且在修复后的 GPU UI 冒烟后未复现。因此**不再把它认定为独立的 DeepSeek Harness / Chromium 问题**；它更可能是同一轮 DWM 残余状态，需要通过重启 / 重新登录彻底恢复。若再次出现，先记录是否伴随任务栏合成异常，不要直接当作独立问题忽略。
- 修改视频输出路径（`vo` / GPU API / HWND attach）时必须先小范围验证，禁止在用户桌面自动创建真实 GPU 视频面。

---

# 13. 性能与资源管理规范

关注内存、CPU、GPU、音视频连续性与缓存上限。退出时必须释放引擎、GPU、任务与数据库连接。

---

# 14. 跨平台开发规范

目标：Windows、macOS、Linux。平台相关代码集中在 `platform/`，禁止散落 `cfg` 判断。

---

# 15. AI 开发时的禁止事项

1. 擅自改变技术栈。
2. 擅自替换 GPUI。
3. 擅自替换 libmpv。
4. 擅自引入第二套媒体播放引擎。
5. 大规模重构无关模块。
6. 删除已有功能。
7. 修改数据库结构但不提供 Migration。
8. 将业务逻辑写入 UI 组件。
9. 将 GPUI 类型暴露给 Domain。
10. 在 UI 线程执行阻塞操作。
11. 随意使用 Unsafe。
12. 忽略错误。
13. 使用虚假数据冒充真实媒体信息。
14. 伪造已经完成的功能。
15. 生成无法编译的示例代码并声称可以运行。
16. 未验证 API 就假设某个 GPUI 功能存在。
17. 为了满足个人偏好而引入复杂设计模式。
18. 修改用户已有的未提交代码。
19. 未经授权执行破坏性命令。
20. 提交包含密钥、密码或隐私数据的文件。

---

# 16. 新功能开发流程

需求分析 → 架构分析 → 设计实现 → 代码实现 → 测试验证 → 结果反馈。

---

# 17. 设计决策记录（ADR）

重要架构决策记录在 `docs/decisions/`，文件名使用大写字母，例如：

- `ADR-001-MEDIA-ENGINE-SELECTION.md`
- `ADR-002-VIDEO-RENDERING-STRATEGY.md`

---

# 18. 最终开发原则

1. 先理解项目，再修改代码。
2. 先考虑复用，再考虑新增。
3. 先明确职责，再编写实现。
4. 先保证正确，再考虑优化。
5. 保持模块独立，避免耦合。
6. UI 与业务逻辑分离。
7. 播放引擎与 UI 分离。
8. 统一命名、错误处理和日志。
9. 所有重要功能必须考虑异常情况。
10. 所有关键业务逻辑必须能够测试。
11. 不做没有实际价值的过度设计。
12. 不破坏已经稳定运行的功能。

**项目的核心目标不是追求复杂的架构，而是构建一个稳定、易维护、可扩展、跨平台的 Rust 音视频播放器。**
