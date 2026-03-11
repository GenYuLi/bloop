<!-- 翻譯自 ../../synthesis/electronic.md -->

# 電子樂器

## 合成器主奏音色（Synth Lead）— 減法合成

**物理基礎**：減法合成（Subtractive Synthesis）從諧波豐富的波形（鋸齒波、方波）出發，透過濾波器（Filter）去除不需要的頻率來雕塑所需的音色 — 這與加法合成（Additive Synthesis）的方式正好相反。

**演算法**：雙振盪器（Oscillator）減法合成器，搭配 ADSR 包絡線（Envelope）。

```
osc1 (waveform @ freq) -----+
                              +-- mix 50/50 --> ADSR envelope --> LP filter --> effects
osc2 (waveform @ freq*detune) +
```

### 振盪器失諧

第二個振盪器會以可設定的音分（Cents）數進行失諧。由於兩個幾乎相同的頻率之間產生拍頻（Beating），這會創造出合唱（Chorus）般的加厚效果。

```
detune_ratio = 2^(cents / 1200)
osc2_freq = osc1_freq * detune_ratio
```

### 預設音色

| 預設 | DSL 名稱 | 波形 | ADSR | 濾波器 | 效果器 | 特色 |
|------|----------|------|------|--------|--------|------|
| Lead（主奏） | `synth` / `lead` / `synth_lead` | 方波 | 0.01/0.1/0.7/0.3 | LP 3 kHz | 合唱 + 延遲 | 明亮、有力 |
| Bass（低音） | `bass` / `synth_bass` | 鋸齒波 | 0.005/0.1/0.8/0.1 | LP 800 Hz | — | 深沉、溫暖 |
| Chiptune（晶片音） | `chiptune` / `chip` / `synth_chip` | 方波 | 0.001/0.05/0.9/0.05 | LP 8 kHz | — | 尖銳、8-bit |

**可編輯參數**（7 個，所有預設共享）：

| 參數 | 預設值 | 範圍 | 說明 |
|------|--------|------|------|
| `detune_cents` | 8.0 | 0.0-50.0 cents | osc1 與 osc2 之間的失諧 |
| `filter_cutoff` | 3000.0 | 100-12000 Hz | 低通濾波器截止頻率 |
| `filter_q` | 0.707 | 0.1-10.0 | 濾波器共振 |
| `adsr_a` | 0.01 | 0.001-2.0 s | 起音時間 |
| `adsr_d` | 0.1 | 0.001-2.0 s | 衰減時間 |
| `adsr_s` | 0.7 | 0.0-1.0 | 持續音量 |
| `adsr_r` | 0.3 | 0.01-5.0 s | 釋音時間 |

---

## 合成器鋪底音（Synth Pad）— 7 聲 Supersaw 齊奏

> DSL 名稱：`pad`、`synth_pad`

**物理基礎**：Pad 音色透過堆疊多個微調失諧的振盪器（齊奏，Unison）來營造厚實、演變的質感。Roland JP-8000 的 Supersaw 在 1996 年普及了這種方式。

**演算法**：7 聲齊奏鋸齒波振盪器（Roland 風格失諧曲線）→ 獨立振幅與濾波器 ADSR 包絡 → 低通濾波器 → LFO 調變 → 立體聲效果（Chorus + Delay + Reverb）。

SynthPad 是 Bloop 中第一個**原生立體聲樂器** — 7 個齊奏聲部透過 `stereo_width` 分佈在左右聲道。

```
        Voice 1 (L far)  ───┐
        Voice 2 (L mid)  ───┤
        Voice 3 (L near) ───┤
        Voice 4 (center) ───┼──> Mix ──> LP Filter ──> Amp Env ──> Effects
        Voice 5 (R near) ───┤       ↑                                 |
        Voice 6 (R mid)  ───┤  Filter Env                        Chorus
        Voice 7 (R far)  ───┘  (cutoff sweep)                    Delay
              +                                                   Reverb
        Sub-oscillator ──────┘                                      |
        (-1 oct sine)                                            output
                                                              [L]    [R]
```

### 齊奏失諧曲線

7 個聲部使用 Roland 風格分佈，中心附近失諧較小（溫暖），邊緣失諧較大：

```
Voice:   1      2      3      4      5      6      7
失諧:  -1.0   -0.56  -0.23  0.00  +0.23  +0.56  +1.0  (× spread)
Pan:   -width  ...    ...   0.0   ...    ...   +width
```

### 濾波器 ADSR

獨立於振幅包絡。控制低通截止頻率的掃頻：

```
cutoff(t) = base_cutoff + filter_env_amount × filter_envelope(t)
```

這產生了 Pad 音色特有的「漸開」聲音 — 緩慢的濾波器起音逐漸顯露泛音。

### 預設

