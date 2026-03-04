<!-- 翻譯自 ../cli-reference.md -->

# CLI 命令參考

## 摘要

```
bloop                                    啟動 TUI 編輯器
bloop play <file.bloop|file.toml>        播放歌曲檔案
bloop play <instrument> [note]           測試樂器
bloop play                               播放內建示範曲
bloop demo                               播放內建示範曲
bloop export <file> [-o output]          匯出為 WAV/MP3
bloop import <file>                      匯入並預覽音訊
bloop analyze <file> <mode> [param]      分析音訊檔案
bloop help                               顯示說明
```

## 命令

### `bloop`（無引數）

啟動 TUI（Terminal User Interface）編輯器。詳情請參閱 [TUI 指南](../tui-guide.md)。

### `bloop play`

即時播放音訊。

```bash
# 播放歌曲檔案
bloop play song.bloop
bloop play song.toml

# 播放內建示範曲
bloop play
bloop demo

# 測試單一樂器
bloop play guitar C4       # 吉他演奏 C4
bloop play piano A4        # 鋼琴演奏 A4
bloop play drums           # 鼓組節奏
bloop play rain            # 雨聲音景
```

每次樂器測試會產生一段 3 秒的音訊片段，儲存為 WAV 檔（`test_<instrument>.wav`），並透過預設音訊裝置播放。

**可用樂器：**

| 名稱 | 樂器 |
|------|------|
| `guitar` | 木吉他（Karplus-Strong） |
| `piano` | 鋼琴（Commuted Waveguide） |
| `drums` | 鼓組（Modal Synthesis） |
| `synth` / `lead` | 合成器主音（方波） |
| `bass` / `synth_bass` | 合成器低音（鋸齒波） |
| `pad` / `synth_pad` | 合成器鋪底音（鋸齒波 + 合唱效果） |
| `chiptune` / `chip` | 8-bit 晶片音樂（方波） |
| `eguitar` / `electric_guitar` | 電吉他（KS + 失真效果） |
| `violin` / `strings` / `bowed` | 弓弦樂合奏（Waveguide） |
| `water` / `water_drop` | 水滴（Minnaert） |
| `rain` | 雨聲（隨機 Poisson 分佈） |
| `wind` / `breeze` | 風聲（湍流模型） |
| `leaf` / `leaf_drop` | 雨滴落葉（薄板模態合成） |
| `grass` | 草地風聲 |
| `leaves` / `bush` | 樹葉/灌木風聲 |
| `tree` / `big_tree` | 大樹風聲 |
| `banyan` | 榕樹風聲（Aeolian Tones） |

### `bloop export`

將歌曲匯出為 WAV 或 MP3。

```bash
bloop export song.bloop                  # 匯出為 output.wav（預設）
bloop export song.bloop -o result.wav    # 匯出為指定的 WAV 檔
bloop export song.bloop -o result.mp3    # 匯出為 MP3
bloop export song.toml -o out.wav        # 也支援 TOML 檔案
```

輸出格式由副檔名決定（`.wav` 或 `.mp3`）。

### `bloop import`

匯入並預覽音訊檔案。

```bash
bloop import recording.wav     # 匯入 WAV
bloop import track.mp3         # 匯入 MP3
bloop import sample.flac       # 匯入 FLAC
```

顯示格式資訊（聲道數、取樣率（Sample Rate）、時長），並提供在 `.bloop` 檔案中引用該音訊的語法範例。

### `bloop analyze`

分析音訊檔案。

```bash
bloop analyze file.wav fft                # FFT 頻譜 -> CSV
bloop analyze file.wav fft 8192           # 指定 FFT 大小
bloop analyze file.wav pitch              # 基頻估計
bloop analyze file.wav rms                # RMS 響度包絡線
bloop analyze file.wav rms 2205           # 指定 RMS 視窗大小
bloop analyze file.wav diff               # 訊號微分 -> WAV
bloop analyze file.wav integrate          # 訊號積分 -> WAV
bloop analyze file.wav convolve           # 卷積混響 -> WAV
bloop analyze file.wav convolve 5.0       # 指定衰減時間（秒）
bloop analyze old.wav compare new.wav     # A/B 頻譜比較
```

**分析模式：**

| 模式 | 輸出 | 說明 |
|------|------|------|
| `fft` | CSV 檔案 | 頻譜分析（振幅 vs 頻率） |
| `pitch` | 終端機 | 估計的基頻（Hz） |
| `rms` | 終端機 | RMS 響度包絡線（Envelope）隨時間的變化 |
| `diff` | WAV 檔案 | 音訊訊號的一階導數 |
| `integrate` | WAV 檔案 | 音訊訊號的積分 |
| `convolve` | WAV 檔案 | 與合成混響（Reverb）脈衝響應的卷積（Convolution） |
| `compare` | 終端機 | A/B 比較：響度、亮度、頻率平衡、音高、衰減 |

### `bloop help`

列印說明摘要，包含可用的命令、樂器與分析模式。

```bash
bloop help
bloop --help
bloop -h
```
