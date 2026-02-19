# Bloop 架構文件

即時音訊合成與編曲系統，使用 Rust (edition 2024) 撰寫。
9,741 行程式碼，62 個原始碼檔案。

---

## 模組地圖

```
src/
├── lib.rs                          模組彙總
├── main.rs                         CLI 入口（play, export, analyze, TUI）
│
├── dsp/                            數位訊號處理基礎元件
│   ├── oscillator.rs               波形產生器（Sine/Saw/Square/Triangle）
│   ├── envelope.rs                 ADSR + ExpDecay 包絡
│   ├── filter.rs                   BiquadFilter(LP/HP/BP/Peaking), AllpassFilter, OnePole
│   ├── delay_line.rs               環形緩衝區（含分數延遲插值）
│   ├── noise.rs                    NoiseGen(LCG 白噪音), PinkNoise(Voss-McCartney)
│   ├── eq.rs                       10 頻段 GraphicEq（ISO 頻率）
│   └── effects.rs                  Distortion, Chorus, Delay, Reverb, EffectChain
│
├── synth/                          樂器合成
│   ├── instrument.rs               Instrument trait + ParamDescriptor 定義
│   ├── voice.rs                    VoiceAllocator（多聲部管理）
│   ├── polyphonic.rs               Voice trait + PolyphonicInstrument<V>（泛型多聲部包裝器）
│   ├── params.rs                   靜態參數描述（default_params()、各樂器預設參數表）
│   ├── guitar.rs                   Karplus-Strong（6 聲部，可調 feedback/brightness）
│   ├── electric_guitar.rs          Guitar + 拾音器 + 音箱 + EffectChain + 參數委託
│   ├── piano.rs                    Commuted Waveguide（16 聲部，4 音域，含 brightness）
│   ├── synth_lead.rs               減法合成（雙振盪器 + ADSR + 7 個參數）
│   ├── bowed_string.rs             波導弓弦（8 聲部）
│   ├── sampler.rs                  取樣播放
│   ├── water_drop.rs               水滴（Minnaert 共振）
│   ├── rain.rs                     雨聲（Poisson 過程）
│   ├── drums/                      鼓組：Kick, Snare, HiHat, Cymbal
│   └── nature/                     自然音效：Wind, LeafDrop, Vegetation
│
├── sequencer/                      曲序/計時管理
│   ├── song.rs                     Song, TimeSignature
│   ├── track.rs                    Track, InstrumentType enum
│   ├── event.rs                    NoteEvent, ControlEvent
│   ├── note.rs                     MIDI 音符工具
│   └── player.rs                   播放引擎（混音 + EQ + 軟切削）
│
├── audio/                          I/O 和編碼
│   ├── engine.rs                   cpal 即時輸出 + 離線渲染
│   ├── wav.rs                      WAV 寫入（16-bit PCM）
│   ├── mp3.rs                      MP3 編碼（mp3lame-encoder）
│   └── import.rs                   解碼 WAV/MP3/FLAC（symphonia）
│
├── dsl/                            領域特定語言
│   ├── parser.rs                   .bloop 檔案解析器（含 @param、和弦、重複語法）
│   ├── token.rs                    詞法分析器（Tokenizer）
│   ├── config.rs                   TOML 設定載入器（含 [tracks.params]）
│   └── preset.rs                   Preset 序列化工具（TOML 格式匯出/匯入）
│
├── analysis/                       音訊分析
│   ├── spectrum.rs                 FFT 頻譜分析
│   ├── calculus.rs                 音高偵測、RMS、微分/積分
│   └── convolution.rs              離線卷積
│
└── tui/                            終端使用者介面
    ├── app.rs                      App 狀態機（5 模式含 Help）
    ├── input.rs                    鍵盤事件 + 參數編輯 + 預覽 + 儲存
    └── views/                      PianoRoll, Timeline, Mixer, InstrumentPanel, Help
```

---

## 核心 Trait：`Instrument`

```rust
pub trait Instrument: Send + Sync {
    fn note_on(&mut self, note: u8, velocity: f32);
    fn note_off(&mut self, note: u8);
    fn process(&mut self) -> f32;       // 產生一個 sample
    fn name(&self) -> &str;
    fn set_sample_rate(&mut self, rate: f32);

    // 參數系統（提供預設實作）
    fn params(&self) -> Vec<ParamDescriptor>;
    fn set_param(&mut self, id: &str, value: f32) -> Result<(), String>;
    fn get_param(&self, id: &str) -> Option<f32>;
}
```

所有樂器類型都實作此 trait。Player 以 `Vec<Box<dyn Instrument>>`
持有它們，每個 sample 對每個 track 呼叫一次 `process()`。

### 參數系統

`ParamDescriptor` 描述每個可編輯參數（id, 名稱, 範圍, 預設值, 步進, 單位）。
參數可透過以下方式設定：
- **TUI**：Instrument Panel（按 `4`）中即時編輯
- **.bloop DSL**：`@param key value` 指令
- **TOML**：`[tracks.params]` 區段
- **Track struct**：`instrument_params: HashMap<String, f32>`

Player 在建構樂器時自動套用 `track.instrument_params` 中的參數覆寫。

---

## 音訊處理管線

```
Song（軌道 + 事件 + 速度）
  │
  ▼
Player::new(song)
  ├── create_instrument(type, sample_rate) 建立樂器
  ├── 套用 track.instrument_params（set_param）
  ├── 每個 track 建立一個 GraphicEq
  └── 建立 master GraphicEq

Player::next_sample(song)        ← 每秒呼叫 44,100 次
  │
  ├── current_beat = sample / rate × tempo / 60
  │
  ├── 對每個 track：
  │   ├── [AudioFile] → 從緩衝區讀取
  │   └── [Instrument]
  │       ├── 依拍點觸發 note_on/note_off
  │       ├── instrument.process() → 1 個 sample
  │       ├── 軌道 EQ → process(sample)
  │       └── × 軌道音量 → 加入混音
  │
  ├── master EQ → process(mix)
  └── soft_clip(mix) → 輸出
```

