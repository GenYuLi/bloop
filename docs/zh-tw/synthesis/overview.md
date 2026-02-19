<!-- 翻譯自 ../../synthesis/overview.md -->

# 合成原理 — 總覽

本文件是 Bloop 中所有聲音引擎的參考手冊：每種樂器（Instrument）與自然音景背後的物理學、模擬這些物理現象的 DSP 演算法，以及影響結果的關鍵參數。

## 物理建模與取樣的比較

傳統取樣器（Sampler）錄製真實樂器的聲音，然後回放片段。
物理建模合成器（Physical Modelling Synthesizer）則在即時運算中求解（簡化的）物理方程式。Bloop 全面採用物理建模：

| 方式 | 優點 | 缺點 |
|------|------|------|
| 取樣 | 逼真的音色、低 CPU 負載 | 記憶體用量大、表現力有限 |
| 物理建模 | 極低記憶體用量、無限的表現力、動態響應 | CPU 負載較高、需要仔細調校 |

Bloop 中的每一種樂器都是物理模型。沒有任何內建的音訊取樣
（除了可選的 `Sampler` 樂器，可載入使用者提供的檔案）。

## DSP 基礎

### 延遲線（Delay Line）

一個環形緩衝區（Ring Buffer），儲存 N 個取樣並在 N 個取樣之後輸出。
這是所有振動弦模型（Karplus-Strong、波導）的基礎元件。

**分數延遲（Fractional Delay）** — 當所需的週期不是整數取樣數時，對相鄰緩衝區位置進行線性內插（Linear Interpolation）來校正音高。如果沒有這個處理，高音會嚴重走音。

```
period_samples = sample_rate / frequency
int_part  = floor(period_samples)
frac_part = period_samples - int_part

output = buffer[read] * (1 - frac) + buffer[read - 1] * frac
```

### 濾波器（Filter）

| 類型 | 轉移函數 | 在 Bloop 中的用途 |
|------|----------|-------------------|
| 單極點低通（One-pole LP） | `y[n] = (1-a)x[n] + a*y[n-1]` | 弦的阻尼（吉他、鋼琴） |
| 雙二階低通/高通/帶通（Biquad LP/HP/BP） | 二階 IIR（Audio EQ Cookbook） | 琴槌塑形、琴體共鳴、頻譜塑形 |
| 雙二階峰值（Biquad Peaking） | 參數等化器鐘形（Parametric EQ Bell） | 軌道與主控等化器 |
| 全通（Allpass） | `y[n] = a*x[n] + x[n-1] - a*y[n-1]` | 鋼琴弦的色散 |

**全通濾波器（Allpass Filter）** 讓所有頻率以相同振幅通過，但會改變其相位。在回授迴路中（例如鋼琴弦的延遲線），這種相位偏移使較高的泛音到達的時間略有不同，產生**非諧性（Inharmonicity）** — 這就是鋼琴弦特有的金屬光澤感。

### 包絡線（Envelope）

Bloop 中的大多數音色使用簡單的指數衰減：

```
amplitude = e^(-decay_rate * t)
```

這模擬了振動系統中自然的能量損失。
某些樂器（大鼓、水滴）也使用音高包絡線，隨時間掃頻。

### 噪音源（Noise Source）

- **白噪音（White Noise）** — 平坦頻譜，每個頻率具有相等能量。基於線性同餘產生器（LCG）的偽隨機數
  （`state = state * 1664525 + 1013904223`）。用於激勵脈衝、小鼓鋼線、腳踏鈸的金屬質感。
- **粉紅噪音（Pink Noise）** — 每八度衰減 -3 dB（Voss-McCartney 演算法，16 列）。
  更接近自然聲音。用於風聲、雨的環境聲暈、植被聲。
