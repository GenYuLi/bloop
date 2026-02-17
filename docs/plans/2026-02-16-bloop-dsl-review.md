# Review: `.bloop` DSL 格式改善建議

Date: 2026-02-16

## 概述

`.bloop` 是 bloop 專案的自定義文字 DSL，用來描述多軌音樂。目前的語法核心簡潔直覺，
但在實際使用上有多項限制，使得稍微複雜的音樂就難以表達。

本文件針對 parser（`src/dsl/parser.rs`）、音符系統（`src/sequencer/note.rs`）、
Track 結構（`src/sequencer/track.rs`）、TOML 格式（`src/dsl/config.rs`）、
以及三個範例檔做全面 review。

---

## 一、現行語法規格摘要

```
@tempo 120
@time 4/4

# 這是註解
track melody guitar {
    C4:q  D4:q  E4:q  G4:q  |
    A4:h  _:q   G4:e  E4:e  |
}

track beat drums {
    K _ S _ K _ S _ |
    H H H H H H H H |
}
```

### 支援的元素

| 元素 | 語法 | 說明 |
|------|------|------|
| 全域速度 | `@tempo 120` | f32，預設 120 |
| 拍號 | `@time 4/4` | 全域設一次 |
| 軌道定義 | `track <name> <instrument> { ... }` | 多行區塊 |
| 單音 | `C4:q`, `F#3:e`, `Bb5:h` | 音名+八度+時值 |
| 和弦 | `Cmaj:h`, `Am7:q` | 9 種和弦品質 |
| 休止符 | `_:q` | 同音符時值語法 |
| 小節線 | `\|` | 僅視覺用，parser 忽略 |
| 註解 | `# ...` | 行首或行內 |
| 鼓 | `K S H O C _` | 每 token = 八分音符 |

### 時值代碼

| 代碼 | 名稱 | 拍數 |
|------|------|------|
| `w` | 全音符 | 4.0 |
| `h` | 二分音符 | 2.0 |
| `q` | 四分音符 | 1.0 |
| `e` | 八分音符 | 0.5 |
| `s` | 十六分音符 | 0.25 |

### 支援的樂器（`InstrumentType::from_str`）

| DSL 名稱 | 類型 |
|-----------|------|
| `guitar` | 木吉他 (Karplus-Strong) |
| `piano` | 鋼琴 (Commuted Waveguide) |
| `drums` | 鼓組（固定八分音符網格） |
| `synth` / `synth_lead` / `lead` | 方波合成器 |
| `synth_bass` / `bass` | 鋸齒波 Bass |
| `synth_pad` / `pad` | Pad 合成器 |
| `synth_chip` / `chiptune` / `chip` | 8-bit 合成器 |
| `electric_guitar` / `eguitar` | 電吉他 |
| `violin` / `strings` / `bowed` | 弦樂合奏 |
| `water` / `rain` / `wind` / `leaf` / `grass` / `leaves` / `tree` / `banyan` | 自然聲響 |
| `sampler(<path>)` / `audiofile(<path>)` | 取樣/音檔播放 |

---

## 二、Bug

### BUG-1: 和弦八度寫死為 4（嚴重）

**位置**: `parser.rs:181`

```rust
else if let Some(notes) = chord_symbol_to_notes(chord_part, 4) {
```

`chord_symbol_to_notes` 的第二個參數 `octave` 永遠傳 `4`，意味著不論使用者寫
`Cmaj:h` 還是 `Ab:w`，和弦根音都是 octave 4。

但 `chord_symbol_to_notes` 函式（`note.rs:114`）本身設計是接受 octave 參數的，
呼叫端卻沒有從 chord symbol 裡解析出八度。

**影響**: 無法寫低音和弦（如 `C2maj:h`）或高音和弦。`hopes_and_dreams.bloop`
裡的 `Ab:w` pad 和弦全部在 octave 4，無法控制音域。

**修復方向**: 從 chord symbol 解析八度（如 `C3maj:h` → root octave 3），
若未指定則 fallback 到 4。

---

### BUG-2: 多行 track 解析的 brace 匹配脆弱

**位置**: `parser.rs:88-120`

```rust
for line in full_input.lines().skip(start_line) {
```

問題：
1. **重複掃描**: 外層 `parse_bloop` 逐行迭代，遇到 `track` 就呼叫
   `parse_track_block`，但 `parse_track_block` 從 `start_line` 重新掃描整個
   input，外層卻不知道 track block 跨了幾行，會重複處理 block 內的行。
   目前不會出錯，是因為 block 內的行都不匹配 `@tempo`、`@time`、`track` 開頭，
   但如果未來加新的 top-level directive 就可能出問題。