**關鍵特性**：核心為**逐樣本處理**。每次 `process()` 呼叫
恰好產生一個 `f32`。Player 也支援 `render_block()`（BLOCK_SIZE=64）
以減少 vtable 開銷。

---

## 合成技術對照表

| 樂器 | 技術 | 關鍵參考文獻 |
|------|------|-------------|
| 吉他 | 延伸 Karplus-Strong | Karplus & Strong 1983, Jaffe & Smith 1983 |
| 鋼琴 | Commuted Waveguide 合成 | Smith & Van Duyne 1995 |
| 鼓組 | 模態合成 + 濾波噪音 | Adrien 1991 |
| 合成器 | 減法合成 | Moog 1965 |
| 弓弦 | 數位波導 + 非線性摩擦 | Smith 1986, McIntyre et al. 1983 |
| 電吉他 | KS + Waveshaping 失真 | Karplus 1983 + Zölzer 2011 |
| 水滴 | Minnaert 氣泡共振 | Minnaert 1933, Van den Doel 2005 |
| 雨聲 | 隨機 Poisson 過程 | Cook 2002 |
| 風聲 | Kolmogorov 湍流 | Dobashi 2003 |
| 混響 | Schroeder Comb+Allpass | Schroeder 1962 |

---

## 多聲部模式（目前）

四種不同的做法並存：

### 模式 A：手動 Voice 列表（Guitar, Piano）
每個樂器自己實作 voice 搜尋、分配、偷取。

### 模式 B：VoiceAllocator（SynthLead）
使用共享的 `VoiceAllocator`，但 voice 資料（oscillators, envelopes）
分別存在平行的固定陣列裡。

### 模式 C：固定路由（DrumKit）
沒有 voice 管理——每種鼓是由 MIDI note 觸發的單例。

### 模式 D：PolyphonicInstrument 包裝器（BowedString, LeafDrop）
使用泛型 `PolyphonicInstrument<V: Voice>` 包裝器，自動處理 voice 分配、
加總和效果器鏈。各 Voice 實作只需關注單一音符的合成邏輯。

---

## 噪音激勵模式（目前）

### 脈衝填充（Guitar, Piano）
在 note_on 時用塑形白噪音填充延遲線。

### 逐樣本連續（Drums, Wind, Rain）
每個 sample 產生噪音，用濾波器塑形。

### 無噪音（SynthLead, WaterDrop, BowedString）
SynthLead 用振盪器，WaterDrop 用正弦掃頻，BowedString 靠摩擦自持振盪。

---

## DSP 元件說明

| 元件 | 說明 |
|------|------|
| **Oscillator** | 相位累加振盪器：`phase += freq / sample_rate`，1.0 時歸零 |
| **DelayLine** | 環形緩衝區，支援分數延遲線性插值，`for_frequency()` 自動計算長度 |
| **BiquadFilter** | Direct Form I 二階 IIR：`y[n] = b0·x + b1·x1 + b2·x2 - a1·y1 - a2·y2` |
| **AllpassFilter** | 一階全通：`y[n] = a·x[n] + x[n-1] - a·y[n-1]`（鋼琴弦色散） |
| **OnePole** | `y[n] = (1-c)·x[n] + c·y[n-1]`（平滑和阻尼） |
| **ADSR** | 狀態機：Idle → Attack(線性) → Decay(線性) → Sustain → Release(線性) → Idle |
| **ExpDecay** | `level = e^(-rate × time)`（打擊樂器用） |
| **NoiseGen** | LCG 隨機數：`state = state × 1664525 + 1013904223`，白噪音 [-1, 1] |
| **PinkNoise** | Voss-McCartney 16 行累加，≈ -3dB/octave |
| **EffectChain** | 可選串聯：Distortion(tanh) → Chorus(調制延遲) → Delay(回授) → Reverb(Schroeder) |

---

## 外部依賴

| 套件 | 用途 |
|------|------|
| `cpal` | 跨平台即時音訊 I/O |
| `symphonia` | 音訊檔案解碼（WAV/MP3/FLAC） |
| `mp3lame-encoder` | MP3 編碼 |
| `serde` + `toml` | TOML 設定檔解析 |
| `ratatui` + `crossterm` | 終端 UI 渲染 |
| `winnow` | 列於 Cargo.toml 但**程式碼中未使用**（可移除） |

---

## 檔案格式：.bloop DSL

```
@tempo 120
@time 4/4

track melody guitar {
  @param feedback 0.9998
  @param brightness 0.7
  C4:q D4:q E4:q G4:q |
  E4:h G4:h |
}

track beat drums {
  K _ S _ K _ S _ | H H H H
}
```

指令：`@tempo <BPM>`, `@time <N/D>`。
軌道：`track <名稱> <樂器> { ... }`。
旋律音符：`<音名>:<時值>`（如 `C4:q`=四分音符, `E4:h`=二分）。休止：`_:q`。
鼓組：`K`(大鼓) `S`(小鼓) `H`(踩鈸) `O`(開踩鈸) `C`(銅鈸) `_`(休止)。
每軌參數：`@param <key> <value>`（在 track 區塊內）。

### TOML 參數支援

```toml
[[tracks]]
name = "lead"
instrument = "guitar"

[tracks.params]
feedback = 0.9998
brightness = 0.7
```
