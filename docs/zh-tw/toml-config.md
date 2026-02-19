<!-- 翻譯自 ../toml-config.md -->

# TOML 設定格式

Bloop 支援 TOML 作為 `.bloop` DSL 的替代方案來定義歌曲。TOML 更適合程式化產生，以及需要精確控制個別音符事件（Note Event）的場景。

## 歌曲結構

```toml
tempo = 120
time_signature = "4/4"

[[tracks]]
name = "Melody"
instrument = "guitar"
volume = 0.8

[tracks.params]
feedback = 0.9998
brightness = 0.7

[[tracks.events]]
note = "C4"
beat = 0.0
duration = 1.0
velocity = 0.8

[[tracks.events]]
note = "E4"
beat = 1.0
duration = 0.5
velocity = 0.7
```

## 頂層欄位

| 欄位 | 型別 | 預設值 | 說明 |
|------|------|--------|------|
| `tempo` | float | 120.0 | 每分鐘拍數（BPM） |
| `time_signature` | string | `"4/4"` | 拍號（Time Signature），格式為「分子/分母」 |

## 音軌欄位

| 欄位 | 型別 | 必填 | 說明 |
|------|------|------|------|
| `name` | string | 是 | 音軌識別名稱 |
| `instrument` | string | 是 | 樂器（Instrument）類型名稱 |
| `volume` | float | 1.0 | 音軌音量（0.0-1.0） |

## 音軌參數

`[tracks.params]` 區段用來設定樂器的專屬參數。可用參數取決於樂器類型（請參閱 TUI 中的樂器面板，或 [DSL 語法](dsl-syntax.md) 了解常用參數）。

```toml
[tracks.params]
feedback = 0.9998        # Guitar: string feedback
brightness = 0.7         # Guitar/Piano: tonal brightness
output_gain = 0.6        # Any: output volume
body_mix = 0.0           # Guitar: 0=electric, 1=acoustic
filter_cutoff = 2000     # SynthLead: LP filter cutoff (Hz)
```

## 音符事件

`[[tracks.events]]` 中的每個音符事件（Note Event）：

| 欄位 | 型別 | 必填 | 說明 |
|------|------|------|------|
| `note` | string | 是 | 音符名稱（例如 "C4"、"F#5"、"Bb3"） |
| `beat` | float | 是 | 從音軌起始算起的開始時間（以拍為單位） |
| `duration` | float | 是 | 持續時間（以拍為單位） |
| `velocity` | float | 0.8 | 音符力度（Velocity）（0.0-1.0） |

## TOML 中的鼓組事件

鼓組音軌使用 MIDI 音符名稱：

```toml
[[tracks]]
name = "Beat"
instrument = "drums"

[[tracks.events]]
note = "C2"        # Kick
beat = 0.0
duration = 0.5
velocity = 0.9

[[tracks.events]]
note = "D2"        # Snare
beat = 1.0
duration = 0.5
velocity = 0.8

[[tracks.events]]
note = "F#2"       # Hi-Hat
beat = 0.5
duration = 0.25
velocity = 0.7
```

## 預設檔

預設檔（Preset）用於儲存樂器參數快照。可透過 TUI 樂器面板中的 `Ctrl+S` 建立。

```toml
# preset_melody_guitar.toml
track = "melody"
instrument = "guitar"

[params]
feedback = 0.9998
brightness = 0.7
output_gain = 0.6
```

## 完整範例

```toml
tempo = 140
time_signature = "4/4"

[[tracks]]
name = "lead"
instrument = "piano"
volume = 0.7

[tracks.params]
brightness = 0.8

[[tracks.events]]
note = "C4"
beat = 0.0
duration = 0.5
velocity = 0.8

[[tracks.events]]
note = "E4"
beat = 0.5
duration = 0.5
velocity = 0.8

[[tracks.events]]
note = "G4"
beat = 1.0
duration = 0.5
velocity = 0.8

[[tracks.events]]
note = "C5"
beat = 1.5
duration = 0.5
velocity = 0.8

[[tracks]]
name = "bass"
instrument = "bass"
volume = 0.6

[[tracks.events]]
note = "C2"
beat = 0.0
duration = 4.0
velocity = 0.8

[[tracks]]
name = "beat"
instrument = "drums"

[[tracks.events]]
note = "C2"
beat = 0.0
duration = 0.5
velocity = 0.9

[[tracks.events]]
note = "D2"
beat = 1.0
duration = 0.5
velocity = 0.8

[[tracks.events]]
note = "F#2"
beat = 0.0
duration = 0.25
velocity = 0.7

[[tracks.events]]
note = "F#2"
beat = 0.5
duration = 0.25
velocity = 0.7

[[tracks.events]]
note = "F#2"
beat = 1.0
duration = 0.25
velocity = 0.7

[[tracks.events]]
note = "F#2"
beat = 1.5
duration = 0.25
velocity = 0.7
```