2. **不支援巢狀 brace**: 如果註解裡出現 `{` 或 `}`，parser 會提前截斷或誤判。

3. **第一行同時開閉 brace**: `track foo guitar { C4:q }` 只取 `{` 後 `}` 前的
   內容，但如果 `{` 後面沒空格就會把 `{C4:q` 黏在一起。

---

### BUG-3: track name 不能包含空格或特殊字元

**位置**: `parser.rs:63`

```rust
let parts: Vec<&str> = first_line.splitn(4, ' ').collect();
```

`splitn(4, ' ')` 把 `track my track guitar { ... }` 拆成
`["track", "my", "track", "guitar { ... }"]`，結果 name=`my`、instrument=`track`。

目前不算嚴重（track name 一般不會有空格），但應考慮更明確的 parsing。

---

## 三、功能缺失（按影響程度排序）

### MISS-1: 沒有力度控制（Critical）

音符力度寫死：單音 `0.8`、和弦 `0.7`（`parser.rs:176-177, 187`）。

**不能做的事**:
- Crescendo / diminuendo
- Accent（重音）
- Ghost note（鬼音，鼓特別需要）
- 任何動態變化

**建議語法**:
```
C4:q          # 預設 velocity 0.8
C4:q@0.6      # 指定 velocity
C4:q!         # accent = 1.0
C4:q~         # ghost = 0.3
```

鼓也應支援：
```
K _ s _ K _ S! _    # s=ghost snare, S!=accent snare
```

---

### MISS-2: 沒有附點音符和三連音（Critical）

目前 Duration 只有 5 種固定值（`note.rs:13-19`），`parse_duration_str` 只接受
單一字元（`parser.rs:250-256`）。

**不能做的事**:
- 附點四分音符（1.5 拍）— 極其常見
- 三連音（swing、waltz 節奏的基礎）
- 二連音、五連音等 tuplet

**建議語法**:
```
C4:q.         # 附點四分音符 = 1.5 拍
C4:h.         # 附點二分音符 = 3.0 拍
C4:qt         # 三連音四分音符 = 2/3 拍
C4:et         # 三連音八分音符 = 1/3 拍
```

或用數字直接指定拍數（escape hatch）：
```
C4:1.5        # 直接寫拍數
C4:0.333      # 三連音
```

---

### MISS-3: 沒有 repeat / loop 語法（High）

`hopes_and_dreams.bloop` 有 147 行，鼓的 bars 3-10 重複了四次完全相同的 pattern。
目前只能 copy-paste。

**建議語法**:
```
# 重複 4 次
[: K H S H K H S H | K H S H K K S H :] x4

# 或命名段落 + 引用
@section verse {
    K H S H K H S H | K H S H K K S H |
}
@play verse x4
```

---

### MISS-4: 鼓只有固定八分音符網格（High）

**位置**: `parser.rs:209`

```rust
let beat_step = 0.5; // Each drum token = eighth note by default
```

所有鼓 token 都是 0.5 拍。

**不能做的事**:
- 十六分音符 hi-hat (trap, funk 必備)
- 十六分音符 kick 連打
- 附點節奏（如 shuffle）
- 任何不在八分音符網格上的節奏

**建議**: 讓鼓也支援時值語法：
```
# 現行語法（保持向後相容，預設八分音符）
K _ S _ K _ S _

# 新語法：指定時值
K:s H:s H:s S:e K:s K:s S:e H:s    # 混合 16 分/8 分
```

---

### MISS-5: 沒有 track 級別參數（Medium）

Track struct 有 `volume` 和 `eq_gains` 欄位（`track.rs:74-77`），但 `.bloop`
parser 完全沒有解析這些。只有 TOML 格式支援 `volume`。

**建議語法**:
```
track melody guitar (vol=0.7, pan=-0.3) {
    ...
}

# 或用 directive
track melody guitar {
    @volume 0.7
    @pan -0.3
    @reverb 0.4
    C4:q D4:q E4:q G4:q |
}
```

---

### MISS-6: 沒有連結線 / Tie（Medium）

無法讓一個音符跨小節延續。例如一個三拍長的音（二分 + 四分）：

```
# 目前做不到，只能用最接近的 h (2拍) 或 w (4拍)
C4:h C4:q    # 這會觸發兩次 note_on，不是延音
```

**建議語法**:
```
C4:h~q        # tie: 二分 + 四分 = 3 拍，只觸發一次 note_on
C4:h~h~h      # 6 拍延音
```

---

### MISS-7: 沒有移調 / 轉位語法（Low）

和弦沒有轉位控制，只有 root position。也沒有全域移調。

