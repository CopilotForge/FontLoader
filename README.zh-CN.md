# FontLoader

[English](README.md) | 简体中文

## 界面截图

![FontLoader 简体中文界面，显示三个已加载的字体文件](docs/screenshots/fontloader-zh-CN.jpg)

## 项目特色

- 轻量化 Windows 桌面应用，专注于临时字体加载。
- 支持拖拽导入 `.ttf`、`.otf` 和 `.ttc` 字体文件。
- 支持批量导入和批量卸载，也可以搜索、选择并单独管理字体。
- 基于 Windows 会话级字体 API，字体无需复制到系统字体目录或永久安装。
- 支持恢复上次保存的字体列表，并在退出前自动卸载由 FontLoader 管理的字体。
- 支持自定义界面主字体和回退字体顺序。

FontLoader 通过 Windows 会话级字体 API 加载 `.ttf`、`.otf` 和 `.ttc` 文件。字体在当前会话中可供其他应用使用，不会复制到系统字体目录，也不会永久安装。

> 关闭窗口或从托盘菜单选择“卸载全部并退出”时，FontLoader 会先销毁 WebView 和托盘图标，再在后台静默卸载已加载字体。窗口和托盘图标消失后，进程可能短暂驻留，待卸载完成后自动退出。如果卸载失败，托盘图标和窗口会恢复，供你重试卸载或选择“仍然退出”。

## 下载

从 [GitHub 最新发行版](https://github.com/CopilotForge/FontLoader/releases/latest) 下载 `FontLoader.exe` 即可直接运行。需要 64 位 Windows 10 1803 或更高版本，或 64 位 Windows 11，并安装 Microsoft Edge WebView2 运行时。

## 开发环境

- Windows 10 1803 或更高版本，或 Windows 11（当前目标为 x64）。
- Node.js 和 pnpm `10.33.2`。
- Rust 工具链，以及 Tauri 2 所需的 Windows 开发环境。
- Microsoft Edge WebView2 Runtime。

## 快速开始

安装 JavaScript 依赖并启动桌面应用：

```powershell
pnpm install --frozen-lockfile
pnpm tauri dev
```

`pnpm tauri dev` 会根据 Tauri 配置自动启动 Vite 开发服务器并打开桌面应用。只启动前端开发服务器时，可以使用 `pnpm dev`，地址为 `http://localhost:1420`。

## 常用命令

| 命令 | 说明 |
| --- | --- |
| `pnpm install --frozen-lockfile` | 根据 pnpm 锁文件安装依赖。 |
| `pnpm dev` | 在 `1420` 端口启动 Vite 开发服务器。 |
| `pnpm tauri dev` | 以开发模式运行 Windows 桌面应用。 |
| `pnpm build` | 执行类型检查并将前端构建到 `dist/`。 |
| `pnpm test` | 运行 Vitest 测试套件。 |
| `pnpm tauri build --no-bundle` | 构建 release 可执行文件，不生成安装器。 |

release 可执行文件会输出到 Cargo 的 release 目标目录，通常为 `src-tauri/target/release/FontLoader.exe`。如果配置了 `CARGO_TARGET_DIR`，请到该目录下的 `release` 子目录查找。

## 使用方式

1. 打开 FontLoader，选择或拖拽导入一个或多个 `.ttf`、`.otf` 或 `.ttc` 文件。
2. 在列表中查看已加载字体，重复文件会自动跳过。每个字体族只显示一个名称，有英文名时优先显示英文。点击样式旁的按钮可复制显示的名称，也可用其他语言的名称搜索。TTC 按字体族分组，可展开查看其余字体族。
3. 使用搜索和选择控件查找字体，然后单独或批量卸载。批量操作会显示进度和结果摘要，有失败项时会列出详情。
4. 将窗口最小化到任务栏后，从任务栏恢复窗口或点击托盘图标，即可继续使用原有的搜索内容和字体勾选状态。
5. 点击窗口顶部的“加载上次字体”可重新加载已保存的字体文件。按钮上的数字表示可重新加载的文件数。退出时若有已加载的字体，当前列表会替换旧记录。即使卸载全部字体后再退出，旧记录和计数仍会保留。要清除记录，点击按钮旁的橡皮擦图标并确认。
6. 点击页眉的“界面字体设置”。本地字体可用字体族名称、字体全名或 PostScript 名指定，回退字体每行一个，按优先顺序排列。点击“保存”后立即生效，下次启动也会应用。要改回默认字体，点击“恢复默认”后再点击“保存”。

字体注册是临时的：FontLoader 不会复制字体文件、不修改注册表，也不提供永久字体安装。Windows 重启后，会话级字体注册会失效。

## 项目结构

```text
src/              Vue 3 和 TypeScript 前端
src-tauri/        Tauri 2 和 Rust 后端
```

后端使用 Win32 字体 API，并通过 `ttf-parser` 读取字体元数据；前端使用 Vue 3、Vite 和 TypeScript 构建。
