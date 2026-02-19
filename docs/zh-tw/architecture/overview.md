<!-- 翻譯自 ../../architecture/overview.md -->

# 架構概覽

以 Rust（edition 2024）實作的即時音訊合成（Audio Synthesis）與音序（Sequencing）系統。
共有 61 個原始碼檔案，超過 8,800 行程式碼。

## 模組地圖

```
src/
├── lib.rs                          Module aggregator
├── main.rs                         CLI entry point (play, export, analyze, TUI)
│
├── dsp/                            Digital Signal Processing primitives
│   ├── oscillator.rs               Waveform generator (Sine/Saw/Square/Triangle)
│   ├── envelope.rs                 ADSR + ExpDecay
│   ├── filter.rs                   BiquadFilter (LP/HP/BP/Peaking), AllpassFilter, OnePole
│   ├── delay_line.rs               Ring buffer with fractional delay interpolation
│   ├── noise.rs                    NoiseGen (LCG white), PinkNoise (Voss-McCartney)
│   ├── eq.rs                       10-band GraphicEq (ISO frequencies)
│   └── effects.rs                  Distortion, Chorus, Delay, Reverb, EffectChain
│
├── synth/                          Instrument synthesis
│   ├── instrument.rs               Instrument trait + ParamDescriptor
│   ├── voice.rs                    VoiceAllocator (polyphony management)
│   ├── params.rs                   Static parameter descriptors per instrument type
│   ├── guitar.rs                   Karplus-Strong (6-voice, configurable feedback/brightness)
│   ├── electric_guitar.rs          Guitar + pickup + cabinet + EffectChain
│   ├── piano.rs                    Commuted Waveguide (16-voice, 4 registers)
│   ├── synth_lead.rs               Subtractive synth (dual osc + ADSR + filter)
│   ├── bowed_string.rs             Waveguide bowed string (8-voice)
│   ├── sampler.rs                  Sample-based playback
│   ├── water_drop.rs               Minnaert bubble resonance
│   ├── rain.rs                     Stochastic Poisson-process rain
│   ├── drums/                      DrumKit: Kick, Snare, HiHat, Cymbal
│   └── nature/                     Wind, LeafDrop, Vegetation
│
├── sequencer/                      Song/timing management
│   ├── song.rs                     Song, TimeSignature
│   ├── track.rs                    Track, InstrumentType enum
│   ├── event.rs                    NoteEvent, ControlEvent
│   ├── note.rs                     MIDI note utilities
│   └── player.rs                   Playback engine (mix + EQ + soft clip)
│
├── audio/                          I/O and encoding
│   ├── engine.rs                   cpal real-time output + offline render
│   ├── wav.rs                      WAV file writing (16-bit PCM)
│   ├── mp3.rs                      MP3 encoding (mp3lame-encoder)
│   └── import.rs                   Decode WAV/MP3/FLAC (symphonia)
│
├── dsl/                            Domain-specific language
│   ├── parser.rs                   .bloop file parser (with @param support)
│   ├── config.rs                   TOML config loader (with [tracks.params])
│   └── preset.rs                   Preset serialization helpers (TOML export)
│
├── analysis/                       Audio analysis
│   ├── spectrum.rs                 FFT spectral analysis
│   ├── calculus.rs                 Pitch detection, RMS, derivatives
│   └── convolution.rs             Offline convolution
│
└── tui/                            Terminal user interface
    ├── app.rs                      App state machine (5 modes incl. Help)
    ├── input.rs                    Keyboard event handling + param editing
    └── views/                      PianoRoll, Timeline, Mixer, InstrumentPanel, Help
```

## 核心特徵（Trait）：`Instrument`

```rust
pub trait Instrument: Send + Sync {
    fn note_on(&mut self, note: u8, velocity: f32);
    fn note_off(&mut self, note: u8);
    fn process(&mut self) -> f32;       // Generate ONE sample
    fn name(&self) -> &str;
    fn set_sample_rate(&mut self, rate: f32);

    // Parameter system (default implementations provided)
    fn params(&self) -> Vec<ParamDescriptor> { vec![] }
    fn set_param(&mut self, id: &str, value: f32) -> Result<(), String>;
    fn get_param(&self, id: &str) -> Option<f32> { None }
}
```

所有樂器（Instrument）類型都實作此特徵。Player 以 `Vec<Box<dyn Instrument>>` 持有它們，
並針對每個音軌（Track）在每個取樣（Sample）時呼叫一次 `process()`。

### `ParamDescriptor`

每個樂器透過 `params()` 公開其可調參數：

```rust
pub struct ParamDescriptor {
    pub id: &'static str,      // Machine-readable key (e.g. "feedback")
    pub name: &'static str,    // Display name (e.g. "Feedback")
    pub min: f32, pub max: f32,
    pub default: f32, pub value: f32,
    pub unit: &'static str,    // e.g. "Hz", "ms", "" for dimensionless
    pub step: f32,             // UI increment step size
}
```

參數可透過 `Track.instrument_params: HashMap<String, f32>` 逐軌設定，
在 `.bloop` 檔案中使用 `@param key value`，或在 TOML 中透過 `[tracks.params]` 設定。

## 合成技術

