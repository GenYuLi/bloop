# bloop

> 以 Rust 撰寫的物理建模音訊合成器

<p align="center">
  <a href="https://genyuli.github.io/bloop/"><img src="https://img.shields.io/badge/%E2%96%B6%20%E6%92%AD%E6%94%BE-%E6%B1%9F%E6%B9%96%E8%A1%8C-2ea44f?style=for-the-badge" alt="在瀏覽器播放〈江湖行〉"></a>
  <a href="https://github.com/GenYuLi/bloop/raw/main/examples/jianghu_xing.mp3"><img src="https://img.shields.io/badge/%E2%AC%87%20%E4%B8%8B%E8%BC%89-MP3-0969da?style=for-the-badge" alt="下載〈江湖行〉（MP3）"></a>
  <br>
  <sub>〈江湖行〉：45 秒，三個撥弦聲部，全部由 bloop 運算產生。</sub>
</p>

[English](README.md)

Bloop 從物理模型生成聲音 — 沒有內建任何音訊取樣。
撥弦振動、敲擊薄膜、紊流氣流、氣泡共振，全部即時從第一原理運算。

## 功能特色

- **18+ 種樂器** — 原聲吉他、鋼琴、鼓組、小提琴、電吉他、4 種合成器預設、水滴、雨、風、4 種植被
- **物理建模合成** — Karplus-Strong、Commuted Waveguide、Modal Synthesis、Minnaert 共振、Poisson 過程雨聲、Kolmogorov 紊流
- **.bloop DSL** — 精簡的文字格式用於作曲
- **TOML 設定** — 結構化的替代方案，適合程式化產生歌曲
- **TUI 編輯器** — 終端介面的音序器，含鋼琴捲簾、混音器、參數編輯器
- **WAV/MP3 匯出** — 離線算繪輸出音訊檔案
- **音訊分析** — FFT 頻譜、基頻偵測、RMS 包絡、卷積
- **跨平台** — Linux、macOS、Windows

## 快速上手

```bash
# 安裝相依套件（Linux）
sudo apt install libasound2-dev libmp3lame-dev pkg-config

# 編譯
cargo build --release

# 播放示範曲
./target/release/bloop demo

# 測試樂器
./target/release/bloop play piano C4

# 啟動 TUI 編輯器
./target/release/bloop
```

## 安裝

### Linux (Debian/Ubuntu)

```bash
sudo apt install libasound2-dev libmp3lame-dev pkg-config
cargo build --release
```

### macOS

```bash
brew install lame pkg-config
cargo build --release
# CoreAudio 已內建，不需額外安裝音訊驅動
```

### Windows

```bash
# WASAPI 已內建，不需安裝音訊驅動
cargo build --release
```

Windows 上的 MP3 匯出需要透過 vcpkg 安裝 LAME，詳見 [Windows 指南](docs/windows-guide.md)。

## 使用方式

### 命令列

| 命令 | 說明 |
|------|------|
| `bloop` | 啟動 TUI 編輯器 |
| `bloop play song.bloop` | 播放 .bloop 歌曲 |
| `bloop play guitar C4` | 測試樂器 |
| `bloop demo` | 播放內建示範 |
| `bloop export song.bloop -o out.wav` | 匯出 WAV |
| `bloop export song.bloop -o out.mp3` | 匯出 MP3 |
| `bloop import file.wav` | 匯入並預覽音訊 |
| `bloop analyze file.wav fft` | 分析音訊 |

完整命令請參閱 [CLI 參考](docs/cli-reference.md)。

### TUI 編輯器

以 `bloop`（無引數）啟動。按 `1`-`4` 切換視圖：

| 視圖 | 按鍵 | 說明 |
|------|------|------|
| Timeline | `1` | 所有軌道的時間線總覽 |
| Piano Roll | `2` | 鋼琴捲簾式音符編輯 |
| Mixer | `3` | 軌道音量調整 |
| Instrument Panel | `4` | 樂器參數即時編輯 |

以 `hjkl`（Vim 風格）導航，`Space` 播放/暫停，`q` 離開。

**全域快捷鍵**

| 按鍵 | 功能 |
|------|------|
| `1` `2` `3` `4` | 切換視圖 |
| `?` | 開啟/關閉快捷鍵說明 |
| `Space` | 播放/暫停 |
| `Ctrl+S` | 停止播放（Instrument 模式下為儲存 preset） |
| `Ctrl+Q` / `q` | 退出 |

**Instrument Panel 快捷鍵**

| 按鍵 | 功能 |
|------|------|
| `j` `k` | 選擇參數 |
| `h` `l` | 微調參數值（1x step） |
| `H` `L` | 大幅調整（10x step） |
| `r` | 重設為預設值 |
| `p` | 即時預覽（播放 C4 音符） |
| `Tab` / `Shift+Tab` | 切換軌道 |
| `Ctrl+S` | 儲存 preset 為 TOML 檔 |

詳見 [TUI 指南](docs/tui-guide.md)。

### .bloop DSL

```
@tempo 140
@time 4/4

track melody piano {
  @param brightness 0.8
  C4:q E4:q G4:q C5:q |
  E5:h. _:e G4:e |
}

track bass bass {
  C2:w | G1:w |
}

track beat drums {
  [: K H S H :] x4
}
```

**音符語法**：`<音名><八度>:<時值>` — 如 `C4:q`（C4 四分音符）、`F#5:h`（F#5 二分音符）

