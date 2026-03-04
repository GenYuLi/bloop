<!-- 翻譯自 ../dsl-syntax.md -->

# .bloop DSL 語法

`.bloop` 格式是一種用於譜寫音樂的文字領域特定語言（Domain-Specific Language）。

## 檔案結構

```
@tempo 120           # BPM（每分鐘拍數）
@time 4/4            # 拍號（Time Signature）

track melody guitar {
  @param feedback 0.9998
  C4:q D4:q E4:q G4:q |
}

track beat drums {
  K _ S _ K _ S _ |
}
```

## 全域指令

| 指令 | 範例 | 說明 |
|------|------|------|
| `@tempo` | `@tempo 120` | 每分鐘拍數（預設：120） |
| `@time` | `@time 4/4` | 拍號（分子/分母） |
| `@key` | `@key "A minor"` | 調號標籤（僅供標示用途） |
| `@swing` | `@swing 0.57` | 搖擺感：0.5 = 直拍，> 0.5 = 搖擺（例如 0.67 = 強搖擺） |

## 音軌定義

```
track <名稱> <樂器> {
  <指令與事件>
}
```

- `名稱`：音軌的任意識別名稱
- `樂器`：下方列出的樂器名稱之一

## 音軌指令

在音軌區塊內使用：

| 指令 | 範例 | 說明 |
|------|------|------|
| `@volume` | `@volume 0.7` | 音軌音量（0.0-1.0） |
| `@transpose` | `@transpose +2` | 半音偏移（+/- 整數） |
| `@duration` | `@duration 8bars` | 設定音軌長度（適用於環境音樂器） |
| `@default` | `@default q` | 設定後續無 `:時值` 音符的預設時值 |
| `@param` | `@param feedback 0.9998` | 在當前拍點設定樂器參數 |

`@duration` 接受 `Nbars`（例如 `8bars`）或 `Nbeats`（例如 `32beats`）格式。

`@default` 設定音符串中沒有 `:時值` 後綴的音符所使用的預設時值，可在音符串中任意位置出現，影響後續所有音符。

`@param` 放在音符串內時，會在所在拍點觸發計時的參數變更事件。可在音軌中多次使用以自動化樂器參數。

## 旋律音符（Note）

格式：`<音名><八度>:<時值>`

```
C4:q    # C 在第 4 八度，四分音符
E5:h    # E 在第 5 八度，二分音符
Bb3:w   # 降 B 在第 3 八度，全音符
F#4:e   # 升 F 在第 4 八度，八分音符
```

### 音名

`C`、`D`、`E`、`F`、`G`、`A`、`B`，可搭配變音記號：
- `#` = 升記號（例如 `F#4`）
- `b` = 降記號（例如 `Bb3`）

### 時值符號

| 符號 | 名稱 | 拍數 |
|------|------|------|
| `w` | 全音符（Whole Note） | 4.0 |
| `h` | 二分音符（Half Note） | 2.0 |
| `q` | 四分音符（Quarter Note） | 1.0 |
| `e` | 八分音符（Eighth Note） | 0.5 |
| `s` | 十六分音符（Sixteenth Note） | 0.25 |

### 附點音符

在時值後加上 `.` 可將時值乘以 1.5：

```
q.    # 附點四分音符 = 1.5 拍
h.    # 附點二分音符 = 3.0 拍
```

### 三連音

在時值後加上 `t` 可將時值乘以 2/3：

```
qt    # 四分三連音 = 0.667 拍
et    # 八分三連音 = 0.333 拍
```

### 數值時值

也可以直接用數字指定拍數：

```
C4:1.5    # 1.5 拍
E4:0.333  # 約等於八分三連音
```

### 連結線（Tie）

使用 `~` 連結多個時值：

```
C4:h~q    # C4 持續 2.0 + 1.0 = 3.0 拍
E4:w~h    # E4 持續 4.0 + 2.0 = 6.0 拍
```

## 休止符

使用 `_` 搭配時值：

```
_:q       # 四分休止符
_:h~q     # 休止 3 拍（使用連結線）
```

## 小節線

使用 `|` 作為視覺上的小節線分隔符。小節線不影響計時，但有助於提高可讀性。

## 力度（Velocity）

### 旋律音符

在時值後加上 `@<值>`、`!`（重音）或 `~`（幽靈音）：

```
C4:q@0.6    # 力度 0.6
C4:q!       # 重音（力度 1.0）
C4:q~       # 幽靈音（力度 0.3）
C4:q        # 預設力度（0.8）
```

### 鼓組事件

鼓組符號使用相同的後綴：

```
K!    # 重音大鼓（力度 1.0）
S~    # 幽靈小鼓（力度 0.3）
K@0.5 # 大鼓力度 0.5
H     # 預設踩鈸力度（0.7）
```

## 和弦（Chord）

使用和弦符號表示多音事件：

```
Cmaj:q      # C 大三和弦，四分音符
Am7:h       # A 小七和弦，二分音符
G7:q        # G 屬七和弦
```

## 反覆語法

使用 `[:` 和 `:]` 搭配可選的反覆次數：

```
[: K H S H :] x4    # 反覆 4 次
[: C4:q E4:q :]     # 反覆 2 次（預設）
[: K _ S _ :] x4 H H H H    # 反覆後接續
```

反覆可以巢狀使用。

## 鼓組事件

鼓組音軌使用單字元符號取代音名：

| 符號 | 鼓件 | 預設力度 |
|------|------|----------|
| `K` | 大鼓（Kick） | 0.9 |
| `S` | 小鼓（Snare） | 0.8 |
| `H` | 踩鈸（Hi-Hat，閉合） | 0.7 |
| `O` | 踩鈸（Hi-Hat，開放） | 0.7 |
| `C` | 碎音鈸（Crash Cymbal） | 0.8 |
| `_` | 休止 | — |

