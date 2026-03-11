# 06 — 感知音訊品質度量研究報告

> bloop-phys 物理建模合成器 — 音訊品質評估框架設計
> 日期：2026-03-07

---

## 目錄

1. [研究動機與範圍](#1-研究動機與範圍)
2. [Log-Spectral Distance (LSD)](#2-log-spectral-distance-lsd)
3. [MFCC 距離](#3-mfcc-距離)
4. [Zimtohrli (Google)](#4-zimtohrli-google)
5. [ViSQOL (Google)](#5-visqol-google)
6. [PESQ / POLQA / PEAQ](#6-pesq--polqa--peaq)
7. [Essentia 頻譜特徵](#7-essentia-頻譜特徵)
8. [Dynamic Time Warping (DTW)](#8-dynamic-time-warping-dtw)
9. [Frechet Audio Distance (FAD)](#9-fréchet-audio-distance-fad)
10. [Multi-Resolution STFT Loss](#10-multi-resolution-stft-loss)
11. [度量指標比較表](#11-度量指標比較表)
12. [Rust 生態系評估](#12-rust-生態系評估)
13. [推薦管線設計](#13-推薦管線設計)
14. [關鍵演算法虛擬碼](#14-關鍵演算法虛擬碼)
15. [參考資料與連結](#15-參考資料與連結)

---

## 1. 研究動機與範圍

### 1.1 問題定義

bloop-phys 是基於物理建模的合成器，需要客觀量化「合成鋼琴/吉他 vs 真實錄音」的音色相似度。目前僅依賴人耳聽測（Human-in-the-Loop），無法在 CI 中自動化回歸測試。

### 1.2 需求

| 需求 | 說明 |
|------|------|
| 頻譜精確度 | 泛音結構、能量包絡是否匹配 |
| 時間精確度 | 起音(attack)、衰減(decay)、雙衰減(dual-decay)是否正確 |
| 感知相似度 | 人耳聽起來是否「像」該樂器 |
| 自動化 | 可整合進 `cargo test`，無需人工介入 |
| 效能 | CI 環境下 10 秒音訊比對 < 5 秒 |

### 1.3 我們的使用情境 vs 一般音訊品質評估

一般音訊品質評估（如 codec 壓縮品質）是在「同一訊號」的降質版本間比較。我們的情境不同——我們比較的是：

- **合成訊號** vs **真實錄音**：兩者來源完全不同
- 頻率響應可能有系統性偏差（如鋼琴缺少 soundboard 共振）
- 時間包絡可能有結構性差異（如缺少雙衰減）

因此，我們需要的不是 codec 品質分數（MOS 1-5），而是**音色距離度量**（timbral distance metric）。

---

## 2. Log-Spectral Distance (LSD)

### 2.1 定義與公式

Log-Spectral Distance（對數頻譜距離）衡量兩個功率頻譜之間的距離。

**連續形式（L2 範數，dB 單位）**：

```
D_LSD = sqrt( (1/2π) ∫_{-π}^{π} [10·log₁₀(P(ω)/P̂(ω))]² dω )
```

**離散形式（實作用）**：

```
D_LSD = sqrt( (1/K) Σ_{k=0}^{K-1} [10·log₁₀(|X(k)|²/|X̂(k)|²)]² )
```

其中：
- `P(ω)`, `P̂(ω)` = 參考與測試訊號的功率頻譜
- `K` = FFT bin 數量（通常取 N/2+1）
- `|X(k)|²` = 第 k 個 bin 的功率

**等價關係**：LSD 等於 cepstral distance（倒頻譜距離），因 Parseval 定理成立。

### 2.2 品質閾值

語音編碼領域的標準閾值（來源：ITU 語音編碼研究）：

| LSD (dB) | 品質等級 | 說明 |
|-----------|---------|------|
| < 1.0 | 透明（Transparent） | 人耳幾乎無法區分 |
| 1.0 - 2.0 | 優良 | 僅專家在 A/B 比對時能察覺 |
| 2.0 - 4.0 | 可接受 | 一般聽眾可能察覺差異 |
| > 4.0 | 明顯失真 | 大部分人都能感受到差異 |

**語音編碼的「透明品質」標準**：
- 平均 SD <= 1 dB
- 無 frame 的 SD 超過 4 dB
- SD 在 2-4 dB 之間的 frame 佔比 < 2%

> 注意：這些閾值來自語音編碼。物理建模合成器的閾值需要自行校準，因為合成與真實錄音本質不同。建議先建立 baseline，再根據聽測結果調整閾值。

### 2.3 優缺點

| 優點 | 缺點 |
|------|------|
| 公式簡單、計算快速 | 不建模人耳感知（如等響度曲線） |
| 對稱性（不像 Itakura-Saito 距離） | 對所有頻率一視同仁（人耳對 2-5kHz 更敏感） |
| 與 cepstral distance 等價 | 無法處理時間偏移 |
| 容易實作、無需外部依賴 | 對相位不敏感（僅看 magnitude） |
| 有成熟的品質閾值可參考 | 無法區分「不同但好聽」vs「不同且難聽」 |

### 2.4 實作複雜度

**難度：低**。只需 FFT + 逐 bin 運算。

```
依賴：FFT 庫（rustfft）
程式碼量：~50 行
執行速度：10 秒音訊 < 50ms
```

---

## 3. MFCC 距離

### 3.1 MFCC 計算流程

MFCC（Mel-Frequency Cepstral Coefficients）模擬人耳的頻率感知，是音色比較的核心特徵。

**計算步驟**：

```
1. 預加重 (Pre-emphasis)
   y[n] = x[n] - α·x[n-1]，α ≈ 0.97

2. 分幀 (Framing)
   幀長 20-40ms（典型 25ms = 1102 samples @44.1kHz）
   幀移 10ms（50% 重疊）

3. 加窗 (Windowing)
   Hamming window: w[n] = 0.54 - 0.46·cos(2πn/(N-1))

4. FFT
   N = 2048（zero-padding if needed）

5. Mel 濾波器組 (Mel filterbank)
   26-40 個三角濾波器，等距分布於 Mel 頻率軸
   Mel(f) = 2595 · log₁₀(1 + f/700)

6. 取對數
   log_mel[i] = log(Σ_k |X(k)|² · H_i(k))

7. DCT (離散餘弦轉換)
   mfcc[j] = Σ_{i=0}^{M-1} log_mel[i] · cos(π·j·(i+0.5)/M)

8. 保留前 N 個係數
   通常 13 個（語音辨識）或 20-40 個（音色分析）
```

### 3.2 係數數量選擇

| 係數數量 | 用途 | 建議 |
|----------|------|------|
| 13 | 語音辨識（phoneme 資訊） | 不適合樂器比較 |
| 20 | 音色分類、樂器辨識 | **推薦用於 bloop-phys** |
| 40 | 精細頻譜包絡 | 過度擬合風險，但可測試 |

### 3.3 Delta 與 Delta-Delta 特徵

- **Delta MFCC**（一階差分）：捕捉頻譜隨時間的變化率，對應起音特性
- **Delta-Delta MFCC**（二階差分）：捕捉頻譜變化的加速度

```
Δc[t] = (Σ_{n=1}^{N} n·(c[t+n] - c[t-n])) / (2·Σ_{n=1}^{N} n²)
```

通常 N=2（前後各 2 幀）。

對樂器音色比較而言，Delta 特徵特別重要——它能反映起音（attack）和衰減（decay）的差異。

### 3.4 距離度量選擇

| 距離 | 公式 | 適用性 |
|------|------|--------|
| 歐幾里德距離 | `d = sqrt(Σ(a_i - b_i)²)` | 最常用於音色比較，與感知相似度相關係數 r=0.695 |
| 餘弦距離 | `d = 1 - (a·b)/(||a||·||b||)` | 忽略音量差異，適合比較「形狀」 |
| 馬氏距離 | `d = sqrt((a-b)ᵀ·Σ⁻¹·(a-b))` | 考慮各維度相關性，需要統計資料 |

**推薦**：歐幾里德距離用於整體比較，餘弦距離用於歸一化比較。

### 3.5 優缺點

| 優點 | 缺點 |
|------|------|
| 模擬 Mel 頻率感知 | 低階 MFCC 丟失精細頻譜結構 |
| 音色比較的事實標準 | 需要選定係數數量與距離函數 |
| Delta 特徵能捕捉時域變化 | 不如完整頻譜精確 |
| 計算快速（FFT + 矩陣乘法） | 對音高敏感——需要先對齊 |
| 研究文獻豐富 | 不直接對應 MOS 分數 |

### 3.6 實作複雜度

**難度：中低**。

```
依賴：FFT 庫 + Mel 三角濾波器 + DCT
程式碼量：~150-200 行
執行速度：10 秒音訊 < 100ms
Rust crate：mfcc (0.1.0)、mfcc-rust
```

---

## 4. Zimtohrli (Google)

### 4.1 概述

Zimtohrli 是 Google 開發的心理聲學音訊相似度度量，設計目標是高效且感知準確的品質評估。Apache-2.0 授權。

- **GitHub**: https://github.com/google/zimtohrli
- **論文**: Zimtohrli: An Efficient Psychoacoustic Audio Similarity Metric (arXiv:2509.26133, 2025-09)
- **授權**: Apache-2.0
- **語言**: C++17（主要）+ Go + Python 綁定

### 4.2 架構與演算法

```
輸入音訊 (float32, 48kHz)
    │
    ├── 主路徑: 128-bin Gammatone 濾波器組
    │   ├── 3 階複數 gammatone 濾波器
    │   ├── 中心頻率: 24.349 Hz ~ 19,658.3 Hz
    │   ├── ERB 等距分布
    │   └── 動態頻寬調整: C ≈ 0.9996^(BW_Hz × 0.7323)
    │
    ├── 並行路徑: 32-bin 線性濾波器（模擬鼓膜非線性）
    │
    ├── 降取樣至 85 Hz 幀率
    │
    ├── Sigmoid 能量擴散（相鄰頻率 bin 間）
    │
    ├── 噪聲底限 + 對數轉換（含頻率相關乘數）
    │
    ├── 響度歸一化（將最大值差異縮小 82%）
    │
    ├── DTW 時間對齊（修改版：delta cost 取 <1 次方）
    │
    └── NSIM 計算（修改版）
         ├── 8 temporal frames × 5 frequency channels 窗口
         ├── 計算均值、變異數、共變異數
         ├── luminance 項 + structure 項（省略 contrast 項）
         └── 距離 = 1 - NSIM ∈ [0, 1]
```

### 4.3 NSIM 詳解

NSIM 是 SSIM（結構相似度指標）的聽覺域適配版本：

```
SSIM(x,y) = l(x,y) · c(x,y) · s(x,y)

其中：
  l(x,y) = (2μ_x·μ_y + C₁) / (μ_x² + μ_y² + C₁)    # luminance
  c(x,y) = (2σ_x·σ_y + C₂) / (σ_x² + σ_y² + C₂)    # contrast
  s(x,y) = (σ_xy + C₃) / (σ_x·σ_y + C₃)              # structure

NSIM 簡化版本（省略 contrast 項）：
  NSIM(x,y) = l(x,y) · s(x,y)
```

Zimtohrli 的修改版 NSIM 加入額外的非線性函數，以更好捕捉感知關係。

### 4.4 效能基準

| 指標 | 10 秒音訊處理時間 | 記憶體使用 |
|------|-------------------|-----------|
| **Zimtohrli** | **1.01s +/- 11.1ms** | **250 MiB** |
| ViSQOL (48kHz) | 5.6s +/- 96.8ms | 271 MiB |
| 速度比 | **5.5x 更快** | 略少 |

處理速率：~70 秒音訊/秒（單核 2.5GHz）。

### 4.5 與其他度量的比較

Zimtohrli 在標準化測試集上的表現：
- 優於 ViSQOL（開源基線）
- 顯著縮小與商用 POLQA 的效能差距
- 在低位元率 codec 評估中表現特別好

### 4.6 Rust 移植可行性評估

| 面向 | 評估 |
|------|------|
| 核心 DSP | 中等難度：gammatone 濾波器、降取樣、sigmoid 擴散均為標準 DSP 操作 |
| FFT 依賴 | rustfft 可完全替代 |
| DTW | augurs-dtw 或 dtw_rs 可用 |
| NSIM | 需自行實作，但演算法簡單（滑窗統計量） |
| 非線性函數 | 需要精確校準，論文提供的參數需仔細對照 |
| 總程式碼量 | 估計 1500-2500 行 Rust |
| 移植時間 | 2-3 週（含測試與校準） |
| **可行性** | **中等偏高：值得投入** |

主要挑戰不在 DSP，而在精確重現 C++ 參考實作的數值結果。建議先作為外部 C++ 依賴呼叫（FFI），再考慮純 Rust 重寫。

### 4.7 替代方案：直接連結 C++ 庫

```
方法 1: cc crate 編譯 Zimtohrli C++17 源碼
方法 2: cmake + bindgen 生成 FFI 綁定
方法 3: 透過命令列工具 (subprocess)
```

Apache-2.0 授權允許這些用法。

---

## 5. ViSQOL (Google)

### 5.1 概述

ViSQOL (Virtual Speech Quality Objective Listener) 是 Google 的全參考（full-reference）感知音訊品質度量。

- **GitHub**: https://github.com/google/visqol
- **論文**: ViSQOL v3 (arXiv:2004.09584)
- **授權**: Apache-2.0
- **語言**: C++
- **建構系統**: Bazel

### 5.2 語音模式 vs 音訊模式

| 特性 | 語音模式 | 音訊模式 |
|------|---------|---------|
| 取樣率 | 16 kHz | **48 kHz** |
| 頻率範圍 | 50-8000 Hz | **50-20000 Hz** |
| VAD | 有 | 無 |
| 輸出範圍 | MOS 1-5 | **MOS 1-4.75** |
| 訓練資料 | 語音 | **音樂 codec（24kbps+）** |

### 5.3 架構

```
輸入對（參考 + 測試）
    │
    ├── 降混為單聲道
    ├── 頻譜圖比較（NSIM 為基礎）
    ├── 支持向量回歸（SVR）
    └── 輸出 MOS-LQO 分數
```

### 5.4 對樂器評估的適用性

**適中偏低**：
- 音訊模式支援全頻寬，適合音樂
- 但訓練目標是 codec 壓縮品質（同一訊號的降質），不是「音色相似度」
- 合成 vs 真實錄音的比較不在其設計範圍內
- MOS 分數對我們的用途意義有限

### 5.5 實作考量

- Bazel 建構系統，整合到 Cargo 流程較繁瑣
- 可透過命令列工具呼叫
- 處理速度較慢（10 秒音訊需 5.6 秒）
- 不建議移植——Zimtohrli 在所有面向上都更優

---

## 6. PESQ / POLQA / PEAQ

### 6.1 PESQ (ITU-T P.862)

| 項目 | 說明 |
|------|------|
| 全名 | Perceptual Evaluation of Speech Quality |
| 標準 | ITU-T P.862 (2001) |
| 用途 | 電話語音品質 |
| 頻寬 | 窄帶（<= 7 kHz） |
| 授權 | **商用授權，需付費** |
| 樂器適用性 | **不適用**：僅支援語音，非語音訊號行為不可預測 |

### 6.2 POLQA (ITU-T P.863)

| 項目 | 說明 |
|------|------|
| 全名 | Perceptual Objective Listening Quality Analysis |
| 標準 | ITU-T P.863 (2011) |
| 用途 | PESQ 的繼任者，支援寬帶 |
| 頻寬 | 超寬帶（最高 14 kHz） |
| 授權 | **商用授權，需付費** |
| 樂器適用性 | **不適用**：仍以語音為設計目標 |

### 6.3 PEAQ (ITU-R BS.1387)

| 項目 | 說明 |
|------|------|
| 全名 | Perceptual Evaluation of Audio Quality |
| 標準 | ITU-R BS.1387 (1998, 更新至 2023) |
| 用途 | **通用音訊品質**（包含音樂） |
| 模型 | Basic（純 FFT）+ Advanced（FFT + 濾波器組） |
| 輸出 | ODG (Objective Difference Grade, -4 ~ 0) |
| 授權 | 標準需付費，但有開源實作 |

**PEAQ 的 11 個 MOV（Model Output Variables）**：
1. BandwidthRef / BandwidthTest
2. Total NMR (Noise-to-Mask Ratio)
3. WinModDiff
4. ADB (Average Distorted Block)
5. EHS (Error Harmonic Structure)
6. AvgModDiff
7. RmsNoiseLoud
8. MFPD (Max Filtered Prob Detection)
9. RelDistFrames
10. Segmental NMR
11. RmsModDiff

**ODG 分數對照**：

| ODG | 品質 |
|-----|------|
| 0 | 無法感知差異（Imperceptible） |
| -1 | 感知到但不煩擾（Perceptible but not annoying） |
| -2 | 稍微煩擾（Slightly annoying） |
| -3 | 煩擾（Annoying） |
| -4 | 非常煩擾（Very annoying） |

### 6.4 開源 PEAQ 實作

| 名稱 | 語言 | 模型 | 狀態 |
|------|------|------|------|
| GstPEAQ | C (GStreamer) | Basic + Advanced | 活躍，RMSE 0.2 from conformance |
| Peaqb | C | Basic（簡化） | 教育用途 |
| PQevalAudio | MATLAB | Basic | McGill 大學 |
| AquaTk | Python | Basic | 新近實作 |

### 6.5 對 bloop-phys 的建議

- **PESQ/POLQA**：完全不適用。跳過。
- **PEAQ**：理論上最合適（專為音樂設計），但：
  - 開源實作品質不一
  - 標準本身已顯老舊（不支援新 codec 技術）
  - 其 NMR（Noise-to-Mask Ratio）概念對我們很有價值——可以單獨實作
  - **推薦**：不直接使用 PEAQ，但借鑑其聽覺遮蔽模型的思路

---

## 7. Essentia 頻譜特徵

### 7.1 概述

Essentia 是 UPF（巴塞隆納龐培法布拉大學）開發的開源 C++ 音訊分析庫。

- **GitHub**: https://github.com/MTG/essentia
- **授權**: AGPL v3（⚠️ copyleft，不適合連結到 MIT/Apache 專案）
- **語言**: C++ + Python/JS 綁定

### 7.2 與樂器比較相關的頻譜特徵

| 特徵 | 定義 | 對樂器的意義 |
|------|------|------------|
| **Spectral Centroid** | 頻譜的「重心」，加權平均頻率 | 音色明亮度（brightness）指標 |
| **Spectral Flux** | 相鄰幀頻譜變化量 | 起音銳利度、音色穩定性 |
| **Spectral Rolloff** | 包含 85%/95% 總能量的頻率 | 高頻含量指標 |
| **Spectral Flatness** | 幾何平均 / 算術平均 | 噪音 vs 調性程度 |
| **Inharmonicity** | 泛音偏離整數比的程度 | 鋼琴弦的 stiffness 指標 |
| **Spectral Contrast** | 各頻帶的峰谷差 | 和聲結構清晰度 |
| **Dissonance** | 不協和度 | 泛音互動品質 |

### 7.3 公式

**Spectral Centroid**：
```
SC = Σ_{k} f(k)·|X(k)|² / Σ_{k} |X(k)|²
```

**Spectral Flux**：
```
SF = Σ_{k} (|X_t(k)| - |X_{t-1}(k)|)²
```

**Spectral Rolloff**（95%）：
```
Σ_{k=0}^{R} |X(k)|² = 0.95 · Σ_{k=0}^{K-1} |X(k)|²
SR = f(R)
```

**Spectral Flatness**：
```
SFl = (Π_{k} |X(k)|²)^{1/K} / (1/K · Σ_{k} |X(k)|²)
```

### 7.4 對 bloop-phys 的適用性

**高**：
- 這些特徵是量化音色差異的基礎工具
- 不需要 Essentia 本身——公式簡單，可自行在 Rust 中實作
- Spectral Centroid + Spectral Flux + Inharmonicity 組合可捕捉樂器核心特質
- 可作為快速預篩——如果頻譜特徵差異已經很大，不需要跑更昂貴的度量

### 7.5 Rust 替代方案

| Crate | 特徵 | 狀態 |
|-------|------|------|
| `estratto` | Centroid, Flatness, Rolloff, ZCR | 活躍 |
| `meyda-rs` | Centroid, Flatness, Kurtosis, Rolloff | 活躍 |
| `spectrum-analyzer` | FFT 頻譜（需自行計算特徵） | 活躍 |

---

## 8. Dynamic Time Warping (DTW)

### 8.1 概述

DTW 解決兩個序列在時間軸上的最佳對齊問題。對音訊比較而言，DTW 能處理：
- 起音時間的微小偏移
- 演奏速度的微小差異
- 合成與真實錄音的時間不同步

### 8.2 演算法

**核心思想**：尋找最小化總距離的非線性時間映射路徑。

```
給定序列 X = (x₁, ..., xₙ) 和 Y = (y₁, ..., yₘ)

成本矩陣 D[i][j] = dist(x_i, y_j)

累積成本 C[i][j] = D[i][j] + min(C[i-1][j], C[i][j-1], C[i-1][j-1])

最終距離 = C[N][M]
```

**時間複雜度**：O(N*M)，對長音訊不可行。

### 8.3 FastDTW

FastDTW 使用多層次（multilevel）方法：

1. 從粗解析度開始，快速找到近似路徑
2. 遞迴投影到更細的解析度
3. 在投影路徑的鄰域內精修

**時間複雜度**：O(N)，線性！
**精度**：近似最佳（通常 <1% 誤差）

### 8.4 何時需要 DTW

| 情境 | 需要 DTW？ | 原因 |
|------|-----------|------|
| 同步觸發的合成 vs 錄音 | 不需要 | 可用簡單的 onset 偵測對齊 |
| 不同演奏速度的比較 | 需要 | 時間軸不同步 |
| 長樂句的音色追蹤 | 需要 | 累積的時間偏移 |
| Zimtohrli 內部 | 已內建 | Zimtohrli 自帶 DTW |

**對 bloop-phys 的建議**：大部分情況下，onset detection + 固定偏移量就足夠。只有在比較整首曲子時才需要 DTW。

### 8.5 Rust 生態

| Crate | 特性 | 推薦度 |
|-------|------|--------|
| `augurs-dtw` | 標準 DTW，API 設計良好 | 推薦 |
| `dtw_rs` | DP + Sakoe-Chiba band | 功能較多 |
| `distances` | 包含 DTW 在內的多種距離 | 備選 |

---

## 9. Frechet Audio Distance (FAD)

### 9.1 概述

FAD 改編自影像領域的 FID (Frechet Inception Distance)，用於評估生成式音訊模型。

### 9.2 架構

```
音訊集合 A, B
    │
    ├── 特徵提取：VGGish / PANN / CLAP / EnCodec
    │   → 每段音訊 → 一個 embedding 向量
    │
    ├── 假設高斯分布
    │   μ_A, Σ_A = mean(embeddings_A), cov(embeddings_A)
    │   μ_B, Σ_B = mean(embeddings_B), cov(embeddings_B)
    │
    └── Frechet 距離
        FAD = ||μ_A - μ_B||² + Tr(Σ_A + Σ_B - 2·(Σ_A·Σ_B)^{1/2})
```

### 9.3 核心問題：依賴神經網路

FAD **必須**使用神經網路 embedding，不存在無 NN 的替代方案。

| Embedding 模型 | 來源 | 問題 |
|---------------|------|------|
| VGGish | Google, TensorFlow | 相關係數 < 0.1（很差） |
| PANN | 預訓練音訊分類 | 較好，但仍語義導向 |
| CLAP | 文字-音訊對齊 | 更好，但需大模型 |
| EnCodec | Meta, 音訊壓縮 | 最接近感知品質 |

### 9.4 對 bloop-phys 的適用性

**低**：
- 設計目標是比較「生成模型的整體品質」，不是「單一合成音色 vs 真實音色」
- 需要大量樣本（比較分布，不是比較個體）
- 依賴 Python/PyTorch 的神經網路推理
- 無法整合到 `cargo test`
- VGGish embedding 與人類感知相關性極低

**結論**：不推薦用於 bloop-phys。

---

## 10. Multi-Resolution STFT Loss

### 10.1 概述

Multi-Resolution STFT Loss 是音訊合成/vocoder 領域的標準損失函數，克服了單一 STFT 解析度的時頻解析度權衡問題。

### 10.2 組成

```
L_total = Σ_{r ∈ resolutions} (L_sc(r) + L_mag(r))

其中：
  L_sc  = ||S_ref - S_test||_F / ||S_ref||_F          # Spectral Convergence
  L_mag = (1/T·F) · ||log|S_ref| - log|S_test|||₁     # Log Magnitude

典型解析度：
  r₁: FFT=512,  hop=120, win=600   # 高時間解析度
  r₂: FFT=1024, hop=240, win=1200  # 中等
  r₃: FFT=2048, hop=480, win=2400  # 高頻率解析度
```

### 10.3 為何適合物理建模

- **時間精確度**：短窗口能偵測起音(attack)的差異
- **頻率精確度**：長窗口能偵測泛音結構的差異
- **多解析度互補**：避免只在某個時頻尺度上過擬合
- **無需神經網路**：純 DSP 操作
- **可微分**：若未來需要自動調參（gradient descent），可直接使用

### 10.4 對 bloop-phys 的適用性

**高**：
- 直接量化頻譜差異，不需要額外模型
- 實作簡單（STFT + L1/L2 距離）
- 計算快速
- 與 LSD 互補——LSD 是單一解析度的頻譜距離，MRSTFT 是多解析度的

### 10.5 Rust 實作

**難度：中低**。

```
依賴：rustfft + 窗口函數
程式碼量：~200 行
Rust crate：stft（基礎 STFT），但 multi-resolution loss 需自行實作
```

---

## 11. 度量指標比較表

### 11.1 總覽比較

| 度量 | 感知相關性 | 實作難度 | 執行速度 | 樂器適用性 | 推薦度 |
|------|-----------|---------|---------|-----------|--------|
| **LSD** | 中 | 低 | 極快 | 中 | ★★★★ |
| **MFCC 距離** | 中高 | 中低 | 快 | 高 | ★★★★★ |
| **Zimtohrli** | 高 | 高 | 中 | 高 | ★★★★★ |
| **Multi-Res STFT** | 中高 | 中低 | 快 | 高 | ★★★★★ |
| **Spectral Features** | 中 | 低 | 極快 | 高 | ★★★★ |
| **DTW** | N/A（對齊工具） | 低 | 中 | 輔助 | ★★★ |
| **ViSQOL** | 高 | 高（C++/Bazel） | 慢 | 中 | ★★ |
| **PEAQ** | 高 | 極高 | 中 | 中高 | ★★ |
| **FAD** | 低~中 | 極高（NN） | 極慢 | 低 | ★ |
| **PESQ/POLQA** | N/A | 無法（授權） | N/A | 不適用 | 不推薦 |

### 11.2 按用途分類

| 用途 | 推薦度量 | 說明 |
|------|---------|------|
| 快速預篩 | Spectral Features + LSD | 秒級判斷基本差異 |
| 頻譜精度 | Multi-Res STFT Loss | 多尺度頻譜比對 |
| 音色相似度 | MFCC 距離 | 音色空間中的距離 |
| 感知品質 | Zimtohrli | 心理聲學模型，最接近人耳判斷 |
| CI 自動化 | LSD + MFCC + MRSTFT | 純 Rust 實作，快速可靠 |
| 深度分析 | 全部 | 開發階段的完整分析 |

---

## 12. Rust 生態系評估

### 12.1 FFT 基礎設施

| Crate | 說明 | 狀態 |
|-------|------|------|
| **rustfft** (6.x) | 純 Rust FFT，AVX 加速，**比 FFTW 更快** | 成熟、推薦 |
| **realfft** (3.5) | 實數 FFT（節省一半計算） | 推薦搭配 rustfft |
| **phastft** | 低記憶體 FFT | 備選 |

### 12.2 音訊特徵提取

| Crate | 特徵 | 品質 | 推薦度 |
|-------|------|------|--------|
| **mfcc** (0.1.0) | MFCC（16 coeff / 10ms） | 基本可用 | ★★★ |
| **mfcc-rust** | MFCC + mel spectrogram | 活躍 | ★★★ |
| **estratto** | Centroid, Flatness, Rolloff, ZCR | 活躍 | ★★★★ |
| **meyda-rs** | Centroid, Flatness, Kurtosis, Rolloff | 活躍 | ★★★★ |
| **mel_spec** | Mel spectrogram (whisper/librosa 相容) | 活躍 | ★★★★ |

### 12.3 STFT / Spectrogram

| Crate | 說明 | 推薦度 |
|-------|------|--------|
| **stft** | 基礎 STFT | ★★★ |
| **spectrs** | STFT + Mel scaling (HTK/Slaney) | ★★★★ |
| **sonogram** | STFT → PNG/CSV | 視覺化用 |

### 12.4 DTW

| Crate | 說明 | 推薦度 |
|-------|------|--------|
| **augurs-dtw** | DTW，API 設計佳 | ★★★★ |
| **dtw_rs** | DTW + Sakoe-Chiba band | ★★★★ |

### 12.5 距離度量

| Crate | 說明 | 推薦度 |
|-------|------|--------|
| **fast-distances** | cosine, euclidean, manhattan 等 | ★★★★ |
| **SimSIMD** | SIMD 加速，AVX-512 支援 | ★★★★★ |
| **ml-distance** | 概率分布距離 | ★★★ |

### 12.6 濾波器

| Crate | 說明 | 推薦度 |
|-------|------|--------|
| **biquad** | IIR biquad (DF1/DF2T)，no_std | ★★★★★ |
| **fundsp** | 綜合 DSP 庫 | ★★★★ |

### 12.7 生態系缺口

| 缺失 | 說明 | 建議 |
|------|------|------|
| **Gammatone 濾波器組** | 無 Rust crate | 需自行實作（~200 行） |
| **Multi-Res STFT Loss** | 無專用 crate | 需自行實作（~200 行） |
| **NSIM/SSIM 音訊版** | 無 crate | 需自行實作（~150 行） |
| **心理聲學響度模型** | 無 crate | 可從 Zimtohrli 移植 |
| **PEAQ MOV** | 無 Rust 實作 | 不建議自行實作（太複雜） |

---

## 13. 推薦管線設計

### 13.1 三層架構

```
┌─────────────────────────────────────────────────┐
│ Layer 1: 快速預篩 (Fast Gate)                     │
│ ─────────────────────────────                     │
│ Spectral Features: centroid, flux, rolloff        │
│ + LSD (single-resolution)                         │
│                                                   │
│ 目的: 快速判斷是否有明顯問題                         │
│ 閾值: LSD > 6 dB → FAIL (嚴重頻譜偏差)             │
│ 速度: < 50ms / 10s 音訊                            │
├─────────────────────────────────────────────────┤
│ Layer 2: 多解析度頻譜分析 (Spectral Analysis)       │
│ ─────────────────────────────                     │
│ Multi-Resolution STFT Loss                        │
│ + MFCC 距離 (20 coeff + delta)                    │
│                                                   │
│ 目的: 量化頻譜精確度與音色差異                       │
│ 閾值:                                             │
│   MRSTFT spectral convergence < 0.3 → PASS       │
│   MFCC euclidean distance < TBD (需校準)           │
│ 速度: < 200ms / 10s 音訊                           │
├─────────────────────────────────────────────────┤
│ Layer 3: 感知品質 (Perceptual Quality)             │
│ ─────────────────────────────                     │
│ Zimtohrli (C++ FFI 或純 Rust 移植)                 │
│                                                   │
│ 目的: 接近人耳的最終品質判斷                         │
│ 閾值: distance < 0.15 → PASS (需校準)              │
│ 速度: ~1s / 10s 音訊                               │
│ 備註: Layer 3 為可選，CI 可僅跑 Layer 1+2           │
└─────────────────────────────────────────────────┘
```

### 13.2 完整管線流程

```
fn compare_audio(reference: &[f32], synthesized: &[f32], sr: u32) -> AudioReport {
    // 0. 前處理
    let (ref_aligned, syn_aligned) = onset_align(reference, synthesized);

    // 1. Layer 1: 快速預篩
    let lsd = log_spectral_distance(&ref_aligned, &syn_aligned, 2048);
    let ref_features = spectral_features(&ref_aligned, sr);
    let syn_features = spectral_features(&syn_aligned, sr);
    let feature_diff = feature_distance(&ref_features, &syn_features);

    if lsd > 6.0 {
        return AudioReport::fail("LSD too high", lsd);
    }

    // 2. Layer 2: 多解析度分析
    let mrstft = multi_res_stft_loss(
        &ref_aligned, &syn_aligned,
        &[512, 1024, 2048],  // FFT sizes
    );
    let mfcc_dist = mfcc_distance(
        &ref_aligned, &syn_aligned,
        20,   // num coefficients
        true, // include delta
        sr,
    );

    // 3. Layer 3: 感知品質（可選）
    let zimtohrli_dist = if cfg!(feature = "perceptual") {
        Some(zimtohrli_distance(&ref_aligned, &syn_aligned, sr))
    } else {
        None
    };

    AudioReport {
        lsd,
        feature_diff,
        mrstft,
        mfcc_dist,
        zimtohrli_dist,
        passed: mrstft.spectral_convergence < 0.3
              && mfcc_dist < MFCC_THRESHOLD,
    }
}
```

### 13.3 CI 整合策略

```
[Phase A] cargo test —— 僅 Layer 1 + Layer 2
  - 速度: < 300ms per test
  - 無外部依賴
  - 自動化閾值

[Phase B] 開發階段 —— Layer 1 + 2 + 3
  - 需要 Zimtohrli (C++ 或 Rust)
  - 產出詳細報告 + spectral plots
  - 用於調參與優化

[Phase C] 人耳最終驗證
  - 匯出 A/B WAV
  - 搭配 Layer 2 報告
  - 人耳確認 → 更新閾值
```

### 13.4 閾值校準方法

閾值不能直接從文獻取用（因為我們比較的是合成 vs 真實，不是同訊號降質）。建議：

1. **收集基線**：為每種樂器（piano, guitar）收集 5-10 個真實錄音
2. **計算 inter-recording 距離**：真實錄音之間的度量值分布
3. **設定閾值**：合成 vs 真實的距離 <= 真實 vs 真實的 2-3 倍
4. **迭代校準**：每次聽測後根據人耳判斷微調

---

## 14. 關鍵演算法虛擬碼

### 14.1 Log-Spectral Distance (LSD)

```python
def log_spectral_distance(ref: [f32], test: [f32], fft_size: int) -> f32:
    """
    計算兩個訊號的 Log-Spectral Distance (dB)。
    """
    # 分幀
    hop = fft_size // 2
    frames_ref = frame(ref, fft_size, hop)
    frames_test = frame(test, fft_size, hop)

    total_lsd = 0.0
    num_frames = min(len(frames_ref), len(frames_test))

    for i in range(num_frames):
        # 加窗
        windowed_ref = frames_ref[i] * hann_window(fft_size)
        windowed_test = frames_test[i] * hann_window(fft_size)

        # FFT → 功率頻譜
        P_ref = |fft(windowed_ref)|^2
        P_test = |fft(windowed_test)|^2

        # 避免 log(0)
        eps = 1e-10
        P_ref = max(P_ref, eps)
        P_test = max(P_test, eps)

        # LSD（僅正頻率部分）
        K = fft_size // 2 + 1
        log_diff_sq = sum(
            (10 * log10(P_ref[k]) - 10 * log10(P_test[k]))^2
            for k in range(K)
        )
        frame_lsd = sqrt(log_diff_sq / K)
        total_lsd += frame_lsd

    return total_lsd / num_frames
```

### 14.2 MFCC 計算與距離

```python
def compute_mfcc(signal: [f32], sr: int, n_mfcc: int = 20,
                 n_fft: int = 2048, hop: int = 512,
                 n_mels: int = 40) -> [[f32]]:
    """
    計算 MFCC 矩陣 (n_frames × n_mfcc)。
    """
    # Step 1: 預加重
    pre_emphasized = [signal[0]] + [
        signal[n] - 0.97 * signal[n-1]
        for n in range(1, len(signal))
    ]

    # Step 2: 分幀 + 加窗
    frames = frame(pre_emphasized, n_fft, hop)
    windowed = [f * hamming_window(n_fft) for f in frames]

    # Step 3: FFT → 功率頻譜
    power_spectra = [|fft(w)|^2 / n_fft for w in windowed]

    # Step 4: Mel 濾波器組
    mel_filters = create_mel_filterbank(sr, n_fft, n_mels)
    # mel_filters: (n_mels × n_fft//2+1) 矩陣

    mel_spectra = [
        dot(mel_filters, ps[:n_fft//2+1])
        for ps in power_spectra
    ]

    # Step 5: 取對數
    log_mel = [log(max(ms, 1e-10)) for ms in mel_spectra]

    # Step 6: DCT → 保留前 n_mfcc 個
    mfcc_matrix = [dct(lm)[:n_mfcc] for lm in log_mel]

    return mfcc_matrix


def mfcc_distance(ref: [f32], test: [f32], n_mfcc: int,
                  include_delta: bool, sr: int) -> f32:
    """
    計算兩個訊號的 MFCC 歐幾里德距離。
    """
    mfcc_ref = compute_mfcc(ref, sr, n_mfcc)
    mfcc_test = compute_mfcc(test, sr, n_mfcc)

    # 幀數對齊
    n = min(len(mfcc_ref), len(mfcc_test))

    # 計算平均 MFCC 向量
    mean_ref = mean(mfcc_ref[:n], axis=0)    # (n_mfcc,)
    mean_test = mean(mfcc_test[:n], axis=0)  # (n_mfcc,)

    # 歐幾里德距離
    dist = sqrt(sum((mean_ref[i] - mean_test[i])^2
                     for i in range(n_mfcc)))

    if include_delta:
        delta_ref = compute_delta(mfcc_ref[:n])
        delta_test = compute_delta(mfcc_test[:n])
        mean_delta_ref = mean(delta_ref, axis=0)
        mean_delta_test = mean(delta_test, axis=0)
        delta_dist = sqrt(sum((mean_delta_ref[i] - mean_delta_test[i])^2
                               for i in range(n_mfcc)))
        dist = (dist + delta_dist) / 2.0

    return dist


def compute_delta(mfcc: [[f32]], N: int = 2) -> [[f32]]:
    """
    計算 delta（一階差分）特徵。
    """
    T = len(mfcc)
    delta = []
    denominator = 2 * sum(n^2 for n in range(1, N+1))

    for t in range(T):
        d = zeros(len(mfcc[0]))
        for n in range(1, N+1):
            t_plus = min(t + n, T - 1)
            t_minus = max(t - n, 0)
            d += n * (mfcc[t_plus] - mfcc[t_minus])
        delta.append(d / denominator)

    return delta
```

### 14.3 Multi-Resolution STFT Loss

```python
def multi_res_stft_loss(ref: [f32], test: [f32],
                         fft_sizes: [int]) -> MRSTFTResult:
    """
    計算多解析度 STFT 損失。
    """
    total_sc = 0.0   # spectral convergence
    total_mag = 0.0  # log magnitude

    for fft_size in fft_sizes:
        hop = fft_size // 4
        win = fft_size

        # STFT
        S_ref = stft(ref, fft_size, hop, win)    # complex matrix
        S_test = stft(test, fft_size, hop, win)

        mag_ref = |S_ref|     # magnitude
        mag_test = |S_test|

        # Spectral Convergence
        sc = frobenius_norm(mag_ref - mag_test) / frobenius_norm(mag_ref)

        # Log Magnitude L1
        T, F = mag_ref.shape
        log_mag = (1.0 / (T * F)) * l1_norm(
            log(max(mag_ref, 1e-10)) - log(max(mag_test, 1e-10))
        )

        total_sc += sc
        total_mag += log_mag

    n = len(fft_sizes)
    return MRSTFTResult {
        spectral_convergence: total_sc / n,
        log_magnitude: total_mag / n,
        combined: (total_sc + total_mag) / (2 * n),
    }
```

### 14.4 Dynamic Time Warping

```python
def dtw(x: [[f32]], y: [[f32]],
        dist_fn: Callable = euclidean) -> (f32, [(int,int)]):
    """
    標準 DTW（帶路徑回溯）。
    x, y: 特徵序列 (n_frames × n_features)
    """
    N = len(x)
    M = len(y)

    # 成本矩陣
    D = zeros(N, M)
    for i in range(N):
        for j in range(M):
            D[i][j] = dist_fn(x[i], y[j])

    # 累積成本
    C = full(N, M, INF)
    C[0][0] = D[0][0]
    for i in range(1, N):
        C[i][0] = C[i-1][0] + D[i][0]
    for j in range(1, M):
        C[0][j] = C[0][j-1] + D[0][j]
    for i in range(1, N):
        for j in range(1, M):
            C[i][j] = D[i][j] + min(
                C[i-1][j],      # insertion
                C[i][j-1],      # deletion
                C[i-1][j-1],    # match
            )

    # 回溯最佳路徑
    path = [(N-1, M-1)]
    i, j = N-1, M-1
    while i > 0 or j > 0:
        if i == 0:
            j -= 1
        elif j == 0:
            i -= 1
        else:
            candidates = [
                (C[i-1][j], i-1, j),
                (C[i][j-1], i, j-1),
                (C[i-1][j-1], i-1, j-1),
            ]
            _, i, j = min(candidates, key=lambda x: x[0])
        path.append((i, j))

    path.reverse()
    return C[N-1][M-1], path
```

### 14.5 Onset Detection（簡易對齊替代方案）

```python
def onset_align(ref: [f32], test: [f32],
                threshold: f32 = 0.01) -> ([f32], [f32]):
    """
    基於 onset detection 的簡易對齊。
    適用於單音比較（不需要完整 DTW）。
    """
    def find_onset(signal: [f32], thresh: f32) -> int:
        """找到能量首次超過閾值的位置。"""
        window = 256
        for i in range(0, len(signal) - window, window // 4):
            rms = sqrt(mean(signal[i:i+window]^2))
            if rms > thresh:
                return i
        return 0

    onset_ref = find_onset(ref, threshold)
    onset_test = find_onset(test, threshold)

    # 對齊至共同起始點
    ref_aligned = ref[onset_ref:]
    test_aligned = test[onset_test:]

    # 截斷至相同長度
    n = min(len(ref_aligned), len(test_aligned))
    return ref_aligned[:n], test_aligned[:n]
```

---

## 15. 參考資料與連結

### 學術論文

1. [Log-spectral distance - Wikipedia](https://en.wikipedia.org/wiki/Log-spectral_distance)
2. [Zimtohrli: An Efficient Psychoacoustic Audio Similarity Metric (arXiv:2509.26133)](https://arxiv.org/abs/2509.26133)
3. [ViSQOL v3: An Open Source Production Ready Objective Speech and Audio Metric (arXiv:2004.09584)](https://arxiv.org/abs/2004.09584)
4. [Frechet Audio Distance: A Metric for Evaluating Music Enhancement Algorithms (arXiv:1812.08466)](https://arxiv.org/abs/1812.08466)
5. [PEAQ — The ITU Standard for Objective Measurement of Perceived Audio Quality](https://www.ee.columbia.edu/~dpwe/papers/Thiede00-PEAQ.pdf)
6. [In Search of a Perceptual Metric for Timbre (JAES)](https://www.tara.tsukuba.ac.jp/~maki/reprint/Terasawa/terasawa12jaes674-685.pdf)
7. [MFCC Tutorial - Practical Cryptography](http://practicalcryptography.com/miscellaneous/machine-learning/guide-mel-frequency-cepstral-coefficients-mfccs/)
8. [Speech intelligibility prediction using NSIM](https://www.sciencedirect.com/science/article/abs/pii/S0167639311001361)
9. [FastDTW: Toward Accurate Dynamic Time Warping in Linear Time and Space](https://www.semanticscholar.org/paper/FastDTW:-Toward-Accurate-Dynamic-Time-Warping-in-Salvador-Chan/05a20cde15e172fc82f32774dd0cf4fe5827cad2)
10. [Adapting Frechet Audio Distance for Generative Music Evaluation](https://arxiv.org/html/2311.01616v2)
11. [Multi-Scale Spectral Loss Revisited](https://www.researchgate.net/publication/375676965_Multi-Scale_Spectral_Loss_Revisited)
12. [Can we still use PEAQ? (arXiv:2212.01467)](https://arxiv.org/abs/2212.01467)
13. [Quantitative Analysis of a Common Audio Similarity Measure (MFCC)](https://www.ee.columbia.edu/~dpwe/pubs/JensCEJ09-quantmfcc.pdf)
14. [Perceptual Evaluation of Synthesized Sound Effects (ACM)](https://dl.acm.org/doi/abs/10.1145/3165287)

### 開源專案

15. [Zimtohrli - GitHub (Apache-2.0)](https://github.com/google/zimtohrli)
16. [ViSQOL - GitHub (Apache-2.0)](https://github.com/google/visqol)
17. [Essentia - GitHub (AGPL-3.0)](https://github.com/MTG/essentia)
18. [GstPEAQ - GitHub](https://github.com/HSU-ANT/gstpeaq)
19. [Microsoft FADTK - GitHub](https://github.com/microsoft/fadtk)
20. [Auraloss (PyTorch audio loss functions)](https://github.com/csteinmetz1/auraloss)

### Rust Crates

21. [rustfft - 高效能純 Rust FFT](https://crates.io/crates/rustfft)
22. [realfft - 實數 FFT](https://crates.io/crates/realfft)
23. [mfcc - MFCC 計算](https://crates.io/crates/mfcc)
24. [estratto - 音訊特徵提取](https://crates.io/crates/estratto)
25. [meyda-rs - 音訊特徵 (port of Meyda.js)](https://github.com/meyda/meyda-rs)
26. [mel_spec - Mel spectrogram](https://crates.io/crates/mel_spec)
27. [augurs-dtw - Dynamic Time Warping](https://crates.io/crates/augurs-dtw)
28. [dtw_rs - DTW + Sakoe-Chiba band](https://crates.io/crates/dtw_rs)
29. [biquad - IIR biquad 濾波器](https://crates.io/crates/biquad)
30. [spectrum-analyzer - FFT 頻譜分析](https://crates.io/crates/spectrum-analyzer)
31. [fast-distances - 距離度量集合](https://crates.io/crates/fast-distances)
32. [SimSIMD - SIMD 加速相似度](https://github.com/ashvardanian/SimSIMD)
33. [stft - Short-Time Fourier Transform](https://crates.io/crates/stft)
34. [spectrs - Spectrogram + Mel scaling](https://github.com/giacomopiccinini/spectrs)

### 標準與規範

35. [ITU-T P.862 (PESQ)](https://www.itu.int/rec/T-REC-P.862)
36. [ITU-T P.863 (POLQA)](https://www.itu.int/rec/T-REC-P.863)
37. [ITU-R BS.1387 (PEAQ)](https://www.itu.int/rec/R-REC-BS.1387)

---

## 附錄 A：Mel 頻率轉換

```
f → Mel:  m = 2595 · log₁₀(1 + f/700)
Mel → f:  f = 700 · (10^(m/2595) - 1)
```

## 附錄 B：ERB 頻率轉換（Glasberg & Moore 1990）

```
ERB(f) = 24.7 · (4.37 · f/1000 + 1)

其中 f 為 Hz。
```

此公式用於 Zimtohrli 的 gammatone 濾波器組中心頻率分布。

## 附錄 C：Gammatone 濾波器

```
g(t) = a · t^(n-1) · exp(-2π·b·ERB(f_c)·t) · cos(2π·f_c·t + φ)

其中：
  n = 濾波器階數（Zimtohrli 用 3 階）
  f_c = 中心頻率
  b = 頻寬因子（n=4 時 b=1.019）
  a = 振幅
  φ = 相位
```

遞迴數位實作：n 階 gammatone = n 個一階 gammatone 的串聯（cascade），每個一階可用高效遞迴濾波器近似。

---

*報告完成日期：2026-03-07*
*用於 bloop-phys Phase 3 品質評估框架設計*