| 樂器 | 技術 | 主要參考文獻 |
|---|---|---|
| 吉他（Guitar） | 延伸 Karplus-Strong 演算法 | Karplus & Strong 1983, Jaffe & Smith 1983 |
| 鋼琴（Piano） | 交換式波導合成（Commuted Waveguide Synthesis） | Smith & Van Duyne 1995 |
| 鼓組（Drums） | 模態合成（Modal Synthesis）+ 濾波噪音 | Adrien 1991 |
| 合成主奏（SynthLead） | 減法合成（Subtractive Synthesis） | Moog 1965 |
| 弓弦（BowedString） | 數位波導 + 非線性摩擦模型 | Smith 1986, McIntyre et al. 1983 |
| 電吉他（ElectricGuitar） | KS + 波形塑形失真（Waveshaping Distortion） | Karplus 1983 + Zolzer 2011 |
| 水滴（WaterDrop） | Minnaert 氣泡共振 | Minnaert 1933, Van den Doel 2005 |
| 雨（Rain） | 隨機 Poisson 過程 | Cook 2002 |
| 風（Wind） | Kolmogorov 湍流模型 | Dobashi 2003 |
| 混響（Reverb） | Schroeder 梳狀 + 全通濾波器 | Schroeder 1962 |

## DSP 基本組件

### 振盪器（Oscillator）(`dsp/oscillator.rs`)
相位累加器振盪器：`phase += freq / sample_rate`，在 1.0 處回繞。
波形：正弦波（`sin(2pi*phi)`）、鋸齒波、方波、三角波。
未實作頻帶限制——高頻會出現混疊（Aliasing）。

### 延遲線（Delay Line）(`dsp/delay_line.rs`)
環形緩衝區，具備：
- `write(sample)` — 推入寫入頭
- `read()` — 從固定延遲位置讀取（write_pos - length）
- `read_at_fractional(offset)` — 線性內插以支援非整數延遲
- `fill_with(closure)` — 批量初始化，用於激勵訊號

### 雙二階濾波器（BiquadFilter）(`dsp/filter.rs`)
直接型 I（Direct Form I）雙二階：`y[n] = (b0*x + b1*x1 + b2*x2 - a1*y1 - a2*y2) / a0`
類型：低通（LowPass）、高通（HighPass）、帶通（BandPass）、峰值（Peaking）。
係數取自 Audio EQ Cookbook。

### 全通濾波器（AllpassFilter）(`dsp/filter.rs`)
一階全通：`y[n] = a*x[n] + x[n-1] - a*y[n-1]`
用於鋼琴弦的非諧性（Inharmonicity）色散模擬。

### 單極點濾波器（OnePole）(`dsp/filter.rs`)
`y[n] = (1-coeff)*x[n] + coeff*y[n-1]`
單極點低通，用於平滑與阻尼。

### ADSR 包絡線（Envelope）(`dsp/envelope.rs`)
狀態機：Idle -> Attack（線性上升）-> Decay（指數衰減）-> Sustain -> Release（指數釋放）-> Idle。
時間追蹤：`time_in_stage += 1/sample_rate`。

### 指數衰減（ExpDecay）(`dsp/envelope.rs`)
`y[n] = y[n-1] * (1 - decay_rate/sample_rate)`
用於打擊樂：快速指數衰減。

### 噪音產生器（NoiseGen）(`dsp/noise.rs`)
線性同餘產生器（LCG）：`state = state * 1664525 + 1013904223`。
白噪音：均勻分布 [-1.0, 1.0]。

### 粉紅噪音（PinkNoise）(`dsp/noise.rs`)
Voss-McCartney 演算法：16 列累加器，每個取樣根據計數器的尾隨零位元數更新一列。
產生約 -3dB/八度的頻譜斜率。

### 效果鏈（EffectChain）(`dsp/effects.rs`)
選用的串聯處理：失真（Distortion，tanh 波形塑形）-> 合唱（Chorus，調變延遲）->
延遲（Delay，回授迴音）-> 混響（Reverb，Schroeder 4 梳狀 + 2 全通）。

## 重複的程式碼模式

以下模式在 5 個以上的樂器中重複出現，是提取為共用抽象的候選項：

### 1. 相位累加（7 處以上）
```rust
phase += 2.0 * PI * freq * dt;
if phase > 2.0 * PI { phase -= 2.0 * PI; }
```
出現於：Kick、Snare、HiHat、LeafDrop、Wind、Vegetation、WaterDrop。

### 2. 聲部求和 + 限幅（5 處以上）
```rust
let mut sum = 0.0;
for voice in &mut self.voices { sum += voice.process(); }
sum *= scale;
let output = self.effect_chain.process(sum);
output.clamp(-1.0, 1.0)
```
出現於：SynthLead、BowedString、Piano、Guitar、LeafDrop。

### 3. 手動聲部分配（3 處）
尋找空閒聲部 -> 最舊聲部竊取邏輯，各處有細微差異。
出現於：Piano、Guitar、LeafDrop。

### 4. 噪音脈衝產生（3 處以上）
播種亂數產生器 -> 加窗白噪音 -> 力度縮放。
出現於：Guitar、Piano、LeafDrop。

### 5. 強度/力度限幅（3 處）
```rust
self.intensity = velocity.clamp(0.0, 1.0);
```
出現於：Wind、Rain、Vegetation。

> 更深入的架構分析請參閱 [withers_doc/09_架構文件](../../withers_doc/09_架構文件_zh_tw.md)