**時值符號**：`w`=全音符、`h`=二分、`q`=四分、`e`=八分、`s`=十六分

**附點**：`q.`=1.5 拍、**三連音**：`qt`=2/3 拍、**延音線**：`h~q`=3 拍

**力度**：`C4:q@0.6`（指定值）、`C4:q!`（重音=1.0）、`C4:q~`（幽靈音=0.3）

**鼓組符號**：`K`=大鼓、`S`=小鼓、`H`=踩鈸、`O`=開踩鈸、`C`=銅鈸、`_`=休止

**重複**：`[: K H S H :] x4`（重複 4 次）

詳見 [DSL 語法參考](docs/dsl-syntax.md)。

### TOML 設定

```toml
tempo = 140
time_signature = "4/4"

[[tracks]]
name = "melody"
instrument = "piano"
volume = 0.8

[tracks.params]
brightness = 0.8

[[tracks.events]]
note = "C4"
beat = 0.0
duration = 1.0
velocity = 0.8
```

詳見 [TOML 設定參考](docs/toml-config.md)。

## 樂器一覽

### 旋律樂器

| 名稱 | 類型 | 合成技術 |
|------|------|----------|
| `guitar` | 原聲吉他 | Karplus-Strong 撥弦 |
| `piano` | 鋼琴 | Commuted Waveguide（4 音域、16 聲部） |
| `eguitar` | 電吉他 | KS + 拾音器 + 音箱 + 失真 |
| `violin` | 弓弦合奏 | 數位波導 + 摩擦力模型 |

### 合成器

| 名稱 | 類型 | 特色 |
|------|------|------|
| `synth` / `lead` | 合成器 Lead | 明亮有力（方波） |
| `bass` | 合成器 Bass | 深沈溫暖（鋸齒波） |
| `pad` | 合成器 Pad | 柔美緩慢（鋸齒 + 合唱 + 殘響） |
| `chiptune` | 8-bit 風格 | 尖銳復古（方波） |

### 打擊

| 名稱 | 類型 | 合成技術 |
|------|------|----------|
| `drums` | 鼓組 | Modal Synthesis（大鼓、小鼓、踩鈸、銅鈸） |

### 自然 / 環境音

| 名稱 | 類型 | 合成技術 |
|------|------|----------|
| `water` | 水滴 | Minnaert 氣泡共振 |
| `rain` | 雨聲 | Poisson 過程水滴集合 |
| `wind` | 風聲 | Kolmogorov 紊流模型 |
| `leaf` | 落葉 | 薄板 Modal Synthesis |
| `grass` | 草地風聲 | 高頻沙沙聲 |
| `leaves` | 樹葉風聲 | 中頻振顫 |
| `tree` | 大樹風聲 | 低頻呼嘯 |
| `banyan` | 榕樹風聲 | 全頻 + 風鳴聲 (Aeolian Tones) |

### 鼓組 MIDI 映射

| MIDI 音符 | 鼓 |
|-----------|-----|
| C2 (36) | 大鼓 (Kick) |
| D2 (38) | 小鼓 (Snare) |
| F#2 (42) | 踩鈸閉 (Hi-Hat Closed) |
| A#2 (46) | 踩鈸開 (Hi-Hat Open) |
| C#3 (49) | 銅鈸 (Crash Cymbal) |

## 範例

### 環境雨景

```
@tempo 60

track rain rain {
  @duration 16bars
}

track wind wind {
  @duration 16bars
}

track drops water {
  C5:w | E5:w | G5:w | C6:w |
}
```

### 搖滾樂段

```
@tempo 130

track riff eguitar {
  E3:e E3:e _:e E3:e _:e G3:e _:e A3:e |
  E3:e E3:e _:e E3:e _:e D4:e _:e C4:e |
}

track beat drums {
  [: K H S H K K S H :] x4
}
```

## 文件

- [快速上手](docs/getting-started.md)
- [CLI 參考](docs/cli-reference.md)
- [DSL 語法](docs/dsl-syntax.md)
- [TOML 設定](docs/toml-config.md)
- [TUI 指南](docs/tui-guide.md)
- [Windows 指南](docs/windows-guide.md)
- [架構文件](docs/architecture/overview.md)
- [合成原理](docs/synthesis/overview.md)
- [繁體中文詳細文件](withers_doc/)

完整文件索引請見 [docs/](docs/README.md)。

## 從原始碼編譯

```bash
# 需求：Rust 1.85+（edition 2024）
git clone <repo-url>
cd bloop

# Debug 編譯
cargo build

# Release 編譯（音訊工作建議使用）
cargo build --release

# 執行測試
cargo test
```

## 授權

MIT，詳見 [LICENSE](LICENSE)。

`examples/hopes_and_dreams.bloop` 是 Undertale 曲目〈Hopes and Dreams〉（Toby Fox 作曲）的同人改編。原曲的著作權屬於原作者，不在 MIT 授權範圍內。

取樣鋼琴 `salamander_piano`，以及 `bloop-phys` 裡鋼琴校準用的參考資料，使用 Alexander Holm 的 [Salamander Grand Piano V3](https://freepats.zenvoid.org/Piano/acoustic-grand-piano.html)，授權為 [CC BY 3.0](https://creativecommons.org/licenses/by/3.0/)。取樣本身不包含在這個 repo 內，可以用 `bloop-phys/tools/fetch_salamander.sh` 下載。