**建議**:
```
Cmaj/E:h      # C major 第一轉位 (E 在最低)
@transpose +2  # 全軌升 2 個半音
```

---

### MISS-8: 自然聲響 track 的語法不合理（Low）

在 `nature.bloop` 中：
```
track wind_bg wind {
    C4:w  C4:w  C4:w  C4:w  |
}
```

Wind、Rain 等 ambient 樂器根本不使用音高，寫 `C4:w` 只是為了撐出時間長度。
這在語義上很不直覺。

**建議**: 為 ambient 類型提供簡化語法：
```
track wind_bg wind {
    @duration 8bars    # 持續 8 小節
    # 或
    @duration 32beats
}

# 若需要參數控制：
track wind_bg wind {
    @duration 8bars
    @intensity 0.6     # wind strength
    @gust 0.3          # gust probability
}
```

---

## 四、Parser 品質問題

### ERR-1: Error message 缺乏上下文

目前的 error 格式：
```
Line 5: invalid tempo value
Line 12: Unknown note or chord: 'Xmaj'
Unknown duration in: 'C4:x'
```

**問題**:
- 不顯示出錯的那一行原文
- 不提供「你是不是要寫…」的建議
- 有些 error 甚至沒有行號（`parse_melodic_events` 裡的 error 不包含行號）
- 鼓 pattern error 也沒有行號

**建議格式**:
```
Error at line 5: invalid tempo value
  |
5 | @tempo fast
  |        ^^^^ expected a number (e.g., @tempo 120)

Error at line 12, token 3: unknown chord quality 'Xmaj'
   |
12 |     C4:q D4:q Xmaj:h G4:q
   |               ^^^^ did you mean 'maj', 'min', or 'm7'?
```

---

### ERR-2: 一個錯誤就終止整個 track

`parse_melodic_events` 遇到第一個無法解析的 token 就 `return Err(...)`。
如果有 50 個音符的旋律，第 3 個打錯了，後面 47 個完全不會被 parse。

**建議**: 收集所有 error，最後一起回報，或至少提供 `--strict` / `--lenient` 模式。

---

### ERR-3: Duration 解析過於嚴格

**位置**: `parser.rs:250-256`

```rust
fn parse_duration_str(s: &str) -> Option<Duration> {
    if s.len() == 1 {
        Duration::from_char(s.chars().next()?)
    } else {
        None
    }
}
```

只接受剛好 1 個字元。這使得任何擴展（附點 `q.`、三連音 `qt`、數字 `1.5`）
都需要重寫這個函式。目前的實作完全沒有為擴展留空間。

---

### ERR-4: TOML config 的 hack 式 parsing

**位置**: `config.rs:66-77`

```rust
track.events = crate::dsl::parser::parse_bloop(&format!(
    "@tempo {}\ntrack tmp {} {{\n{}\n}}",
    tempo, tc.instrument, content
))
```

TOML config 裡的 notes/pattern 字串被包裝成假的 `.bloop` 字串再丟回 parser。
這意味著：
- 任何 `.bloop` parser 的 bug 都會影響 TOML
- Error message 的行號會是假 input 的行號，不是原始 TOML 的行號
- 無法在 TOML 裡使用 `.bloop` parser 不支援的語法

**建議**: 把 `parse_melodic_events` 和 `parse_drum_events` 提取為獨立的 public
函式，讓 TOML config 直接呼叫，不需要偽造完整的 `.bloop` input。

---

## 五、與其他格式的比較

### vs TOML（內建替代格式）

| 面向 | `.bloop` | `.toml` |
|------|----------|---------|
| 可讀性 | 好（像簡化樂譜） | 一般（結構化 config） |
| Track volume | 不支援 | 支援 |
| 音符語法 | 原生 | 借用 `.bloop` parser |
| 工具支援 | 無 | serde + IDE 支援 |
| 適合生成 | 不太適合 | 適合（程式生成 TOML 容易） |

### vs ABC Notation

ABC 是歷史最久的文字音樂記譜法：
```
X:1
T:Example
M:4/4
K:C
CDEF | GABc | c2 z2 |
```

`.bloop` 比 ABC 簡單但功能少很多。ABC 支援裝飾音、重複、多聲部、歌詞。
但 ABC 的語法對非音樂人來說比較難學。

### vs MML (Music Macro Language)

```
t120 l8 o4 cdefg4 a2 r4 g8e8
```

MML 更緊湊但可讀性差。`.bloop` 的 `C4:q` 格式在可讀性上勝出。

---

## 六、範例檔觀察

