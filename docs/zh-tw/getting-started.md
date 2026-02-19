<!-- 翻譯自 ../getting-started.md -->

# 快速入門

## 系統需求

- **Rust** 1.85+（edition 2024）
- **平台**：Linux、macOS 或 Windows 10/11

### 平台相關依賴

| 平台 | 必要套件 | 選用（MP3 匯出） |
|------|----------|-------------------|
| Linux (Debian/Ubuntu) | `libasound2-dev`、`pkg-config` | `libmp3lame-dev` |
| macOS | —（內建 CoreAudio） | `lame`、`pkg-config`（透過 Homebrew） |
| Windows | —（內建 WASAPI） | `mp3lame`（透過 vcpkg） |

## 安裝

### Linux (Debian/Ubuntu)

```bash
sudo apt install libasound2-dev libmp3lame-dev pkg-config
git clone <repo-url> && cd bloop
cargo build --release
```

### macOS

```bash
brew install lame pkg-config
git clone <repo-url> && cd bloop
cargo build --release
```

### Windows

```bash
# Install Rust via https://rustup.rs
git clone <repo-url> && cd bloop
cargo build --release
```

如需 MP3 匯出支援，請參閱 [Windows 指南](../windows-guide.md)。

## 你的第一首歌曲

### 1. 播放內建示範曲

```bash
./target/release/bloop demo
```

### 2. 測試樂器（Instrument）

```bash
./target/release/bloop play guitar C4
./target/release/bloop play piano A4
./target/release/bloop play rain
```

### 3. 撰寫 .bloop 檔案

建立 `my_song.bloop`：

```
@tempo 120
@time 4/4

track melody guitar {
  C4:q E4:q G4:q C5:q |
  E5:h C5:h |
}

track bass bass {
  C2:w | G1:w |
}

track beat drums {
  K _ S _ K _ S _ |
  H H H H H H H H |
}
```

### 4. 播放

```bash
./target/release/bloop play my_song.bloop
```

### 5. 匯出為 WAV 或 MP3

```bash
./target/release/bloop export my_song.bloop -o my_song.wav
./target/release/bloop export my_song.bloop -o my_song.mp3
```

### 6. 啟動 TUI 編輯器（Terminal User Interface）

```bash
./target/release/bloop
```

按 `1`-`4` 切換視圖，`hjkl` 導覽，`Space` 播放/暫停。

## 常見問題

### Linux：「ALSA lib pcm.c: cannot open」

請確認已安裝 `libasound2-dev`，並且有音訊裝置的存取權限。

### macOS：lame 相關的建置錯誤

```bash
brew reinstall lame pkg-config
export PKG_CONFIG_PATH="/usr/local/opt/lame/lib/pkgconfig"
```

### Windows：請參閱 [Windows 指南](../windows-guide.md)
