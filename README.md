# FontLoader

[English](README.md) | [简体中文](README.zh-CN.md)

## Screenshot

![FontLoader in English showing three loaded font files](docs/screenshots/fontloader-en.jpg)

## Highlights

- Lightweight Windows desktop utility focused on temporary font loading.
- Drag and drop `.ttf`, `.otf`, and `.ttc` files to import them.
- Import and unload fonts in batches, or search, select, and manage them individually.
- Load fonts for the current Windows session without copying them to the system font directory or installing them permanently.
- Restore the last saved font list and unload managed fonts automatically before exit.
- Customize the interface with a primary font and an ordered list of fallback fonts.

FontLoader loads `.ttf`, `.otf`, and `.ttc` files through the Windows session-level font API. Fonts become available to other applications during the current session without being copied to the system font directory or installed permanently.

> When you close the window or choose “Unload all and quit” from the tray menu, FontLoader destroys the WebView and removes its tray icon before silently unloading managed fonts in the background. The process may remain briefly after both disappear and exits automatically when cleanup finishes. If unloading fails, the tray icon and window return so you can retry or choose to exit anyway.

## Download

Download `FontLoader.exe` from the [latest GitHub release](https://github.com/CopilotForge/FontLoader/releases/latest) and run it directly. It requires 64-bit Windows 10 version 1803 or later, or Windows 11, and Microsoft Edge WebView2 Runtime.

## Development requirements

- Windows 10 version 1803 or later, or Windows 11 (currently targeting x64).
- Node.js and pnpm `10.33.2`.
- A Rust toolchain and the Windows prerequisites required by Tauri 2.
- Microsoft Edge WebView2 Runtime.

## Quick Start

Install the JavaScript dependencies and launch the desktop application:

```powershell
pnpm install --frozen-lockfile
pnpm tauri dev
```

`pnpm tauri dev` starts the Vite development server through the Tauri configuration and opens the desktop application. The frontend-only server can be started with `pnpm dev` at `http://localhost:1420`.

## Commands

| Command | Description |
| --- | --- |
| `pnpm install --frozen-lockfile` | Install dependencies from the pnpm lockfile. |
| `pnpm dev` | Start the Vite development server on port `1420`. |
| `pnpm tauri dev` | Run the Windows desktop application in development mode. |
| `pnpm build` | Type-check and build the frontend into `dist/`. |
| `pnpm test` | Run the Vitest test suite. |
| `pnpm tauri build --no-bundle` | Build a release executable without creating an installer bundle. |

The release executable is written to Cargo's release target directory, normally `src-tauri/target/release/FontLoader.exe`. If `CARGO_TARGET_DIR` is configured, use its `release` subdirectory instead.

## Usage

1. Open FontLoader and choose or drag in one or more `.ttf`, `.otf`, or `.ttc` files.
2. Review the loaded fonts in the list. Duplicate files are skipped. Each family shows one name, preferring English when available. Copy it with the button beside the style label. You can also search by localized family names. TTC collections group faces by family. Expand the list to view the remaining families.
3. Use search and selection controls to find fonts and unload them individually or in batches. Batch operations show progress and a summary, with details for any failures.
4. Minimize the window to the taskbar. Restore it from the taskbar or click the tray icon to continue with the same search text and checked fonts.
5. Click “Load last fonts” in the header to reload the saved files. The number on the button shows how many files are available to reload. Quitting with fonts loaded replaces the saved list with those files. If you unload every font before quitting, the previous list and count stay available. To clear them, click the eraser next to the button and confirm.
6. Click “Interface font settings” in the header. For local fonts, enter a family name, full font name, or PostScript name. List fallback fonts one per line in priority order. Click “Save” to apply your choices immediately and keep them for the next launch. To return to the default fonts, click “Restore defaults”, then “Save”.

Font registration is temporary: FontLoader does not copy font files, modify the registry, or provide permanent font installation. A restart of Windows removes the session-level registrations.

## Project Structure

```text
src/              Vue 3 and TypeScript frontend
src-tauri/        Tauri 2 and Rust backend
```

The backend uses Win32 font APIs and `ttf-parser` for font metadata. The frontend is built with Vue 3, Vite, and TypeScript.