| 預設 | 值 | 特色 | 主要設定 |
|------|-----|------|---------|
| Default（預設） | 0 | 平衡 Supersaw | 7 聲, spread 0.5, cutoff 800 Hz |
| Warm（溫暖） | 1 | 暗沉、豐潤 | 較低截止（500 Hz），較慢濾波器起音 |
| Bright（明亮） | 2 | 閃爍感 | 較高截止（2000 Hz），更多濾波器包絡 |
| Dark（暗沉） | 3 | 深沉、環境 | 極低截止（300 Hz），長釋音 |
| Strings（弦樂） | 4 | 管弦樂 Pad | 三角波，較少失諧，中等截止 |

**可編輯參數**（23 個）：

| 參數 | 預設值 | 範圍 | 說明 |
|------|--------|------|------|
| `preset` | 0 | 0-4 | 預設（0=Default, 1=Warm, 2=Bright, 3=Dark, 4=Strings） |
| `unison_voices` | 7 | 1-7 | 齊奏聲部數 |
| `detune_spread` | 0.5 | 0.0-1.0 | 齊奏失諧寬度 |
| `stereo_width` | 0.7 | 0.0-1.0 | 左右立體聲展開（0=單聲道, 1=完全展開） |
| `sub_level` | 0.3 | 0.0-1.0 | 次振盪器音量（-1 八度正弦波） |
| `filter_cutoff` | 800.0 | 20-12000 Hz | 基礎濾波器截止頻率 |
| `filter_q` | 0.707 | 0.1-10.0 | 濾波器共振 |
| `filter_env_amount` | 3000.0 | 0-8000 Hz | 濾波器包絡掃頻範圍 |
| `amp_a` | 0.4 | 0.01-4.0 s | 振幅起音 |
| `amp_d` | 0.3 | 0.01-4.0 s | 振幅衰減 |
| `amp_s` | 0.7 | 0.0-1.0 | 振幅持續 |
| `amp_r` | 1.5 | 0.05-8.0 s | 振幅釋音 |
| `filt_a` | 0.8 | 0.01-6.0 s | 濾波器起音 |
| `filt_d` | 1.0 | 0.01-6.0 s | 濾波器衰減 |
| `filt_s` | 0.3 | 0.0-1.0 | 濾波器持續 |
| `filt_r` | 2.0 | 0.05-8.0 s | 濾波器釋音 |
| `lfo_rate` | 0.3 | 0.01-10.0 Hz | LFO 速度 |
| `lfo_depth` | 0.0 | 0.0-4000.0 | LFO 深度（截止頻率調變） |
| `chorus_mix` | 0.35 | 0.0-1.0 | 合唱效果乾/濕比 |
| `delay_time` | 0.4 | 0.05-1.0 s | 延遲時間 |
| `delay_feedback` | 0.3 | 0.0-0.9 | 延遲回授 |
| `delay_mix` | 0.15 | 0.0-1.0 | 延遲乾/濕比 |
| `reverb_decay` | 3.0 | 0.1-8.0 s | 混響衰減 |
| `reverb_mix` | 0.25 | 0.0-1.0 | 混響乾/濕比 |

典型設定：
```
# 溫暖演變 Pad
@param preset 1
@param filter_cutoff 500
@param filt_a 1.5
@param stereo_width 0.8
@param reverb_mix 0.3

# 明亮閃爍 Pad
@param preset 2
@param filter_cutoff 2000
@param filter_env_amount 5000
@param lfo_rate 0.5
@param lfo_depth 500

# 暗沉環境質感
@param preset 3
@param amp_a 1.0
@param amp_r 4.0
@param reverb_decay 6.0
@param reverb_mix 0.4
```

---

## 電吉他（Electric Guitar）— RLC 拾音器 + 真空管擴大機

> DSL 名稱：`electric_guitar`、`eguitar`、`distortion_guitar`

**物理基礎**：電吉他的實心琴體幾乎不產生聲學共振。磁性拾音器透過電磁感應將弦速度（dΦ/dt）轉換為電氣訊號。線圈電感 L、導線電容 C 和電阻 R 構成 RLC 共振電路。

**演算法**：AcousticGuitar 核心（body_mix=0）→ PickupModel RLC → MultiStageDistortion（3 級非對稱真空管）→ ToneStack → CabinetModel → Delay + Reverb。

詳見[弦樂器 — 電吉他](strings.md#電吉他electric-guitar-rlc-拾音器--真空管擴大機模型)的完整訊號流程圖、拾音器 RLC 物理、擴大機預設與參數表。

### 與木吉他的主要差異

- `body_mix` 內部設為 0（無聲學琴體共振）
- PickupModel 加入 +6dB/oct 速度感測傾斜 + RLC 共振峰值
- MultiStageDistortion 使用 3 個串聯非對稱 waveshaper，模擬真空管的偶次諧波生成
- ToneStack 提供獨立 Bass/Mid/Treble 控制
- CabinetModel 模擬喇叭高頻衰減（LP 4.5 kHz + 臨場感峰值）
- 4 個擴大機預設：Clean (1.5)、Crunch (5.0)、Overdrive (10.0)、HighGain (16.0)

參考文獻：Horton & Moore 2009, Zollner "Physics of the Electric Guitar", Yeh et al. 2008。