### `demo.bloop`（26 行）
- 簡單 demo，語法足夠應付
- 和弦 `Cmaj:h` 全部在 octave 4（受 BUG-1 影響，但 demo 剛好在 octave 4 所以不明顯）

### `nature.bloop`（29 行）
- Ambient 樂器被迫用 `C4:w C4:w` 撐時間長度，語義不合理
- Wind、grass、banyan 不使用音高，但語法強制寫音名

### `hopes_and_dreams.bloop`（147 行）
- 最能暴露問題的範例
- 鼓 pattern bars 3-10 重複 4 次 → 缺 repeat 語法導致冗長
- Electric guitar 有 10 行 `_:w |` 的靜音 → 缺 multi-bar rest 語法
- Pad 用和弦符號 `Ab:w`，全部被迫在 octave 4
- 沒有動態變化 — intro 和 climax 的力度完全相同
- 沒有 fade in/out 能力

---

## 七、改善優先順序

### Phase 1: 修正（不改語法）

| 項目 | 改動 | 影響範圍 |
|------|------|----------|
| BUG-1: 和弦八度 | parser.rs: 從 chord symbol 解析八度 | parser + note |
| ERR-4: TOML hack | 提取 `parse_melodic_events` / `parse_drum_events` 為 public | config.rs |
| ERR-1: Error 品質 | 加入行內容、token 位置、建議 | parser.rs |

### Phase 2: 核心語法擴充

| 項目 | 語法 | 改動範圍 |
|------|------|----------|
| MISS-1: Velocity | `C4:q@0.6` | parser + NoteEvent |
| MISS-2: 附點/三連音 | `C4:q.` / `C4:qt` / `C4:1.5` | Duration + parser |
| MISS-4: 鼓時值 | `K:s H:s S:e` | parse_drum_events |
| MISS-6: 連結線 | `C4:h~q` | parser + NoteEvent |
| MISS-5: Track 參數 | `track name inst (vol=0.7) { }` | parser + Track |

### Phase 3: 結構性擴充

| 項目 | 語法 | 改動範圍 |
|------|------|----------|
| MISS-3: Repeat | `[: ... :] x4` 或 `@section` / `@play` | parser (major) |
| MISS-8: Ambient 語法 | `@duration 8bars` | parser + player |
| MISS-7: 移調/轉位 | `@transpose +2`, `Cmaj/E:h` | parser + note |
| Multi-bar rest | `_:4w` 或 `_:16` (16 拍) | parser |

### Phase 4: Parser 架構

| 項目 | 說明 |
|------|------|
| 改為 two-pass parser | Pass 1: tokenize + 收集結構，Pass 2: 解析事件 |
| Error recovery | 收集所有 error 而非第一個就停 |
| Span tracking | 記錄每個 token 的 (line, col) 位置 |
| 向後相容 | 所有現有 `.bloop` 檔案在改善後仍可正常 parse |

---

## 八、建議的新語法範例（改善後）

```bloop
@tempo 170
@time 4/4

# 定義可重複的段落
@section verse_drums {
    K H S H K H S H | K H S H K:s K:s S H |
}

# Track 可帶參數
track lead synth (vol=0.85) {
    _:w | _:w |
    Ab4:e _:e C5:e Eb5:e | Db5:e C5:e Bb4:e Ab4:e |
    Ab4:e@0.6 _:e C5:e Eb5:e | F5:q. Eb5:e Db5:e C5:et C5:et C5:et |
}

track bass bass (vol=0.7) {
    Ab2:h Ab2:h | Eb2:h Eb2:h |
    [: Ab2:h Ab2:h | Eb2:h Eb2:h :] x3
}

track harmony pad (vol=0.6) {
    Ab3:w | Eb3:w |    # 和弦有八度控制
    Db3:w | Eb3:w |
}

track beat drums (vol=0.8) {
    _ _ _ _ H:s H:s H:s H:s H:s H:s H:s H:s |   # 16 分 hi-hat
    @play verse_drums x4
    K! H S~ H K K S H |   # accent kick, ghost snare
}

track wind_bg wind {
    @duration 18bars
    @intensity 0.5
}
```

---

## 九、結論

`.bloop` 的核心語法設計方向正確 — `C4:q` 的格式簡潔易懂，鼓的 `K S H` 符號
也很直覺。但目前的實作停留在 "能跑 demo" 的程度，缺少實際音樂創作需要的基本
功能（力度、附點、重複、track 參數）。

最大的問題是 **和弦八度的 bug** 和 **鼓的固定網格**，這兩個直接影響了音樂的
正確性和表達能力。

建議按 Phase 1 → 2 → 3 → 4 的順序逐步改善，每個 phase 都保持向後相容。
