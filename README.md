# ⚡ WinFlow

A fast, lightweight, and modern clipboard manager and desktop utilities companion for Windows built with **Tauri v2**, **Rust**, **React 19**, **Tailwind CSS**, and **shadcn/ui**.

![License](https://img.shields.io/badge/license-MIT-blue.svg)
![Platform](https://img.shields.io/badge/platform-Windows-0078D6.svg)
![RAM Footprint](https://img.shields.io/badge/RAM-~25MB-emerald.svg)

---

## ✨ Features

- 📋 **Text & Screenshot Capture**: Automatically listens to clipboard updates and stores plain/rich text, code blocks, URLs, and high-resolution screenshots.
- ✂️ **Snipping Tool (`Alt + S`)**: Capture **Region**, **Window**, or **Fullscreen** with optional `0s / 3s / 5s / 10s` delay timer, built-in annotations (Arrow, Box, Highlighter, Blur/Redact, Text), and **Copy / Save / Pin to Screen** actions.
- 🎨 **Screen Color Picker (`Alt + C`)**: Instant magnifying loupe that samples any pixel on your desktop and copies the `#HEX` code with one click.
- 🎨 **Color History Filter**: Dedicated color filter tab to quickly browse, review, and copy your captured palette colors.
- 📁 **File Explorer Right-Click Copy Names**: Context menu integration in Windows File Explorer to copy all file & folder names inside a directory or from a multi-selection (with a toggle for including/stripping file extensions).
- 🖼️ **Folder Covers**: Replace any Windows folder thumbnail with HD artwork (up to `1024×1024` via a native `IThumbnailProvider` COM extension) using custom image URLs, local files, or built-in IMDb movie poster search (no API key required) — supports single folders, multi-select bulk apply, and 1-click Reset.
- 🧩 **WinFlow Hub (Modular Launcher)**: Dedicated PowerToys-style Hub window to toggle modules On/Off, customize global shortcuts, and manage tools independently.
- 🌑 **Black Screen Mode**: Pure-black fullscreen overlay across all monitors with hidden cursor (press any key or click anywhere to exit).
- ⏱️ **Power / Shutdown Timer**: Schedule **Shutdown**, **Restart**, **Sleep**, **Lock**, or **Log Out** after a specific timespan (`H:M:S` or presets) or at a specific time of day, with **Graceful** and **Prevent system from going to sleep** options.
- 🔄 **Smart Deduplication & Reordering**: Re-copying an item moves it straight to the top of your history with a refreshed timestamp.
- ⚡ **Instant Paste on Click / Enter**: Selecting any card or pressing `Enter` automatically writes to clipboard, closes the palette, and simulates `Ctrl + V` into your active input field.
- 📌 **Recent & Pinned Tabs**: Dedicated tab for pinned snippets and persistent items that survive history clears and computer restarts.
- 🔍 **Sub-Filters & Search**: Fast search with filter chips for **All**, **Text**, **Colors**, and **Images**.
- 🎯 **Smart Caret / Input Field Anchoring**: Automatically opens docked above or below your active text box, with edge-clamping and instant click-outside auto-close.
- ⚙️ **Custom Multi-Shortcuts**: Configure multiple global shortcuts for opening the clipboard or color picker directly in Settings.
- 🚀 **Windows Auto-Start**: Runs silently in the system tray on Windows startup.
- 🔄 **In-App Auto Updates**: Built-in automatic updates directly from GitHub Releases.

---

## 🛠️ Tech Stack

- **Backend**: [Tauri v2](https://v2.tauri.app/) + [Rust](https://www.rust-lang.org/) (native Win32 API hooks & low memory footprint ~25MB)
- **Frontend**: [React 19](https://react.dev/) + [TypeScript](https://www.typescriptlang.org/) + [Vite](https://vitejs.dev/)
- **Styling**: [Tailwind CSS](https://tailwindcss.com/) (Dark Emerald Theme)
- **UI Components**: [shadcn/ui](https://ui.shadcn.com/) (`cmdk`, `tabs`, `badges`, `scroll-area`, `context-menu`, `lucide-react`)

---

## 🚀 Getting Started

### Prerequisites
- [Node.js](https://nodejs.org/) (v18+)
- [Rust & Cargo](https://www.rust-lang.org/tools/install) (MSVC toolchain)

### Installation & Development

```bash
# Clone the repository
git clone https://github.com/ramizmortada/WinFlow.git
cd WinFlow

# Install dependencies
npm install

# Run in desktop development mode
npm run tauri:dev
```

### Production Build

```bash
npm run tauri:build
```
The compiled executable and installer will be generated in `src-tauri/target/release/`.

---

## ⌨️ Keyboard Shortcuts

| Shortcut | Action |
| :--- | :--- |
| `Alt + V` | Open / Toggle WinFlow Clipboard anywhere |
| `Ctrl + Shift + S` | Open Snipping Tool |
| `Alt + C` | Open / Toggle Screen Color Picker |
| `↑` / `↓` | Navigate clipboard items |
| `Enter` | Paste selected item into active field |
| `Ctrl + P` | Pin / Unpin selected item |
| `Delete` | Remove selected item |
| `Esc` | Hide WinFlow / Exit Color Picker |
