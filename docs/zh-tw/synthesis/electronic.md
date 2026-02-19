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

| 預設 | 波形 | ADSR | 濾波器 | 效果器 | 特色 |
|------|------|------|--------|--------|------|
| Lead（主奏） | 方波 | 0.01/0.1/0.7/0.3 | LP 3 kHz | 合唱 + 延遲 | 明亮、有力 |
| Bass（低音） | 鋸齒波 | 0.005/0.1/0.8/0.1 | LP 800 Hz | — | 深沉、溫暖 |
| Pad（鋪墊） | 鋸齒波 | 0.3/0.2/0.6/1.0 | LP 2 kHz | 合唱 + 混響 | 豐潤、緩慢 |
| Chiptune（晶片音） | 方波 | 0.001/0.05/0.9/0.05 | LP 8 kHz | — | 尖銳、8-bit |

## 電吉他（Electric Guitar）— 拾音器與失真

**物理基礎**：電吉他是一種實心琴體樂器，弦的振動透過磁性拾音器（Pickup）轉換為電氣訊號。拾音器會在約 2-4 kHz 處強調一個共振峰值（具體頻率取決於拾音器類型），訊號隨後經由擴大機和效果器處理。

**演算法**：Karplus-Strong 弦模型（body_mix=0 以繞過木吉他琴體共振）-> 拾音器等化器（EQ）-> 音箱模擬低通濾波器 -> 失真（Distortion）-> 延遲（Delay）-> 混響（Reverb）。

```
Guitar strings (KS, no body) --> Pickup EQ (peaking 2.5 kHz, +8 dB)
                                            |
                                    +-------v--------+
                                    |  Cabinet LP     |
                                    |  5 kHz rolloff  |
                                    +-------+--------+
                                            |
                                    +-------v--------+
                                    |   Distortion    |
                                    |  tanh(x * 6.0)  |
                                    +-------+--------+
                                            |
                                    +-------v--------+
                                    |   Delay 350ms   |
                                    |   fb=0.25       |
                                    +-------+--------+
                                            |
                                    +-------v--------+
                                    |  Reverb d=1.2s  |
                                    +-------+--------+
                                            |
                                          output
```

### 單線圈拾音器模型

在 2.5 kHz 處使用峰值等化濾波器（Q=1.5，+8 dB）來模擬單線圈拾音器（Single-coil Pickup）的共振響應。真實的拾音器具有電感 L 和導線電容 C，它們構成一個共振電路，共振頻率為：

```
f_res = 1 / (2*pi*sqrt(LC))
```

典型數值：L ~ 3H，C ~ 500pF -> f_res ~ 4 kHz（單線圈）。我們使用 2.5 kHz 來模擬搭配較長導線、音色略為溫暖的拾音器。

### 音箱模擬

吉他擴大機的喇叭（通常為 12 吋 Celestion 型）在 4-5 kHz 以上有自然的高頻衰減。在 5 kHz 處使用 Butterworth 低通濾波器可移除原始失真產生的刺耳「嘶嘶聲」。這是真實擴大吉他音色與單純數位失真之間的關鍵差異（Yeh et al., 2008）。
