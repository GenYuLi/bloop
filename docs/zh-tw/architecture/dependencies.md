# 外部依賴（External Dependencies）

| Crate | 版本 | 用途 |
|---|---|---|
| `cpal` | 0.15 | 跨平台即時音訊 I/O |
| `symphonia` | 0.5 | 音訊檔案解碼（WAV/MP3/FLAC） |
| `mp3lame-encoder` | 0.2 | MP3 編碼（Encoding） |
| `serde` + `toml` | 1.x / 0.8 | TOML 設定檔解析 |
| `ratatui` + `crossterm` | 0.29 / 0.28 | 終端機 UI 渲染 |
| `winnow` | 0.6 | Parser combinators — **未使用**（列於 Cargo.toml 但程式碼中未引用） |
| `rustfft` | 6.2 | FFT 頻譜分析 |
| `rand` | 0.8 | 亂數產生 |
| `rayon` | 1.11 | 資料平行處理 |

## 音訊後端（Audio Backend）注意事項

- **Linux**：透過 `cpal` 使用 ALSA。建置時需要 `libasound2-dev`。
- **macOS**：透過 `cpal` 使用 CoreAudio。無需額外依賴。
- **Windows**：透過 `cpal` 使用 WASAPI。無需額外依賴。

## MP3 編碼（Encoding）

匯出 MP3 需要 LAME 函式庫：
- **Linux**：`sudo apt install libmp3lame-dev pkg-config`
- **macOS**：`brew install lame pkg-config`
- **Windows**：`vcpkg install mp3lame`（選用 — WAV 匯出始終可用）

> 🔗 更深入的依賴分析，請參閱 [withers_doc/09 架構文件](../../../withers_doc/09_架構文件_zh_tw.md)
