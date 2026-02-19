<!-- 翻譯自 ../windows-guide.md -->

# Windows 指南

Bloop 可在 Windows 10/11 上以 WASAPI 音訊後端原生執行，無需額外的音訊驅動程式。

## 安裝 Rust

1. 從 https://rustup.rs 下載並執行 Rust 安裝程式
2. 依照提示安裝 MSVC 工具鏈（建議）
3. 安裝完成後重新啟動終端
4. 驗證安裝：`rustc --version`（應顯示 1.85.0 或更新版本）

## 建置 Bloop

```powershell
git clone <repo-url>
cd bloop
cargo build --release
```

二進位檔將位於 `target\release\bloop.exe`。

## 音訊後端（WASAPI）

Windows 透過 `cpal` crate 使用 WASAPI（Windows Audio Session API）。無需任何設定即可直接使用。

### 共享模式（預設）

Bloop 使用 WASAPI 共享模式（Shared Mode），允許多個應用程式同時播放音訊。取樣率（Sample Rate）由系統音訊設定決定（通常為 44.1 kHz 或 48 kHz）。

## MP3 匯出（選用）

WAV 匯出始終可用。若需 MP3 匯出，則需要 LAME 函式庫：

### 方法一：vcpkg

```powershell
# Install vcpkg if you don't have it
git clone https://github.com/microsoft/vcpkg.git
cd vcpkg
.\bootstrap-vcpkg.bat

# Install mp3lame
.\vcpkg install mp3lame:x64-windows

# Set environment for cargo to find it
$env:VCPKG_ROOT = "C:\path\to\vcpkg"
```

然後重新建置：`cargo build --release`

### 方法二：跳過 MP3

如果不需要 MP3 匯出，直接使用 WAV 即可：

```powershell
bloop export song.bloop -o output.wav
```

## 執行

```powershell
# From the project directory
.\target\release\bloop.exe

# Or add to PATH and use directly
bloop play song.bloop
bloop demo
```

## PowerShell 與 CMD

兩者皆可使用。建議使用 PowerShell，因其對 Unicode 的支援較佳（這對包含非 ASCII 字元的 `.bloop` 檔案很重要）。

在 PowerShell 中：
```powershell
.\target\release\bloop.exe play song.bloop
```

在 CMD 中：
```cmd
target\release\bloop.exe play song.bloop
```

## 常見問題

### 音訊裝置被佔用（獨佔模式）

如果其他應用程式以獨佔模式（Exclusive Mode）存取音訊裝置，Bloop 將無法播放。請關閉該應用程式，或將其切換為共享模式。

檢查方法：設定 > 系統 > 音效 > 輸出裝置內容 > 停用「允許應用程式取得獨佔控制權」。

### 首次執行時的防火牆警告

Windows Defender 可能會顯示網路存取警告。Bloop 不使用網路，您可以安全地拒絕網路存取。

### .bloop 檔案的 UTF-8 編碼

`.bloop` 檔案應以 UTF-8 編碼儲存。大多數現代編輯器（VS Code、Notepad++，甚至 Windows 記事本）預設皆為 UTF-8。

如果看到亂碼，請檢查檔案編碼：
- VS Code：右下角狀態列顯示編碼
- 記事本：另存新檔 > 編碼 > UTF-8

### TUI 顯示問題

如果 TUI 無法正確顯示：
- 使用 Windows Terminal（建議），而非傳統主控台
- 確認終端支援 256 色
- 嘗試調整視窗大小（最小約 80x24）

### WSL2 替代方案

如果在原生 Windows 上遇到建置問題，WSL2（Windows Subsystem for Linux）是極佳的替代方案：

```bash
# In WSL2 (Ubuntu)
sudo apt install libasound2-dev libmp3lame-dev pkg-config
cargo build --release
```

注意：WSL2 的音訊輸出需要透過 PulseAudio 或 PipeWire 橋接至 Windows 主機。建議使用原生 Windows 建置進行音訊播放。

## 效能注意事項

- 發行版建置（`cargo build --release`）比偵錯版建置快非常多。進行音訊工作時，請務必使用 `--release`。
- 在筆記型電腦上，請將電源計畫設為「高效能」，以避免 CPU 節流導致的音訊突波（Audio Glitch）。