每個符號佔據一個節拍細分（由每小節的符號數量決定）。

### 鼓組 MIDI 對應

| MIDI 音符 | 鼓件 |
|-----------|------|
| C2 (36) | 大鼓 |
| D2 (38) | 小鼓 |
| F#2 (42) | 踩鈸（閉合） |
| A#2 (46) | 踩鈸（開放） |
| C#3 (49) | 碎音鈸 |

## 樂器名稱

| DSL 名稱 | 樂器 |
|----------|------|
| `guitar` / `acoustic_guitar` | 木吉他（KS + ModalBank 琴體） |
| `piano` | 鋼琴（Commuted Waveguide） |
| `drums` | 鼓組（Modal Synthesis） |
| `synth` / `lead` | 合成器主音（方波） |
| `bass` / `synth_bass` | 合成器低音（鋸齒波） |
| `pad` / `synth_pad` | 合成器鋪底音（鋸齒波 + 合唱效果） |
| `chiptune` / `chip` | 8-bit 晶片音樂（方波） |
| `eguitar` / `electric_guitar` | 電吉他（KS + 失真效果） |
| `violin` / `strings` / `bowed` | 弓弦樂合奏 |
| `water` / `water_drop` | 水滴（Minnaert） |
| `rain` | 雨聲（隨機分佈） |
| `wind` / `breeze` | 風聲（湍流模型） |
| `leaf` / `leaf_drop` | 雨滴落葉 |
| `grass` | 草地風聲 |
| `leaves` / `bush` | 樹葉/灌木風聲 |
| `tree` / `big_tree` | 大樹風聲 |
| `banyan` | 榕樹風聲（Aeolian Tones） |
| `sampler(<path>)` | 基於取樣的檔案播放 |
| `audio(<path>)` | 音訊檔案播放 |

## 表演技巧（Phase 2 新功能）

### 滑音（Portamento）與走音（Glissando）

使用 `~>`（平滑滑音）或 `->`（離散走音）在兩個音符之間滑動：

```
C4:q ~> E4:q    # 平滑 Portamento：音高從 C4 連續滑向 E4
C4:q -> E4:q    # 離散 Glissando：逐半音階梯狀滑向 E4
```

### 後置修飾詞

緊接在音符 token 後使用：

```
G4:q   bend(+2)            # 音符期間向上推弦 2 個半音
A4:h   vibrato(5.0, 25c)   # 5.0 Hz、±25 音分深度的顫音
C4:h   roll(16)            # 以十六分音符細分快速重複撥弦
A4:q   trill(B4)           # A4 與 B4 之間快速交替演奏
```

多個修飾詞可以串接：

```
A4:h   bend(+1.5)   vibrato(4.0, 15c)
```

### @param 漸變（自動化）

在指定時長內線性插值參數：

```
@param filter_cutoff 500 : 4beats   # 在 4 拍內漸變至 500
@param brightness 0.8 : 2bars       # 在 2 小節內漸變至 0.8
@param vibrato_depth 40 : q         # 在一個四分音符內完成漸變
```

時長格式：`Nbars`・`Nbeats`・任意時值符號（`q`、`h`、`w`、`e`、`s`）。

---

## 歌曲結構：段落與排列（Phase 2 新功能）

使用 `section` 和 `arrange` 區塊，透過可重複使用的段落來編排多段歌曲。

### 定義段落

```
section verse {
    track melody guitar {
        C4:q D4:q E4:q G4:q |
    }
    track beat drums {
        K _ S _ K _ S _ |
    }
}

section chorus {
    track melody guitar {
        E4:h G4:q E4:q |
    }
    track beat drums {
        K H S H K H S H |
    }
}
```

### 排列段落

```
arrange {
    verse x2
    chorus
    verse x2
    chorus x2
}
```

- 段落依序排列於時間軸上。
- `x N` 將段落重複 N 次（預設為 1 次）。
- **同名音軌**在不同段落中會合併為單一輸出音軌，事件自動偏移至正確的拍點位置。

---

## 常用 @param 範例

```
@param feedback 0.9998        # 吉他：弦振動回授係數
@param brightness 0.25        # 吉他/鋼琴：音色明亮度（0=暗沉溫暖，1=明亮）
@param output_gain 0.6        # 任何樂器：輸出音量
@param body_mix 0.0           # 吉他：0=電吉他，1=木吉他
@param pitch_bend +2.0        # 吉他：音高偏移（半音，±12）
@param vibrato_rate 5.0       # 吉他：顫音 LFO 頻率（Hz）
@param vibrato_depth 25.0     # 吉他：顫音深度（音分；100 音分 = 1 半音）
@param filter_cutoff 2000     # 合成器主音：低通濾波器截止頻率（Hz）
```

## 完整範例

```
@tempo 140
@time 4/4

track melody piano {
  @param brightness 0.8
  @volume 0.7
  C4:e E4:e G4:e C5:e | E5:q. C5:e |
  D5:e C5:e B4:e G4:e | A4:h. _:q |
}

track harmony pad {
  @param filter_cutoff 1500
  Cmaj:w | Cmaj:w |
  G7:w | Am7:w |
}

track bass bass {
  @transpose -12
  C3:q _:e C3:e _:q C3:q | E3:q _:e E3:e _:q E3:q |
  G2:q _:e G2:e _:q G2:q | A2:q _:e A2:e _:q A2:q |
}

track beat drums {
  [: K H S H K H S! H :] x4
}

track ambience rain {
  @duration 16bars
}
```
