# Crystal Player — Windows 打包与诊断

## 打包

前提：

- Windows x64 + Rust MSVC 工具链；
- 可用的 libmpv DLL 与 import library（见 [MEDIA_ENGINE.md](MEDIA_ENGINE.md)）；
- `pwsh` 7。

最简单：直接双击：

```text
scripts\package-windows.cmd
```

或在终端运行（无需任何参数）：

```powershell
.\scripts\package-windows.cmd
```

`package-windows.cmd` 只是 `package-windows.ps1` 的无参数入口；它自动调用 PowerShell 7，完成构建 / 清理 / staging / 压缩，交互运行时结束会暂停显示结果。

脚本会：

1. 执行 `setup-mpv-windows.ps1` 环境准备；
2. `cargo build -p crystal-player-app --release --features mpv`；
3. 自动查找 libmpv DLL（`MPV_LIBRARY_DIR` → PATH → `C:\Program Files\mpv` / `C:\mpv` / `%LOCALAPPDATA%\mpv` / `third_party\mpv`）；
4. 每次先安全清理 `dist/windows-x64/` 和旧版本 zip，避免残留旧文件；
5. 把 `CrystalPlayer.exe`、`resources/`（图标 / 图片 / demo WAV / audio README）和 `libmpv-2.dll` 等运行时 DLL 放入 `dist/windows-x64/`；
6. 生成 `version.json`、`VERSION.txt`、`README.txt`、`SHA256SUMS.txt`；
7. 默认生成 `dist/CrystalPlayer-<version>-windows-x64.zip`。

PowerShell 等价入口（同样无需参数）：

```powershell
pwsh -NoProfile -File .\scripts\package-windows.ps1
```

如果 libmpv 不在自动查找位置，才需要设置一次环境变量（之后可反复运行同一脚本）：

```powershell
$env:MPV_LIBRARY_DIR = "F:\yibase\libmpv"
.\scripts\package-windows.cmd
```

可选参数：

- `-SkipBuild`：复用 `target/release/crystal-player-app.exe`（适合验证打包脚本）；
- `-NoZip`：只生成目录，不生成压缩包和 SHA256 清单；
- `-OutputDir <dir>`：自定义 staging 目录（默认 `dist/windows-x64`）；
- `-MpvLibraryDir <dir>`：libmpv 运行时 DLL 所在目录（默认自动查找，无需手动传入）。

`dist/` 是本地构建产物，不提交到 Git；可选演示 MP3 不随包分发（体积 / 授权原因），见 `resources/audio/README.md`。

## 升级

当前没有联网自动更新服务器，升级采用手动替换发行目录 / zip 的方式：

- 保留 `%APPDATA%\crystal-player\` 下的 `settings.toml`、`crystal_player.db` 和封面缓存即可保留偏好、媒体库、历史、会话队列；
- 用新版本 `CrystalPlayer.exe`（以及必要的运行时 DLL）替换旧文件；
- 数据库 schema 变更由内嵌 migration 自动执行，不要手工删除数据库。

如未来接入自动更新，需要先确定版本清单托管、签名校验与回滚策略；本轮不伪造更新服务。

## 诊断

Settings →「数据与诊断」显示：

- 应用版本
- 数据目录
- 媒体库数据库路径

两个操作：

- **复制诊断信息**：把版本 / 平台 / 数据目录 / 数据库 / 设置路径复制到剪贴板（同时显示本地化状态提示）；
- **打开数据目录**：使用系统文件管理器 reveal 数据目录。

日志通过 tracing 输出到 stderr / 调试终端；可用 `RUST_LOG` 覆盖过滤器（例如 `RUST_LOG=debug`）。

## 当前边界

- 没有 MSI / NSIS 安装器、代码签名、自动更新和崩溃上传；
- Windows 文件关联注册留给安装器阶段，但应用已支持命令行文件参数（`--open <path>` / 位置路径）；
- 非 Windows 平台未提供打包脚本。
