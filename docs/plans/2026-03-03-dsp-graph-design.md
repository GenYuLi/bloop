# Bloop 2.0 設計文件：DSP Graph + DSL 重構 + DDSP

> 日期：2026-03-03
> 狀態：設計定案，待實作規劃
> 語言：繁體中文

---

## 目錄

1. [願景與目標](#1-願景與目標)
2. [決策紀錄](#2-決策紀錄)
3. [DSP 基礎概念](#3-dsp-基礎概念)
4. [DSP Graph 架構](#4-dsp-graph-架構)
5. [Sequencer 重構：TrackEvent](#5-sequencer-重構trackevent)
6. [DSL 全面重新設計](#6-dsl-全面重新設計)
7. [TUI 視覺化設計](#7-tui-視覺化設計)
8. [DDSP 設計](#8-ddsp-設計)
9. [人聲合成（預留）](#9-人聲合成預留)
10. [通往 Pianoteq 級別的路線](#10-通往-pianoteq-級別的路線)
11. [向下相容性與遷移策略](#11-向下相容性與遷移策略)
12. [Phase 路線圖](#12-phase-路線圖)
13. [音樂 DSL 生態比較](#13-音樂-dsl-生態比較)

---

## 1. 願景與目標

Bloop 2.0 要從「帶 18 個固定樂器的物理建模合成器」進化成「可自由組裝合成器的音樂創作平台」。

### 三大功能

1. **Modular DSP Graph（Phase 1）**：像 Pure Data 一樣用節點連線組裝合成器，在 runtime 自由接線。使用者不需要寫 Rust 就能設計新音色。

2. **DSL 全面重構（Phase 2）**：作曲語法加入時值繼承、段落結構（section/arrange）、演奏技法（滑音/顫音/滾音/推弦）、中途參數改變，為人聲預留歌詞語法。

3. **DDSP 神經網路合成（Phase 3）**：用 PyTorch 訓練模型學習真實樂器音色，在 Rust 端用 burn + wgpu 即時推論。長期目標包括 AI 人聲合成。

### 定位

加入 DSP Graph 和 DDSP 後，Bloop 將是市面上唯一同時做到：

- 物理建模合成（像 FAUST / Pure Data）
- 人類可讀的作曲語法（像 ABC notation）
- 終端機視覺化編輯（像 tracker）
- 全部自包含在一個檔案裡（像 MOD/XM）
- 可從真實錄音學習音色（像 DDSP）

---

## 2. 決策紀錄

| 項目 | 決策 | 理由 |
|------|------|------|
| 使用者介面 | Rust API + DSL 語法 + TUI 視覺化 | 全套支援，從程式碼到文字到視覺 |
| 樂器遷移 | 漸進式 — 舊樂器不動，Graph 作為新 InstrumentType | 降低風險，100% 向下相容 |
| DDSP Training | PyTorch + MPS (Apple Metal) | 生態最成熟，DDSP 有現成實作 |
| DDSP Inference | burn + wgpu (Metal/Vulkan) | 全 Rust，不需 C++ dependency |
| Node 粒度 | 混合 — 支援巢狀 SubGraph | 粗細都支援，像 Pd 的 subpatch |
| Graph 執行模型 | Interpreted（拓撲排序 + 逐節點執行） | 最直覺、runtime 可改圖、TUI 好做 |
| Signal rate | Control rate + Audio rate 分開 | 省 CPU 64 倍，跟 Pd/FAUST 一致 |
| DSL 路線 | 路線 C：全面重新設計 | 反正要大改 parser，一次到位。預留人聲語法 |
| 向下相容 | 100% 相容 — 新語法全是純加法 | 現有 .bloop 檔案零修改可用 |

---

## 3. DSP 基礎概念

### 3.1 聲音在 DSP 中的資料流動

DSP 處理不是卷積，不是 FFT。在即時合成中，每個元件做的就是：

**接收一個浮點數，做幾次乘法加法，輸出一個浮點數。**

各 DSP 元件的實際操作：

| 元件 | 輸入 | 數學操作 | 輸出 | 內部狀態 |
|------|------|---------|------|---------|
| Oscillator | （無） | `sin(phase); phase += freq/sr` | f32 | phase 累加器 |
| NoiseGen | （無） | `random_f32()` | f32 | 亂數種子 |
| OnePole | f32 | `a × input + b × prev_output` | f32 | prev_output |
| BiquadFilter | f32 | `b0×in + b1×x1 + b2×x2 - a1×y1 - a2×y2` | f32 | x1, x2, y1, y2 |
| DelayLine | 寫入 f32 | 環形 buffer 讀寫 | f32 | N 個之前的值 |
| ADSR | （無） | 根據 attack/decay/sustain/release 階段算值 | f32 (0~1) | 階段 + 時間 |
| Gain | f32 | `input × gain` | f32 | 無 |

吉他的完整信號流（逐 sample）：

```
delay_line.read()       → 0.312      (讀出之前存的值)
     │
     ▼
KS average              → 0.287      (0.55 × 0.312 + 0.45 × prev)
     │
     ▼
OnePole damping         → 0.279      (0.95 × 0.287 + 0.05 × prev)
     │
     ▼
× feedback (0.9997)     → 0.2789
     │
     ▼
delay_line.write(0.2789)             存回去供下次讀取
     │
     ▼
× output_gain (0.5)     → 0.156      最終輸出
```

### 3.2 為什麼不用卷積

卷積：`output[t] = Σ(input[t-k] × kernel[k]) for k = 0..N`，如果 N=1000 則每個 sample 要 1000 次乘法。

IIR filter（BiquadFilter）用 feedback 達到等價效果：5 次乘法/sample，固定不變。效果等價但快幾百倍。

卷積只用在：convolution reverb（真實空間 IR）、離線分析、線性相位 filter。

### 3.3 Audio Rate vs Control Rate

| | Audio Rate | Control Rate |
|--|-----------|-------------|
| **頻率** | 44,100 次/秒 | 689 次/秒（÷ 64） |
| **處理什麼** | 波形本身 | 控制波形行為的參數 |
| **範例** | `filter.process(sample)` | `filter.set_frequency(cutoff)` |
| **為什麼** | 波形每 sample 都不同 | cutoff 不需要每 sample 都變 |

關鍵洞察：**大部分 DSP 參數在 1.45ms（一個 block）內不會有可聽見的變化。**

這不是近似 — 參數本身就沒在變。更像影片壓縮的 I-frame / P-frame：畫面沒變的部分不需要重新編碼。

每個 Block 做兩件事：

```
1. Control rate（做一次）：
   - 更新 LFO、envelope 等控制訊號
   - 重算 filter coefficients（sin/cos，最貴的步驟）
   - 更新 pitch、volume 等參數

2. Audio rate（做 64 次）：
   - 用算好的 coefficients 處理 64 個 sample
   - filter.process(sample) — 每次 5 個乘法 + 4 個加法
```

CPU 效能差異（LFO 調 BiquadFilter cutoff）：

```
Audio rate:   44,100 × (2×sin + 2×cos + 6×mul + 3×div) = 非常貴
Control rate: 689 × 同樣運算 = 便宜 64 倍，聽起來一樣
```

必須用 audio rate 的少數情況：FM synthesis（modulator 頻率數百/數千 Hz）、audio-rate envelope（< 1ms 變化）、self-oscillating filter。

---

## 4. DSP Graph 架構

### 4.1 DspNode Trait

```rust
pub trait DspNode: Send {
    fn name(&self) -> &str;
    fn num_inputs(&self) -> usize;     // 0 = 產生器（Noise, Oscillator）
    fn num_outputs(&self) -> usize;    // 通常為 1

    /// Audio rate: 處理一個 block（64 samples）
    fn process_block(&mut self, inputs: &[&[f32]], outputs: &mut [&mut [f32]]);

    /// Audio rate: 處理單一 sample（feedback cycle 內部用）
    fn process_sample(&mut self, inputs: &[f32], outputs: &mut [f32]);

    /// 可調參數
    fn params(&self) -> Vec<ParamDescriptor>;
    fn set_param(&mut self, id: &str, value: f32);
    fn get_param(&self, id: &str) -> Option<f32>;

    /// 輸入/輸出的 signal type
    fn input_type(&self, port: PortIndex) -> SignalType;
    fn output_type(&self, port: PortIndex) -> SignalType;

    /// MIDI 事件
    fn note_on(&mut self, _note: u8, _velocity: f32) {}
    fn note_off(&mut self, _note: u8) {}
    fn set_sample_rate(&mut self, _rate: f32) {}
}

pub enum SignalType {
    Audio,    // [f32; BLOCK_SIZE] — 每個 sample 一個值
    Control,  // f32 — 每個 block 一個值
}
```

Signal type 自動轉換：
- Control → Audio：同一個值填滿整個 block（zero-order hold）
- Audio → Control：取 block 內的平均值

DSL 裡用 `->!` 強制 audio rate 連線（用於 FM synthesis）。

### 4.2 DspGraph

```rust
pub type NodeId = usize;
pub type PortIndex = usize;

pub struct Edge {
    pub from_node: NodeId,
    pub from_port: PortIndex,
    pub to_node: NodeId,
    pub to_port: PortIndex,
}

pub struct DspGraph {
    nodes: Vec<Box<dyn DspNode>>,
    edges: Vec<Edge>,
    schedule: Vec<NodeId>,              // 拓撲排序結果
    buffers: Vec<Vec<f32>>,             // 每個 output port 的 audio buffer
    output_node: Option<NodeId>,        // 最終輸出節點
    feedback_cycles: Vec<Vec<NodeId>>,  // 偵測到的 feedback 環路
}
```

### 4.3 SubGraph = DspGraph 實作 DspNode

```rust
impl DspNode for DspGraph {
    fn process_block(&mut self, inputs: &[&[f32]], outputs: &mut [&mut [f32]]) {
        // 1. 把外部 inputs 複製到圖的 input node
        // 2. 按 schedule 順序執行每個 node
        // 3. 把 output_node 的結果複製到外部 outputs
    }
}
```

巢狀圖自然遞迴：一個 SubGraph 對外就是一個 node。

### 4.4 Feedback 處理

#### 問題

拓撲排序假設圖是 DAG（無環），但物理建模**必須**有 feedback loop（Karplus-Strong、弓弦、管樂器全都需要）。

#### 解法：明確的 FeedbackDelay Node

```rust
pub struct FeedbackDelay {
    buffer: [f32; BLOCK_SIZE],
}

impl DspNode for FeedbackDelay {
    fn process_block(&mut self, inputs: &[&[f32]], outputs: &mut [&mut [f32]]) {
        outputs[0].copy_from_slice(&self.buffer);   // 輸出上一個 block
        self.buffer.copy_from_slice(inputs[0]);     // 儲存當前 block
    }
}
```

#### Scheduler 邏輯

1. 偵測所有 cycles
2. 驗證每個 cycle 至少有一個 `FeedbackDelay` node
3. 把 FeedbackDelay 的 back-edge 標記為 "delayed"（不參與 topo-sort）
4. 對剩餘的 DAG 做正常 topo-sort
5. 遇到 feedback cycle → 自動切換為 sample-by-sample 處理（確保 sample-accurate）
6. 如果有 cycle 沒有 FeedbackDelay → 報錯（附友善修正建議）

#### 使用者體驗三層設計

| 使用者程度 | 體驗 |
|-----------|------|
| **新手** | 用 preset 樂器（`karplus_strong`），feedback 已內建，不用管 |
| **中級** | DSL 裡用 `feedback` 關鍵字，系統自動插入 FeedbackDelay |
| **進階** | Rust API 手動控制 FeedbackDelay 行為 |
| **寫錯了** | 友善錯誤訊息教你怎麼改 |

#### 與 Pure Data 的比較

Pd 使用隱式 1-sample delay（使用者看不到延遲在哪）。我們：DSL 層隱式（`feedback` 關鍵字），Graph 層明確（FeedbackDelay node 可見）。比 Pd 更透明，使用門檻一樣低。

### 4.5 內建 Node 類型

Phase 1 要實作的 node：

| 類型 | 輸入 | 輸出 | 參數 | 說明 |
|------|------|------|------|------|
| `white_noise` | 0 | 1 audio | — | 白噪音 |
| `pink_noise` | 0 | 1 audio | — | 粉紅噪音 |
| `sine` | 0 | 1 audio | `freq` | 正弦波 |
| `saw` | 0 | 1 audio | `freq` | 鋸齒波 |
| `square` | 0 | 1 audio | `freq` | 方波 |
| `delay_line` | 1 | 1 audio | `length` | 延遲線 |
| `one_pole` | 1 | 1 audio | `cutoff` | 單極點濾波器 |
| `biquad_lp` | 1 | 1 audio | `cutoff, q` | 二階低通 |
| `biquad_hp` | 1 | 1 audio | `cutoff, q` | 二階高通 |
| `biquad_bp` | 1 | 1 audio | `cutoff, q` | 二階帶通 |
| `allpass` | 1 | 1 audio | `coeff` | 全通濾波器（色散用） |
| `ks_average` | 1 | 1 audio | `blend` | KS 平均濾波 |
| `gain` | 1 | 1 audio | `level` | 增益 |
| `multiply` | 2 | 1 audio | — | 兩路相乘（envelope × signal）|
| `mixer` | N | 1 audio | — | 多輸入混音 |
| `adsr` | 0 | 1 control | `a, d, s, r` | ADSR 包絡線 |
| `exp_decay` | 0 | 1 control | `rate` | 指數衰減 |
| `lfo` | 0 | 1 control | `freq, depth` | 低頻振盪器 |
| `friction_model` | 1 | 1 audio | `a, bow_force` | 弓弦摩擦模型 |
| `distortion` | 1 | 1 audio | `drive` | 失真 |
| `chorus` | 1 | 1 audio | `rate, depth` | 合唱 |
| `reverb` | 1 | 1 audio | `room, damp` | 混響 |
| `feedback_delay` | 1 | 1 audio | — | 打破 feedback cycle |
| `input` | 0 | 1 audio | — | SubGraph 外部輸入 |
| `ddsp` | 2 ctrl | 1 audio | `model` | DDSP 推論（Phase 3）|

### 4.6 漸進遷移策略

```rust
enum InstrumentType {
    Guitar,           // 現有，不動
    Piano,            // 現有，不動
    // ... 其他 18 個現有樂器 ...
    Graph(DspGraph),  // 新增：使用者自定義的 graph 樂器
}
```

現有樂器繼續用 `Instrument` trait，新 graph 樂器實作同一個 trait。Player 用 `Box<dyn Instrument>`，不需要知道內部是 hardwired 還是 graph。

---

## 5. Sequencer 重構：TrackEvent

### 5.1 問題

現有 `NoteEvent` 只有 4 個欄位（beat, duration, note, velocity）。一旦 `note_on` 觸發，音高和力度就鎖死了。沒有辦法在音符持續期間改變任何東西。

這是所有演奏技法（滑音、顫音、漸強、推弦）不能做的根本原因。

現有程式碼：

```rust
// event.rs — 現有
pub struct NoteEvent {
    pub beat: f32,
    pub duration_beats: f32,
    pub note: u8,
    pub velocity: f32,
}

// player.rs — 現有邏輯
while event.beat <= current_beat {
    instrument.note_on(event.note, event.velocity);  // 觸發，然後忘了
    active_notes.push((note, off_sample));            // 只記什麼時候關掉
}
// 在 note_on 和 note_off 之間，Player 完全不介入。
```

### 5.2 新設計

```rust
// event.rs — 重構後

/// 時間線上的所有事件類型
#[derive(Debug, Clone, PartialEq)]
pub enum TrackEvent {
    /// 音符
    Note(NoteEvent),

    /// 參數瞬間跳變
    ParamChange {
        beat: f32,
        param: String,
        value: f32,
    },

    /// 音高彎曲
    PitchBend {
        beat: f32,
        semitones: f32,       // ±12.0
    },

    /// 參數漸變（自動化曲線的線性段）
    ParamRamp {
        start_beat: f32,
        end_beat: f32,
        param: String,
        start_value: f32,
        end_value: f32,
    },
}

#[derive(Debug, Clone, PartialEq)]
pub struct NoteEvent {
    pub beat: f32,
    pub duration_beats: f32,
    pub note: u8,
    pub velocity: f32,
    // --- 新增（全部 Option，現有程式碼不受影響）---
    pub target_note: Option<u8>,         // 滑音目標
    pub slide_type: Option<SlideType>,
    pub vibrato: Option<VibratoParams>,
    pub lyrics: Option<String>,          // 人聲用
}

#[derive(Debug, Clone, PartialEq)]
pub enum SlideType {
    Glissando,    // 離散（經過每個半音）
    Portamento,   // 連續（平滑彎曲）
}

#[derive(Debug, Clone, PartialEq)]
pub struct VibratoParams {
    pub rate_hz: f32,     // 頻率（典型 5-7 Hz）
    pub depth_cents: f32, // 深度（典型 10-30 cents）
}
```

### 5.3 Player 改動

```rust
// player.rs — 重構後的事件處理
while state.event_cursor < track.events.len() {
    let event = &track.events[state.event_cursor];
    if event.beat() <= block_end_beat {
        match event {
            TrackEvent::Note(note_event) => {
                inst.note_on(note_event.note, note_event.velocity);
                // 滑音
                if let Some(target) = note_event.target_note {
                    inst.set_param("pitch_target", midi_to_freq(target));
                    inst.set_param("slide_duration",
                        note_event.duration_beats * 60.0 / self.tempo);
                }
                // Vibrato
                if let Some(ref vib) = note_event.vibrato {
                    inst.set_param("vibrato_rate", vib.rate_hz);
                    inst.set_param("vibrato_depth", vib.depth_cents);
                }
            }
            TrackEvent::ParamChange { param, value, .. } => {
                inst.set_param(param, *value);
            }
            TrackEvent::PitchBend { semitones, .. } => {
                inst.set_param("pitch_bend", *semitones);
            }
            TrackEvent::ParamRamp { .. } => {
                state.active_ramps.push(event.clone());
            }
        }
        state.event_cursor += 1;
    } else { break; }
}

// 處理進行中的 ramp（漸變）
for ramp in &state.active_ramps {
    if let TrackEvent::ParamRamp {
        start_beat, end_beat, ref param, start_value, end_value
    } = ramp {
        let t = ((current_beat - start_beat) / (end_beat - start_beat)).clamp(0.0, 1.0);
        inst.set_param(param, start_value + (end_value - start_value) * t);
    }
}
```

### 5.4 樂器端支援（以 Guitar 為例）

```rust
impl Instrument for Guitar {
    fn set_param(&mut self, id: &str, value: f32) {
        match id {
            // 現有參數不變
            "body_mix" => self.body_mix = value,
            "feedback" => self.feedback = value,
            // 新增：pitch bend / vibrato
            "pitch_bend" => {
                for string in &mut self.strings {
                    if string.active {
                        let new_freq = string.base_freq * 2.0_f32.powf(value / 12.0);
                        string.target_delay = self.sample_rate / new_freq;
                    }
                }
            }
            "vibrato_rate" => self.vibrato_rate = value,
            "vibrato_depth" => self.vibrato_depth = value,
            _ => {}
        }
    }
}

// process() 裡加平滑插值：
fn process(&mut self) -> f32 {
    // 平滑靠近目標 delay length
    self.current_delay += (self.target_delay - self.current_delay) * self.slide_speed;
    // Vibrato
    if self.vibrato_depth > 0.0 {
        let vib = (self.vibrato_phase * TAU).sin() * self.vibrato_depth;
        self.vibrato_phase += self.vibrato_rate / self.sample_rate;
        // cents → delay length 偏移
    }
    // ... 其餘不變
}
```

### 5.5 影響範圍

| 改動 | 影響現有程式碼？ |
|------|-----------------|
| `Track.events` 型別 `Vec<NoteEvent>` → `Vec<TrackEvent>` | 是 — 需全局更新 |
| `NoteEvent` 新增 Option 欄位 | 否 — 都是 Option，預設 None |
| Player match 分支 | 否 — 新 branch，現有 Note 路徑不變 |
| Instrument trait | 否 — `set_param` 已存在 |

必改檔案：`event.rs`, `track.rs`, `player.rs`, `parser.rs`（包裝 `TrackEvent::Note`）。

---

## 6. DSL 全面重新設計

### 6.1 設計原則

1. **音符 = 有屬性的物件**，不只是 `pitch:duration`
2. **歌詞是一等公民**，從語法層面支援
3. **參數是時間函數**，不是固定值
4. **段落、track、排列** 三層結構
5. **100% 向下相容** — 新語法全是純加法

### 6.2 新增頂層區塊

| 區塊 | 用途 | 必要？ |
|------|------|--------|
| `instrument { }` | 定義 DSP Graph 自訂樂器 | Phase 1 |
| `voice { }` | 定義 AI 人聲模型 | Phase 3（預留） |
| `section { }` | 定義可複用的段落 | Phase 2 |
| `arrange { }` | 排列段落順序 | Phase 2 |
| `track ... { }` | 音軌（不變） | 現有 |

### 6.3 新增全域 Directive

| Directive | 用途 | 範例 |
|-----------|------|------|
| `@tempo` | 速度（不變）| `@tempo 120` |
| `@time` | 拍號（不變）| `@time 4/4` |
| `@key` | 調性標記 | `@key D minor` |
| `@swing` | Swing 程度 | `@swing 55%` |
| `@default` | 預設時值 | `@default q` |

### 6.4 Instrument 定義語法（DSP Graph）

```bloop
instrument <name> {
  node <id> = <type>                     # 無參數
  node <id> = <type>(key=val, ...)       # 有參數

  connect <a> -> <b> -> <c>              # 信號連線（串接）
  connect <a> -> <b>.param_name          # 參數調變（control rate）
  connect <a> ->! <b>.param_name         # 強制 audio rate

  feedback <source> -> <target> (decay=N) # feedback + 自動 FeedbackDelay

  output <node>                           # 指定輸出節點
}
```

SubGraph 引用：

```bloop
instrument wood_body {
  node bp1 = biquad_bp(cutoff=180, q=2.5)
  node bp2 = biquad_bp(cutoff=420, q=1.8)
  node mix = mixer
  connect input -> bp1 -> mix
  connect input -> bp2 -> mix
  output mix
}

instrument acoustic_guitar {
  node body = wood_body                   # 引用上面的子圖
  connect ... -> body -> out
}
```

### 6.5 音符語法改進

#### 時值繼承

```bloop
@default q              # 設定預設時值
C4                      # = C4:q
D4                      # = D4:q
E4:h                    # 明確標半拍
F4                      # = F4:h（繼承上一個）
G4:q                    # 切回四分音符
```

#### 演奏技法

```bloop
# 滑音
C4 -> E4 :q             # 離散滑音（經過每個半音）
C4 ~> E4 :q             # 連續滑音（平滑彎曲）

# 推弦
C4:q bend(+2)           # 上升 2 半音
C4:q bend(+2, 0)        # 推上去再放回來

# 顫音
C4:h vibrato(5.5, 25c)  # 5.5Hz, ±25 cents

# 滾音
C4:h roll(16)           # 半拍內 16 次重複

# 裝飾音
~D4 E4:q                # D4 是裝飾音（不佔時值）

# 顫音裝飾
C4:q trill(D4)          # C-D 交替

# 重音 / 鬼音（不變）
C4:q!                   # 重音
C4:q~                   # 鬼音

# 歌詞（Phase 3 預留）
C4:q"你"                # 帶歌詞
```

#### 中途改參數

```bloop
track melody guitar {
  @param brightness 0.3
  C4:q D4:q
  @param brightness 0.8           # 中途改！
  E4:q G4:q
}
```

#### 參數漸變

```bloop
@volume 0.3 -> 0.9 :4bars         # 漸強
@param brightness 0.4 -> 0.8 :2bars  # 參數漸變
```

### 6.6 Section + Arrange 三層結構

```bloop
section verse {
  @default e

  track melody guitar {
    @volume 0.7
    D4 F4 A4 D5 | A4 F4 D4 _ |
  }

  track beat drums {
    [: K _ S _ | H H H H :] x2
  }
}

section chorus {
  track melody guitar {
    @volume 0.85
    @param brightness 0.8
    D5! F5! A5:h | G5 F5 D5 A4 |
  }
}

arrange {
  verse x2
  chorus
  verse
  chorus x2
}
```

如果沒有 `arrange` 區塊，所有 track 同時從頭播放（現有行為，100% 向下相容）。

### 6.7 完整範例

```bloop
@tempo 72
@time 4/4
@key D minor
@swing 55%

# ─── 自訂樂器 ───

instrument wood_body {
  node bp1 = biquad_bp(cutoff=180, q=2.5)
  node bp2 = biquad_bp(cutoff=420, q=1.8)
  node bp3 = biquad_bp(cutoff=780, q=1.2)
  node bp4 = biquad_bp(cutoff=1600, q=0.8)
  node mix = mixer
  connect input -> bp1 -> mix
  connect input -> bp2 -> mix
  connect input -> bp3 -> mix
  connect input -> bp4 -> mix
  output mix
}

instrument rich_pluck {
  node noise     = white_noise
  node delay1    = delay_line
  node delay2    = delay_line
  node ks1       = ks_average(blend=0.55)
  node ks2       = ks_average(blend=0.48)
  node damp1     = one_pole(cutoff=4000)
  node damp2     = one_pole(cutoff=3200)
  node body      = wood_body
  node mix       = mixer
  node env       = adsr(a=0.002, d=0.05, s=0.0, r=0.1)
  node vca       = multiply
  node out       = gain(level=0.45)

  connect noise -> delay1 -> ks1 -> damp1 -> mix
  feedback damp1 -> delay1 (decay=0.9996)
  connect noise -> delay2 -> ks2 -> damp2 -> mix
  feedback damp2 -> delay2 (decay=0.9993)
  connect mix -> body -> vca
  connect env -> vca
  connect vca -> out
  output out
}

# ─── 段落 ───

section intro {
  @default q
  track atmosphere wind {
    @volume 0.3
    @duration 4bars
  }
}

section verse {
  @default e

  track melody rich_pluck {
    @volume 0.7
    @param brightness 0.4
    D4 F4 A4 D5 | A4 F4 D4 _ |
    D4 ~> F4:q A4:q |
    A4:h bend(+2, 0) |
    D5:h vibrato(5.5, 25c) _:h |
    @param brightness 0.4 -> 0.8 :2bars
    F4 A4 D5 F5 | D5:q A4:q F4:h |
  }

  track bass guitar {
    @volume 0.6
    @default h
    D2 _ | F2 _ | G2 _ | A2 _ |
  }

  track pad synth_pad {
    @volume 0.35
    Dm:w | F:w | Gm:w | Am:w |
  }

  track beat drums {
    @volume 0.5
    K _ ~S S _ K _ _ |
    K _ S:q roll(8) K _ |
    [: K _ S _ | H H H H :] x2
  }
}

section chorus {
  @default q

  track melody rich_pluck {
    @volume 0.85
    @param brightness 0.8
    D5! F5! A5:h |
    G5 F5 D5 A4 |
    D5 ~> A5:h _:h |
    A5:w vibrato(6, 35c) |
  }

  track bass guitar {
    @volume 0.7
    D2:q D3:q | F2:q F3:q | G2:q G3:q | A2:q A3:q |
  }

  track beat drums {
    K! H S H | K K S! H |
    K H S H | K H S:q roll(16) |
  }
}

section outro {
  @default h
  track melody rich_pluck {
    @volume 0.7 -> 0.0 :4bars
    D5 A4 | F4 D4 | A3 D3 | _:w |
  }
  track atmosphere wind {
    @volume 0.2 -> 0.4 :4bars
    @duration 4bars
  }
}

# ─── 排列 ───

arrange {
  intro
  verse x2
  chorus
  verse
  chorus x2
  outro
}
```

---

## 7. TUI 視覺化設計

新增 **GraphView** 模式，在 TUI 中顯示和編輯 DSP Graph。

### 7.1 顯示方式

```
┌── Graph: rich_pluck ──────────────────────────────────┐
│                                                        │
│  [noise]──┬──▶[delay1]──▶[ks1]──▶[damp1]──┐           │
│           │       ▲                ╎(fb)   ├──▶[mix]   │
│           │       ╰────────────────╯       │           │
│           │                                │           │
│           └──▶[delay2]──▶[ks2]──▶[damp2]──┘           │
│                   ▲                ╎(fb)               │
│                   ╰────────────────╯                   │
│                                                        │
│  [mix]──▶[body]──▶[vca]──▶[out]                       │
│                     ▲                                  │
│  [env]──────────────╯                                  │
│                                                        │
├── Parameters ─────────────────────────────────────────┤
│  ks1.blend: [===|=====] 0.55    damp1.cutoff: 4000    │
│  ks2.blend: [==|======] 0.48    damp2.cutoff: 3200    │
│  env.a: 0.002  env.d: 0.05     out.level: 0.45       │
└────────────────────────────────────────────────────────┘
```

### 7.2 互動功能

- 方向鍵選擇 node
- Enter 展開 node 參數
- `a` 新增 node
- `c` 新增 connection
- `d` 刪除 node/connection
- `s` 進入 SubGraph（巢狀圖）
- Tab 切換 Graph / PianoRoll / Timeline 模式

---

## 8. DDSP 設計

### 8.1 Pipeline

```
Training（Python + PyTorch + MPS，離線）:
  dataset/*.wav → train.py → model.onnx

Inference（Rust + burn + wgpu，即時）:
  model.onnx → burn-import codegen → DdspDecoder struct

  Runtime:
    {f0, loudness} → DdspDecoder.forward()
                   → harmonic_amps[60], noise_mags[65]
                   → AdditiveSynth + NoiseFilter
                   → audio output
```

### 8.2 在 DSP Graph 中的位置

```rust
pub struct DdspNode {
    model: DdspDecoder<WgpuBackend>,
    additive_synth: AdditiveSynth,     // 60 harmonics
    noise_filter: NoiseFilter,          // 65 bands
}

impl DspNode for DdspNode {
    fn process_block(&mut self, inputs: &[&[f32]], outputs: &mut [&mut [f32]]) {
        let f0 = inputs[0];        // pitch (control rate)
        let loudness = inputs[1];  // loudness (control rate)

        // 神經網路推論（control rate）
        let (amps, mags) = self.model.forward(f0, loudness);

        // DSP 合成（audio rate）
        self.additive_synth.set_amplitudes(&amps);
        self.noise_filter.set_magnitudes(&mags);

        for i in 0..BLOCK_SIZE {
            outputs[0][i] = self.additive_synth.process(f0[i])
                          + self.noise_filter.process();
        }
    }
}
```

### 8.3 DDSP 模型架構選擇

| 項目 | 決策 |
|------|------|
| Harmonic count | 60（足夠覆蓋大部分樂器泛音） |
| Noise bands | 65（FFT bin resolution） |
| Latent space (z) | 可選 — 有的話可做 timbre interpolation |
| Learned reverb | 不做 — 用現有的 Reverb DSP node |
| Encoder | CREPE (pitch) + A-weighting (loudness) |
| Decoder | 3-layer MLP, ~256 hidden |

### 8.4 依賴

```toml
[dependencies]
burn = { version = "0.16", features = ["wgpu"] }
burn-import = "0.16"

[build-dependencies]
burn-import = "0.16"  # build.rs 中轉換 ONNX model
```

---

## 9. 人聲合成（預留）

### 9.1 DSL 語法預留

```bloop
voice my_singer {
  model "models/singer.onnx"   # DDSP 或其他 AI 模型
  language zh-tw                # 語言（影響音素系統）
  style pop                     # 風格
}

track vocal my_singer {
  C4"天" ~> D4"空" E4:h"很~藍"
  @breath 0.4
  @tension 0.6
  D5:h"迴~" vibrato(6, 30c) _:h
}
```

### 9.2 技術路線

- **Concatenative（Vocaloid 風）**：拼接預錄音素片段。品質取決於資料庫大小。
- **DDSP（AI 風）**：神經網路生成參數控制 DSP。可從錄音學習。
- **Hybrid（ACE Studio 風）**：AI 生成表情曲線（pitch drift、vibrato、breath），DSP 執行合成。

Bloop 的 DSP Graph + DDSP 架構天然支援 Hybrid 方案。

### 9.3 需要的 DSL 能力

| 能力 | 對應語法 | Phase |
|------|---------|-------|
| 歌詞綁定 | `C4"你"` | 3 |
| 音素指定 | `C4[ni3]` | 3 |
| 滑音 | `C4 ~> D4` | 2（已設計）|
| 表情參數 | `@breath 0.4` | 2（中途改參數）|
| Vibrato | `vibrato(6, 30c)` | 2（已設計）|

Phase 2 設計的演奏技法語法天然適用於人聲。

---

## 10. 通往 Pianoteq 級別的路線

### 10.1 現況 vs Pianoteq

Pianoteq 9 的鋼琴模型有 ~105 個可調參數（琴槌、琴弦、音板、琴橋、踏板、琴蓋）。Bloop 的鋼琴目前有 2 個參數。

差距不在架構 — **TrackEvent + set_param 可以控制任意數量的參數**。差距在物理模型的精細度：

| 面向 | Bloop 現在 | DSP Graph Level 2 | Pianoteq 級別 |
|------|-----------|-------------------|--------------|
| 琴弦 | 16 個獨立 | 88 鍵 × 1-3 弦 | 88 鍵 × 1-3 弦 + 耦合 |
| 共振 | 無 | 弦間耦合 SubGraph | 全鍵盤共振矩陣 |
| 音板 | 3 BiquadFilter | 6-8 模態 | ~100 模態 |
| 琴槌 | 噪音 + LP | 非線性 friction | 速度依賴硬度曲線 |
| 踏板 | 無 | 無 | 延音/柔音/中踏板 |
| 色散 | 單 allpass | 多級 allpass | 逐弦色散係數 |

### 10.2 DSP Graph 如何逐步逼近

```bloop
# Level 2 進階鋼琴（DSP Graph 定義，不改 Rust code）
instrument concert_piano {
  # 琴槌
  node hammer_noise  = white_noise
  node hammer_filter = biquad_lp(cutoff=2000, q=1.5)
  node hammer_env    = exp_decay(rate=50)
  node hammer        = multiply
  connect hammer_noise -> hammer_filter -> hammer
  connect hammer_env -> hammer

  # 主弦 waveguide
  node string_delay  = delay_line
  node dispersion    = allpass(coeff=-0.3)
  node string_loss   = one_pole(cutoff=8000)
  connect hammer -> string_delay -> dispersion -> string_loss
  feedback string_loss -> string_delay (decay=0.99985)

  # 泛音弦 sympathetic resonance
  node sym_delay     = delay_line
  node sym_loss      = one_pole(cutoff=6000)
  node sym_coupling  = gain(level=0.02)
  connect string_loss -> sym_coupling -> sym_delay -> sym_loss
  feedback sym_loss -> sym_delay (decay=0.9999)

  # 音板 multi-modal resonance
  node sb1 = biquad_bp(cutoff=80,  q=8.0)
  node sb2 = biquad_bp(cutoff=160, q=6.0)
  node sb3 = biquad_bp(cutoff=280, q=5.0)
  node sb4 = biquad_bp(cutoff=420, q=4.0)
  node sb5 = biquad_bp(cutoff=630, q=3.5)
  node sb6 = biquad_bp(cutoff=950, q=3.0)
  node soundboard = mixer
  connect string_loss -> sb1 -> soundboard
  connect string_loss -> sb2 -> soundboard
  connect string_loss -> sb3 -> soundboard
  connect string_loss -> sb4 -> soundboard
  connect string_loss -> sb5 -> soundboard
  connect string_loss -> sb6 -> soundboard

  # 混合
  node mix = mixer
  node out = gain(level=0.5)
  connect string_loss -> mix
  connect sym_loss -> mix
  connect soundboard -> mix
  connect mix -> out
  output out
}
```

**關鍵：DSP Graph 讓「音色品質」變成「加更多 node」的問題，而不是「改 Rust 程式碼」的問題。**

### 10.3 管風琴、大提琴同理

管風琴 = 氣流激勵 + 管身 waveguide + 管口輻射 + 風箱壓力 LFO。
大提琴 = 弓弦摩擦模型 + 弦 waveguide + 琴體 Helmholtz 共鳴。

全部用相同的 DSP Graph 語法和 node 組裝。加 DDSP 可以從真實錄音學習非線性特性（琴槌曲線、音板模態），省去手動微調。

---

## 11. 向下相容性與遷移策略

### 11.1 100% 向下相容

所有新語法都是**純加法**。現有 .bloop 檔案零修改可用：

| 現有語法 | 新語法 | 相容？ |
|---------|--------|--------|
| `@tempo 120` | 不變 | 完全 |
| `@time 4/4` | 不變 | 完全 |
| `track name inst { }` | 不變 | 完全 |
| `C4:q D4:q` | 仍可每個音標時值 | 完全 |
| `@volume 0.85` | 不變 | 完全 |
| `@param key val` | 不變 + 可出現在中途 | 向下相容 |
| `[: ... :] xN` | 不變 | 完全 |

新增的都是**可選的**（instrument / section / arrange / @default / @key / @swing）。

### 11.2 Parser 邏輯

```rust
if line.starts_with("track ") {          // 現有，優先匹配
    parse_track_block(...)
} else if line.starts_with("instrument ") {  // 新增
    parse_instrument_block(...)
} else if line.starts_with("voice ") {       // 新增（Phase 3）
    parse_voice_block(...)
} else if line.starts_with("section ") {     // 新增
    parse_section_block(...)
} else if line.starts_with("arrange ") {     // 新增
    parse_arrange_block(...)
} else if line.starts_with("@") {
    parse_directive(...)                      // 擴充支援新 directive
}
```

`track` 在最前面，所以 `track voice guitar { }` 會正確解析為 track（不會撞到 `voice` 關鍵字）。

### 11.3 沒有 arrange 時的行為

如果 .bloop 檔案沒有 `arrange {}` 區塊，所有 track 從頭同時播放 — 跟現在完全一樣。`arrange` 是 opt-in 的。

---

## 12. Phase 路線圖

### Phase 1：DSP Graph（核心基礎設施）

- `DspNode` trait + `DspGraph` struct
- Feedback 偵測 + FeedbackDelay
- Graph scheduler（topo-sort + sample-accurate feedback cycles）
- 內建 node 類型（~24 種）
- `InstrumentType::Graph` variant
- DSL `instrument { }` 區塊解析
- TUI GraphView 基本顯示

### Phase 2：DSL 重構 + 演奏技法

- `TrackEvent` enum 取代 `Vec<NoteEvent>`
- Player 事件處理擴充（ParamChange, PitchBend, ParamRamp）
- 樂器 pitch_bend / vibrato 支援
- DSL 新增：`@default`, `section {}`, `arrange {}`
- DSL 新增：`->` / `~>` 滑音、`bend()`, `vibrato()`, `roll()`, `~` 裝飾音
- DSL 新增：中途 `@param`、參數漸變 `0.3 -> 0.9 :4bars`
- DSL 新增：`@key`, `@swing`

### Phase 3：物理建模研究 + Pad 合成器改進

#### 3a. 物理建模研究引擎（bloop-phys 子專案）

獨立 workspace，詳見 `bloop-phys/docs/plans/2026-03-07-bloop-phys-design.md`。

- Phase 0：基礎研究（論文 + 開源演算法萃取 + GPL 剝離）
- Phase A：音色量測系統（LSD + MFCC + Zimtohrli + DTW）
- Phase B：鋼琴核心物理（Waveguide stiff string + Hammer ODE + 耦合弦）
- Phase C：響板 + 調參
- Phase D：成果帶回 Bloop（Instrument trait 包裝）

#### 3b. Pad 合成器升級

現況：`SynthPad` 只是 `SynthLead::pad()` preset（雙振盪器 Saw + LP 2kHz + Chorus + Reverb）。
與真實 Pad 音色（如 Roland JP-8000 Supersaw、Korg Minilogue）差距極大。

**改進路線：**

1. **Supersaw / Unison 引擎**
   - 7 個去調振盪器（不是 2 個），可配置 voice count (1–7)
   - 去調量分佈：中心 ±spread，非均勻（Roland 式 Supersaw profile）
   - 混音比：中心聲量大，旁側聲量小
   - DSP Graph node：`UnisonOsc { voices: 7, spread: 0.5, mix_profile: Roland }`

2. **濾波器包絡（Filter Envelope）**
   - 獨立的 ADSR 控制濾波器 cutoff
   - Env amount：0 = 不動, 1.0 = 全程 sweep
   - 典型 Pad 用法：cutoff 從低位慢慢打開（filter attack 2-4 秒）
   - 參數：`filter_env_amount`, `filter_env_a`, `filter_env_d`, `filter_env_s`, `filter_env_r`

3. **LFO 調變**
   - LFO → filter cutoff（自動 wah-wah）
   - LFO → amplitude（tremolo）
   - LFO → pitch（vibrato，已有基礎）
   - 可選目標 + 速率 + 深度
   - 參數：`lfo_rate`, `lfo_depth`, `lfo_target` (cutoff/amp/pitch)

4. **Sub-oscillator**
   - -1 octave sine 或 square，加底部厚度
   - 混音量可調
   - 參數：`sub_osc_level`, `sub_osc_wave` (sine/square)

5. **波形選擇**
   - 現有：只有 Saw
   - 需要：Saw, Square, Pulse (可調 width), Triangle
   - 進階（Phase 4+）：Wavetable

6. **Stereo 寬度**
   - 左右聲道 unison voice 分配
   - Haas effect（微量 delay 差異）
   - 參數：`stereo_width` (0.0 mono – 1.0 full)

**實作方式：**

- 新建 `src/synth/synth_pad.rs`，不再是 SynthLead preset
- 實作 `Instrument` trait，16 聲 `VoiceAllocator`
- 每個 voice 內部：`UnisonOsc` (7 osc) → Filter (w/ filter env) → Amp envelope → LFO mod
- 共用 effects chain（Chorus + Reverb + 可選 Delay）
- DSP Graph 方式：可以用現有 node 組裝，或作為獨立樂器

**DSL 用法不變：**
```
track pad synth_pad {
  @param filter_cutoff 1200
  @param unison_voices 5
  @param unison_spread 0.4
  @param filter_env_amount 0.6
  @param filter_env_a 2.0
  C4:w D4:w E4:w
}
```

#### 3c. DDSP + 人聲（延後）

- Python training script (`ddsp/train.py`)
- burn + wgpu inference
- `DdspNode` 實作
- DSL `voice { }` 區塊（預留語法啟用）
- 歌詞語法 `C4"你"` 啟用
- 音素系統（zh-tw, ja, en）
- DDSP preset 學習真實樂器音色

### 每個 Phase 都是獨立可交付的

Phase 1 完成後，使用者就可以用 DSP Graph 設計自訂樂器。
Phase 2 完成後，使用者就有完整的作曲能力（滑音、段落、漸強）。
Phase 3a 完成後，鋼琴/吉他音色大幅提升（物理建模研究成果帶回）。
Phase 3b 完成後，Pad 音色達到現代合成器水準（Supersaw + filter envelope + LFO）。
Phase 3c 完成後，使用者可以從真實錄音學習音色 + AI 人聲。

---

## 13. 音樂 DSL 生態比較

### Bloop 在生態中的位置

```
                    有合成能力
                        ▲
           FAUST        │        SuperCollider
          (純 DSP)      │        (DSP + 作曲)
                        │
           Pure Data    │        Csound
                        │        (orchestra + score)
                        │
              ┌─────────┼──── Bloop 2.0 ◄── 目標位置
              │         │        (物理建模 + 作曲 + DDSP)
              │         │
              │    Sonic Pi      ChucK
              │         │
    ──────────┼─────────┼──────────────────────► 有作曲能力
              │         │
    Trackers  │    TidalCycles
              │
     MIDI     │    ABC Notation
              │
    MusicXML  │    LilyPond
              ▼
                    無合成能力
```

### 關鍵對比

| | Bloop 2.0 | MIDI | Csound | FAUST | Pd | Sonic Pi | TidalCycles |
|--|-----------|------|--------|-------|----|----------|-------------|
| 自訂合成 | DSP Graph | 無 | Orchestra | 語言核心 | Visual | Preset only | 無 |
| 作曲語法 | 人類可讀 | Binary | 數字表格 | 無 | 手動拼 | Ruby code | Haskell patterns |
| 物理建模 | 核心特色 | 無 | 可做 | 可做 | 可做 | 無 | 無 |
| 神經網路 | DDSP (burn) | 無 | 無 | 無 | nn~ | 無 | 無 |
| 人聲 | 預留 | 無 | 無 | 無 | 無 | 無 | 無 |
| 自包含 | 是 | 否 | 是 | 否 | 是 | 是 | 否 |
| 學習曲線 | 低 | 中 | 高 | 高 | 中 | 很低 | 高 |

### 與 Pure Data 的差異對照

| 面向 | Pure Data | Bloop DSP Graph |
|------|-----------|-----------------|
| 執行單位 | 64 samples (signal) + event (message) | 64 samples block + MIDI event |
| 兩種連線 | Signal (`~`) + Message (no `~`) | Audio + Control（明確 SignalType） |
| Feedback | 隱式 1-sample delay | 明確 FeedbackDelay（DSL 自動插入） |
| 型別 | 無型別 | 有型別（Audio / Control） |
| State | Global namespace | Node 內部封裝 |
| SubPatch | `pd subpatch` | SubGraph 實作 DspNode trait |
| Hot patching | 即時改連線 | 可以，需 re-schedule |
| 語言 | Visual (boxes + cords) | Text DSL + TUI 視覺化 |
| Polyphony | `clone~` / `poly~` | Polyphonic node wrapper |
| 神經網路 | nn~ external | DdspNode（burn + wgpu） |
| 作曲 | 手動拼 sequencer | 內建 section/arrange/note 語法 |
