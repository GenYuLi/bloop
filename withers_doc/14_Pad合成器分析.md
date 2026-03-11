# 14. Pad 合成器分析

> 日期：2026-03-07

## 1. 現況

`SynthPad` 不是獨立樂器，而是 `SynthLead::pad()` 的 preset 變體。

### 架構

```
SynthLead (VoiceAllocator<SynthVoice>, 16 voices)
  └── SynthVoice
       ├── PhaseAccumulator × 2 (osc1 + osc2, 相差 12 cents)
       ├── ADSR (amplitude envelope)
       └── 共用 BiquadFilter (LP 2000Hz, Q=0.707)
  └── EffectChain
       ├── Chorus (rate=0.8Hz, depth=3.0ms, mix=0.4)
       └── Reverb (decay=2.5s, mix=0.3)
```

### Pad 與 Lead 的差異

| 參數 | Lead | Pad |
|------|------|-----|
| Waveform | Saw | Saw |
| Detune | 8 cents | 12 cents |
| Filter cutoff | 3000 Hz | 2000 Hz |
| Attack | 10 ms | 300 ms |
| Decay | 100 ms | 200 ms |
| Sustain | 0.7 | 0.6 |
| Release | 300 ms | 1000 ms |
| Chorus | 無 | rate=0.8, depth=3.0 |
| Reverb | 無 | decay=2.5s |

### 可調參數（共 7 個）

`detune_cents`, `filter_cutoff`, `filter_q`, `adsr_a`, `adsr_d`, `adsr_s`, `adsr_r`

---

## 2. 問題分析

### 2.1 只有 2 個振盪器

真實 Pad 音色的核心是 **Supersaw**（7+ 個去調振盪器疊加）。
Roland JP-8000 的 Supersaw = 7 個 saw wave，去調量呈非均勻分佈。
我們只有 2 個，聽起來薄且缺乏 texture。

### 2.2 缺少濾波器包絡

真實 Pad 的特徵聲音來自 **filter sweep**：
- 音量 ADSR 控制整體動態
- 濾波器 ADSR **獨立**控制 cutoff 變化

典型用法：cutoff 從 500Hz 慢慢打開到 4kHz（filter attack = 2-4 秒），
產生「聲音從暗到亮逐漸展開」的經典 Pad 效果。

我們只有固定 cutoff（2000Hz），完全沒有 sweep。

### 2.3 缺少 LFO 調變

真實 Pad 大量使用 LFO：
- **LFO → cutoff**：自動 wah-wah，最常見的 Pad 調變
- **LFO → amplitude**：tremolo，加入律動感
- **LFO → pitch**：vibrato（吉他已有基礎）

我們完全沒有 LFO（除了 Chorus 內部的固定 LFO）。

### 2.4 波形單一

只有 Saw。缺少：
- **Square / Pulse**：空心、管風琴感
- **Triangle**：柔和的弦樂 Pad
- **Wavetable**：現代 Pad 合成器標配（Serum, Vital 的核心）

### 2.5 缺少 Sub-oscillator

低頻薄弱。大多數硬體合成器（Moog Sub 37, Korg Minilogue）
都有 -1 octave sub-osc 加底部厚度。

### 2.6 Mono 輸出

所有合成都是 mono 混音後才加 Chorus/Reverb。
真實 Pad 在振盪器層就有 stereo spread（左右分配 unison voices）。

---

## 3. 與真實 Pad 音色的差距

### 對照：Roland JP-8000 Supersaw Pad

| 特性 | JP-8000 | Bloop SynthPad |
|------|---------|---------------|
| 振盪器數 | 7 per voice | 2 per voice |
| 去調分佈 | 非均勻 profile | 均勻 ±12 cents |
| 濾波器包絡 | 獨立 ADSR | 無 |
| LFO 目標 | cutoff/amp/pitch | 無 |
| Sub-osc | 有 (-1 oct) | 無 |
| Stereo | voice panning | mono |
| 音色描述 | 厚實、溫暖、有空間感 | 薄、平、缺乏動態 |

### 對照：Korg Minilogue Pad

| 特性 | Minilogue | Bloop SynthPad |
|------|-----------|---------------|
| 振盪器 | 2 VCO + ring mod | 2 PhaseAccumulator |
| 波形 | Saw/Tri/Square/Noise | Saw only |
| Filter | 2-pole LPF + HPF | 1× biquad LPF |
| Mod routing | LFO→多目標 | 無 |
| Delay/Mod FX | Tape delay + chorus/ensemble/phaser | Chorus + Reverb |

---

## 4. 改進路線

### Priority 1：Supersaw / Unison 引擎

新建 `src/synth/synth_pad.rs`，不再共用 `SynthLead`。

核心：`UnisonOsc` — 可配置 voice count (1-7) 的去調振盪器組。

```
UnisonOsc { voices: 7, spread: 0.5 }
  ├── osc[0]: center frequency (f₀)
  ├── osc[1]: f₀ × (1 + spread × d₁)     d₁ = 0.015
  ├── osc[2]: f₀ × (1 - spread × d₁)
  ├── osc[3]: f₀ × (1 + spread × d₂)     d₂ = 0.042
  ├── osc[4]: f₀ × (1 - spread × d₂)
  ├── osc[5]: f₀ × (1 + spread × d₃)     d₃ = 0.073
  └── osc[6]: f₀ × (1 - spread × d₃)

混音比：center = 1.0, 內側 = 0.85, 外側 = 0.7 (Roland profile)
```

去調係數 d₁-d₃ 來自 Roland Supersaw 分析（Adam Szabo 2010）。

### Priority 2：濾波器包絡

獨立的 filter ADSR，控制 cutoff 在 `base_cutoff` 到 `base_cutoff + env_amount × range` 之間 sweep。

```
cutoff(t) = base_cutoff + filter_env(t) × env_amount × (max_cutoff - base_cutoff)
```

### Priority 3：LFO 調變

通用 LFO（sine/tri/square）可路由到 cutoff / amplitude / pitch。

### Priority 4：波形 + Sub-osc

多波形支援 + -1 octave sub-oscillator。

### Priority 5：Stereo width

Unison voices 左右分配 + Haas effect。

---

## 5. 實作預估

| 項目 | 新增/修改 | 複雜度 |
|------|----------|--------|
| `synth_pad.rs` | 新建 | 中 |
| `UnisonOsc` | 新建（或 DSP node） | 中 |
| Filter envelope | ADSR 複用 | 低 |
| LFO routing | 新建 | 中 |
| InstrumentType + factory | 修改 | 低 |
| ParamDescriptor | 修改 | 低 |
| DSL parser mapping | 已有 `"pad"` | 無 |

預計可在 Bloop 主線獨立進行，不依賴 bloop-phys 子專案。

---

## 6. 參考資源

- Adam Szabo, "How to Emulate the Super Saw", 2010 — Roland JP-8000 Supersaw 逆向工程
- Gordon Reid, "Synth Secrets" (Sound On Sound) — Pad 合成教學
- Vital synth (open source, GPL-3) — 現代 wavetable + unison 實作參考
- Surge XT (open source, GPL-3) — 多引擎合成器，unison + filter routing
