# 08 — Rust DSP Crate 生態系調查

> 調查日期：2026-03-07
> 目的：為 bloop-phys workspace 各 crate 選定外部依賴，評估版本、效能、授權、維護狀態

---

## 目錄

1. [FFT 函式庫](#1-fft-函式庫)
2. [音訊 I/O](#2-音訊-io)
3. [線性代數](#3-線性代數)
4. [DSP 原語](#4-dsp-原語)
5. [基準測試與測試](#5-基準測試與測試)
6. [視覺化（僅研究用途）](#6-視覺化僅研究用途)
7. [SIMD](#7-simd)
8. [推薦依賴表](#8-推薦依賴表)

---

## 1. FFT 函式庫

### 1.1 rustfft

| 項目 | 資訊 |
|------|------|
| crates.io | [rustfft](https://crates.io/crates/rustfft) |
| 最新版本 | 6.4.1 |
| 授權 | MIT / Apache-2.0 |
| 下載量 | ~13M+ 總下載 |
| GitHub | [ejmahler/RustFFT](https://github.com/ejmahler/RustFFT) |
| 維護 | 活躍（2025 持續發布更新） |

**概述**：純 Rust 實作的高效能 FFT 函式庫，支援任意長度（含質數）。Bloop 主線已使用（`rustfft = "6.2"`）。

**效能**：
- 內建 SIMD 加速：x86_64 自動使用 AVX/SSE（預設開啟），AArch64 使用 Neon
- 在 AVX + FMA 環境下效能可與 FFTW 匹敵甚至超越
- 在 Raspberry Pi 測試中比 C 版 FFTW 快 37%（特定 N 值）

**API 特色**：
- `FftPlanner` 自動選擇最佳演算法（Radix-4、Bluestein 等）
- 就地 (in-place) 計算，減少記憶體配置
- 支援 `f32` 與 `f64`

**建議**：**Use** — 已在 Bloop 使用，phys-measure 直接繼續用。版本升級至 6.4。

### 1.2 realfft

| 項目 | 資訊 |
|------|------|
| crates.io | [realfft](https://crates.io/crates/realfft) |
| 最新版本 | 3.5.0 |
| 授權 | MIT / Apache-2.0 |
| GitHub | [HEnquist/realfft](https://github.com/HEnquist/realfft) |
| 維護 | 活躍 |

**概述**：rustfft 的實數 FFT 包裝器。將實數信號打包成 N/2 長複數緩衝區，使用標準 C2C FFT 後再後處理。

**效能**：
- 長度 >1000 時比直接用 rustfft（先 real→complex 再 FFT）快約 2 倍
- 輸出為 N/2+1 長的複數向量（僅正頻率部分）

**適用場景**：
- LSD (Log-Spectral Distance) 頻譜分析
- MFCC 計算（mel filterbank 前的 FFT）
- 任何只需要功率譜的場景

**建議**：**Use** — phys-measure 的 `spectral_distance.rs`、`mfcc.rs` 都需要實數 FFT。比直接用 rustfft 更高效且 API 更清晰。

### 1.3 FFTW 綁定 (fftw crate)

| 項目 | 資訊 |
|------|------|
| crates.io | [fftw](https://crates.io/crates/fftw) |
| 最新版本 | 0.8.0 (fftw-src) |
| 授權 | **GPL-2.0-or-later** |
| GitHub | [rust-math/fftw](https://github.com/rust-math/fftw) |
| 維護 | 低活躍度 |

**問題**：
- FFTW3 本身是 **GPL** 授權 — 任何使用 FFTW 的程式都必須以 GPL 發布
- 需要系統安裝 FFTW3 C 庫（額外編譯依賴）
- rustfft 已達同等效能水平，沒有必要引入

**建議**：**Skip** — GPL 授權不相容，且 rustfft + realfft 已滿足所有需求。

---

## 2. 音訊 I/O

### 2.1 hound

| 項目 | 資訊 |
|------|------|
| crates.io | [hound](https://crates.io/crates/hound) |
| 最新版本 | 3.5.1 |
| 授權 | Apache-2.0 |
| GitHub | [ruuda/hound](https://github.com/ruuda/hound) |
| 維護 | 穩定（成熟函式庫，偶爾更新） |

**概述**：純 Rust WAV 讀寫函式庫。API 簡潔，支援 PCM integer + float 格式。

**特色**：
- `WavReader::open()` + `.samples()` 迭代器讀取
- `WavWriter::create()` 自動加 BufWriter
- 16-bit 寫入有專用高效路徑（省略動態檢查）
- 零依賴

**適用場景**：
- phys-measure 讀取參考錄音
- phys-piano 測試輸出 WAV
- 比 symphonia 輕量得多（僅 WAV，不需要 MP3/FLAC 解碼器）

**建議**：**Use** — phys-measure 的主要音訊 I/O。簡單、可靠、零依賴。

### 2.2 cpal

| 項目 | 資訊 |
|------|------|
| crates.io | [cpal](https://crates.io/crates/cpal) |
| 最新版本 | 0.16.0 |
| 授權 | Apache-2.0 |
| 下載量 | 8.7M+ |
| GitHub | [RustAudio/cpal](https://github.com/RustAudio/cpal) |
| 維護 | 活躍 |

**概述**：跨平台即時音訊 I/O。Bloop 主線已使用（`cpal = "0.15"`）。

**支援平台**：Linux (ALSA/JACK)、Windows (WASAPI/ASIO)、macOS (CoreAudio)、Android (Oboe)、WebAssembly

**即時特性**：
- 音訊回調 (callback) 線程自動提升為即時優先級
- 低延遲設計

**建議**：**Skip (for bloop-phys)** — bloop-phys 是離線研究引擎，不需要即時音訊輸出。在 phys-export 橋接回 Bloop 時才會間接使用（通過 Bloop 主線的 cpal）。

### 2.3 symphonia

| 項目 | 資訊 |
|------|------|
| crates.io | [symphonia](https://crates.io/crates/symphonia) |
| 最新版本 | 0.5.5 |
| 授權 | MPL-2.0 |
| 下載量 | 3.2M+ |
| GitHub | [pdeljanov/Symphonia](https://github.com/pdeljanov/Symphonia) |
| 維護 | 活躍 |

**概述**：純 Rust 多格式音訊解碼器。Bloop 主線已使用。支援 AAC, FLAC, MP3, OGG/Vorbis, WAV 等。

**效能**：與 FFmpeg 效能差距 +/-15%（依 codec 和硬體而定）。支援 SIMD 加速。

**建議**：**Skip (for bloop-phys)** — phys-measure 只需讀寫 WAV（用 hound 即可）。若未來需要讀取 FLAC/MP3 參考錄音再引入。symphonia 依賴較重，對研究 workspace 而言過於龐大。

---

## 3. 線性代數

### 3.1 nalgebra

| 項目 | 資訊 |
|------|------|
| crates.io | [nalgebra](https://crates.io/crates/nalgebra) |
| 最新版本 | 0.33.2 |
| 授權 | Apache-2.0 |
| 下載量 | 71M+ |
| GitHub | [dimforge/nalgebra](https://github.com/dimforge/nalgebra) |
| 維護 | 活躍（dimforge 團隊長期維護） |

**概述**：Rust 通用線性代數函式庫。支援編譯期固定大小與動態大小矩陣。

**適用場景**：
- **散射矩陣 (scattering matrix)**：橋接耦合的 2x2 ~ 6x6 小矩陣
- 矩陣分解：Cholesky, QR, LU, SVD, Eigenvalue
- 支援 `#[no_std]`（透過 feature flag）

**效能考量**：
- 小矩陣（<= 6x6）使用 `SMatrix` 完全 stack 分配
- 大矩陣可選 LAPACK 後端加速
- 相比 glam/cgmath 在圖形學小矩陣上稍慢，但對物理建模的中等大小矩陣很適合

**建議**：**Consider** — 等待評估實際需求。見下方 [3.4 需求分析](#34-需求分析bloop-phys-是否需要完整線性代數)。

### 3.2 ndarray

| 項目 | 資訊 |
|------|------|
| crates.io | [ndarray](https://crates.io/crates/ndarray) |
| 最新版本 | 0.16.x |
| 授權 | MIT / Apache-2.0 |
| 下載量 | 71M+ |
| GitHub | [rust-ndarray/ndarray](https://github.com/rust-ndarray/ndarray) |
| 維護 | 活躍但 API 仍在演進（breaking changes 預期中） |

**概述**：N 維陣列庫，類似 NumPy。支援切片視圖、廣播、BLAS 加速矩陣乘法。

**適用場景**：
- **FDTD 2D mesh**（響板模擬備案方案）：需要 2D 陣列高效遍歷
- 大規模數據處理（mel filterbank 矩陣等）

**生態系**：
- `ndarray-linalg`：SVD/eigenvalue（需 LAPACK）
- `ndarray-stats`：統計運算

**效能**：
- 矩陣乘法內建最佳化，可選 BLAS
- 遍歷效能優秀（連續記憶體佈局）

**建議**：**Consider** — 僅在 FDTD mesh 方案確定採用時才引入。Modal decomposition 不需要它。

### 3.3 faer

| 項目 | 資訊 |
|------|------|
| crates.io | [faer](https://crates.io/crates/faer) |
| 最新版本 | 0.23.2 |
| 授權 | MIT |
| GitHub | [sarah-quinones/faer-rs](https://github.com/sarah-quinones/faer-rs)（2.2k stars） |
| 維護 | 活躍（作者持續投入，已通過 JOSS 期刊同行審查） |

**概述**：純 Rust 高效能線性代數函式庫。專注中大型矩陣的代數運算與分解。

**效能**（Cholesky 分解基準）：

| 矩陣大小 | faer | nalgebra | 倍率 |
|----------|------|----------|------|
| 32x32 | ~2 us | ~5 us | 2.5x |
| 256x256 | ~0.2 ms | ~2 ms | 10x |
| 1024x1024 | ~7 ms | ~126 ms | 18x |

**適用場景**：
- 若需要 eigenvalue decomposition 計算 modal frequencies，faer 比 nalgebra 快一個量級
- 大型散射矩陣（多弦耦合）

**建議**：**Consider** — 效能顯著優於 nalgebra，但 API 較新、社群較小。在需要頻繁矩陣分解時（如從 FEM 計算 modal parameters）優先選用。

### 3.4 需求分析：bloop-phys 是否需要完整線性代數？

**實際使用場景盤點**：

| 場景 | 矩陣大小 | 頻率 | 需要的操作 |
|------|----------|------|-----------|
| 橋接散射矩陣 | 2x2 ~ 3x3 | 每 sample | 矩陣-向量乘法 |
| 多弦耦合 | 6x6 (鋼琴三弦) | 每 sample | 矩陣-向量乘法 |
| Modal 參數提取 | 50x50 ~ 200x200 | 初始化時一次 | Eigenvalue decomposition |
| FDTD mesh (備案) | 100x100 ~ 500x500 | 每 sample | 矩陣元素遍歷 |
| DTW 距離矩陣 | NxM (N,M ~ 數千) | 測試時 | 2D 陣列填充 |

**結論**：

1. **per-sample 路徑**（散射矩陣）：只需 2x2 ~ 6x6 矩陣乘法。不值得引入完整 LA 庫 — 直接手寫 inline 函數，全部 stack 分配，零開銷。
2. **初始化路徑**（modal 參數）：若需要從 FEM 結果計算 eigenvalues，用 faer（效能最佳）。但目前 modal parameters 從論文文獻直接取得，不需要運算時分解。
3. **FDTD mesh**：若採用此方案，ndarray 是合適選擇。但目前計劃以 modal decomposition 為主。
4. **DTW**：簡單 2D Vec 即可，不需要 ndarray。

**最終決策**：Phase B/C 先不引入任何 LA 庫。用手寫的固定大小矩陣運算覆蓋 per-sample 路徑。若後續需要 eigenvalue decomposition 或 FDTD，再按需引入 faer 或 ndarray。

---

## 4. DSP 原語

### 4.1 dasp

| 項目 | 資訊 |
|------|------|
| crates.io | [dasp](https://crates.io/crates/dasp) |
| 最新版本 | 0.11.x |
| 授權 | MIT / Apache-2.0 |
| GitHub | [RustAudio/dasp](https://github.com/RustAudio/dasp)（~1k stars） |
| 維護 | 中等活躍（2025 有 issue 活動，但核心代碼穩定） |

**概述**：PCM DSP 基礎設施。前身為 `sample` crate。提供 `Sample`、`Frame`、`Signal` trait 抽象。

**特色**：
- 零動態配置、零依賴
- `Sample` trait 泛型化不同位深（i16, f32, f64 等）
- `Frame` trait 泛型化聲道數（固定大小陣列實作至 32 聲道）
- `Signal` trait 為 Frame 迭代器
- 模組化：可只引入需要的子 crate（`dasp_sample`, `dasp_signal` 等）

**適用場景**：
- 採樣格式轉換（f64 → f32 → i16）
- 訊號串接與轉換

**建議**：**Skip** — bloop-phys 使用 `f64` 做物理模擬、最終輸出轉 `f32`。這個轉換太簡單，不值得引入一整個 crate。Bloop 主線也沒用它。保持一致。

### 4.2 fundsp

| 項目 | 資訊 |
|------|------|
| crates.io | [fundsp](https://crates.io/crates/fundsp) |
| 最新版本 | 0.23.0 |
| 授權 | MIT / Apache-2.0 |
| GitHub | [SamiPerttu/fundsp](https://github.com/SamiPerttu/fundsp) |
| 維護 | 活躍 |

**概述**：可組合的 DSP 函式庫，特色是 inline graph notation — 用 Rust 運算子重載描述音訊處理網路。

**設計亮點**（作為設計參考）：
- `AudioNode` (靜態) vs `AudioUnit` (動態) 雙系統
- 信號流分析可推導任意線性網路的頻率響應
- 運算子組合：`a >> b`（串接）、`a & b`（並聯）、`a ^ b`（分支）
- 零成本抽象：圖結構編碼在型別系統中

**作為依賴的問題**：
- API 設計理念與 Bloop 的 DSP graph 不同（fundsp 是聲明式，Bloop 是命令式）
- 引入會與 Bloop 現有的 `DspNode` trait 衝突
- 過於通用，物理建模不需要這麼豐富的組合能力

**建議**：**Skip (as dependency)** / **Study (as design reference)** — 不作為依賴引入，但其信號流分析和零成本抽象的設計思路值得學習。特別是 `AudioNode::process()` 的 per-sample 設計與 bloop-phys 的物理模擬循環相契合。

### 4.3 biquad

| 項目 | 資訊 |
|------|------|
| crates.io | [biquad](https://crates.io/crates/biquad) |
| 最新版本 | 0.4.x |
| 授權 | MIT / Apache-2.0 |
| GitHub | [korken89/biquad-rs](https://github.com/korken89/biquad-rs) |
| 維護 | 穩定（成熟，`#[no_std]` 相容） |

**概述**：獨立的 biquad 濾波器實作。支援 Direct Form 1 (DF1) 和 Direct Form 2 Transposed (DF2T)。

**特色**：
- `#[no_std]` — 可用於嵌入式
- DF1 適合即時重新調參（最小化瞬態雜訊）
- DF2T 適合靜態濾波器（最低計算成本、最佳數值穩定性）
- 支援 `f32` 和 `f64`

**適用場景**：
- phys-core 的頻率相依衰減濾波器（弦的 loss filter）
- phys-piano 的 hammer filter

**建議**：**Skip** — Bloop 主線已有自己的 biquad 實作（`src/dsp/biquad.rs`），phys-core 可以延用相同設計或重寫。引入外部 crate 反而增加 API 摩擦。但若需要 DF2T（目前 Bloop 用 DF1），可參考此 crate 的實作。

---

## 5. 基準測試與測試

### 5.1 criterion

| 項目 | 資訊 |
|------|------|
| crates.io | [criterion](https://crates.io/crates/criterion) |
| 最新版本 | 0.8.1 |
| 授權 | MIT / Apache-2.0 |
| 下載量 | 132M+ |
| GitHub | [criterion-rs/criterion.rs](https://github.com/bheisler/criterion.rs) |
| 維護 | 活躍（已轉移至新的 criterion-rs 組織） |
| MSRV | Rust 1.88+ |

**概述**：統計驅動的微基準測試框架。Rust 生態系的事實標準。

**特色**：
- 統計信賴區間（自動檢測效能回歸/改善）
- HTML 報告與圖表
- 參數化基準、基準群組
- 穩定版 Rust 可用（不需 nightly）
- 自動預熱與多次測量

**適用場景**：
- phys-core 的 per-sample 效能基準（waveguide、modal、hammer ODE）
- 回歸偵測：確保最佳化不退步

**建議**：**Use** — bloop-phys `benches/` 的唯一選擇。必備。

### 5.2 approx

| 項目 | 資訊 |
|------|------|
| crates.io | [approx](https://crates.io/crates/approx) |
| 最新版本 | 0.5.x |
| 授權 | Apache-2.0 |
| GitHub | [brendanzab/approx](https://github.com/brendanzab/approx) |
| 維護 | 2025 年有新維護者接手 |

**概述**：浮點近似比較。提供 `abs_diff_eq!`、`relative_eq!`、`ulps_eq!` 三種比較模式。

**適用場景**：
- 物理模擬的單元測試（f64 浮點結果比較）
- 驗證數值穩定性
- `assert_relative_eq!(actual, expected, epsilon = 1e-6)`

**建議**：**Use** — 物理建模大量使用浮點運算，每個模組都需要浮點近似比較。輕量且廣泛被依賴（nalgebra、ndarray 都用它）。

### 5.3 proptest

| 項目 | 資訊 |
|------|------|
| crates.io | [proptest](https://crates.io/crates/proptest) |
| 最新版本 | 1.9.0 |
| 授權 | MIT / Apache-2.0 |
| 下載量 | 75M+ |
| GitHub | [proptest-rs/proptest](https://github.com/proptest-rs/proptest) |
| 維護 | 被動維護（功能完整，偶爾更新） |
| MSRV | Rust 1.84+ |

**概述**：類似 Haskell QuickCheck / Python Hypothesis 的性質測試 (property testing) 框架。自動生成隨機輸入，發現失敗時自動最小化測試案例。

**適用場景**：
- 驗證物理模型的數值不變量：
  - 能量守恆（弦振動能量隨時間單調遞減）
  - 邊界條件（固定端位移恆為零）
  - 頻率精確度（基頻誤差 < N cents 對任意 MIDI note）
- 模糊測試：隨機參數組合不會造成 NaN / Inf / panic

**建議**：**Use** — 物理建模的正確性驗證特別適合 property testing。例如 `proptest! { fn energy_monotonic(vel in 0.1..1.0f64, freq in 100.0..4000.0) { ... } }`。

---

## 6. 視覺化（僅研究用途）

### 6.1 plotters

| 項目 | 資訊 |
|------|------|
| crates.io | [plotters](https://crates.io/crates/plotters) |
| 最新版本 | 0.3.x |
| 授權 | MIT |
| GitHub | [plotters-rs/plotters](https://github.com/plotters-rs/plotters)（4.5k stars） |
| 維護 | 活躍 |

**概述**：Rust 原生繪圖庫。支援 bitmap (PNG)、SVG、WASM Canvas 後端。

**支援圖表類型**：折線圖、散點圖、直方圖、K 線圖

**適用場景**：
- 研究報告中的頻譜對比圖
- phys-measure 的測試報告（LSD 隨時間變化、MFCC 差異熱力圖）
- 波形可視化

**注意**：依賴鏈較長（字型渲染等），編譯時間增加。

**建議**：**Consider** — 研究工具中可選用，但不應該是必要依賴。放在 `phys-measure` 的可選 feature 中：`plotters = { version = "0.3", optional = true }`。

### 6.2 textplots

| 項目 | 資訊 |
|------|------|
| crates.io | [textplots](https://crates.io/crates/textplots) |
| 最新版本 | 0.8.7 |
| 授權 | MIT |
| 下載量 | ~700k |
| GitHub | [loony-bean/textplots-rs](https://github.com/loony-bean/textplots-rs) |
| 維護 | 低活躍度 |

**概述**：終端機繪圖庫，使用 Braille 字元繪製折線圖。零外部依賴。

**適用場景**：
- 快速在 `cargo test` 輸出中查看波形/頻譜
- CI 環境中無 GUI 的視覺化

**限制**：
- 僅支援折線圖
- 解析度受限於終端寬度（預設 120x60 點）

**建議**：**Consider** — 調試期間快速可視化很有用。可作為 dev-dependency。但不是必需品。

---

## 7. SIMD

### 7.1 std::simd（nightly）

| 項目 | 資訊 |
|------|------|
| 模組 | `std::simd` |
| 狀態 | Nightly only（未穩定化） |
| 追蹤 | [rust-lang/portable-simd](https://github.com/rust-lang/portable-simd) |

**現狀（2025-2026）**：
- 仍在 nightly，穩定化進度緩慢
- 主要阻礙：`LaneCount<N>: SupportedLaneCount` bound 使泛型 API 繁瑣
- Swizzle API 設計未定案
- 分割為獨立 feature gate 逐步穩定化的提案進行中

**建議**：**Skip** — bloop-phys 應堅持 stable Rust。避免 nightly 依賴。

### 7.2 wide crate（stable SIMD）

| 項目 | 資訊 |
|------|------|
| crates.io | [wide](https://crates.io/crates/wide) |
| 授權 | Zlib / MIT / Apache-2.0 |
| GitHub | [Lokathor/wide](https://github.com/Lokathor/wide) |

**概述**：stable Rust 上的可攜式 SIMD 抽象。提供 `f32x4`、`f32x8` 等寬型別，自動對應底層 SIMD 指令。

**優勢**：
- 不需要 nightly
- 接近 `std::simd` 的 API（未來可平滑遷移）
- x86_64 + ARM 支援

**建議**：**Consider (Phase D)** — 初期以自動向量化為主，效能不足時再引入。

### 7.3 自動向量化 (Auto-Vectorization) 模式

**現狀**：Rust 編譯器（LLVM 後端）在以下條件下可自動向量化：

| 條件 | 狀態 |
|------|------|
| 整數運算 (i32, u32) | 穩定可靠 |
| 浮點運算 (f32, f64) | **stable 上不行**（需 `-C target-feature=+avx2` 或 nightly `-Z allow-features`） |
| 簡單迴圈（無分支） | 效果好 |
| 複雜演算法 | 可能反而更慢（150x 退化案例） |

**DSP 相關建議**：

1. **per-sample 物理迴圈**不依賴 SIMD — 每步依賴上一步結果（waveguide feedback loop），無法向量化
2. **block processing**（多音同時運算）才是 SIMD 的目標 — 例如 modal bank 的 N 個共振器同時計算
3. 在 release 模式下確保開啟 `-C target-cpu=native`

**具體模式**：

```rust
// 可自動向量化：獨立的 N 個共振器同時更新
fn update_modes(modes: &mut [ModeState; N], input: f64) {
    for mode in modes.iter_mut() {
        mode.y = mode.a * mode.y + mode.b * mode.y_prev + mode.c * input;
        mode.y_prev = mode.y;
    }
}

// 不可向量化：waveguide feedback loop（每步依賴上一步）
fn waveguide_tick(&mut self) -> f64 {
    let out = self.delay.read();
    let filtered = self.loss_filter.process_one(out);
    self.delay.write(filtered + self.excitation);
    out
}
```

**建議**：

- Phase B/C：專注演算法正確性，用 `cargo build --release` + `-C target-cpu=native`
- Phase D（整合回 Bloop）：用 criterion 找出瓶頸，再決定是否引入 `wide` 或手寫 `std::arch` intrinsics

---

## 8. 推薦依賴表

### phys-core（通用物理原語）

> 原則：**最小依賴**。per-sample hot path 不可有外部 crate 調用。

| 依賴 | 版本 | 用途 | 類型 |
|------|------|------|------|
| *(無外部依賴)* | — | — | — |

說明：phys-core 的 waveguide、modal、junction、exciter 全部手寫。2x2 ~ 6x6 矩陣運算內聯實作。確保零配置 (zero-alloc) per-sample 路徑。

**dev-dependencies**：

| 依賴 | 版本 | 用途 |
|------|------|------|
| approx | 0.5 | 浮點測試斷言 |
| proptest | 1.9 | 物理不變量性質測試 |
| criterion | 0.8 | 效能基準 |

### phys-measure（音色量測）

> 原則：FFT + 音訊 I/O，可用 heap 配置。

| 依賴 | 版本 | 用途 | 類型 |
|------|------|------|------|
| rustfft | 6.4 | FFT 核心 | required |
| realfft | 3.5 | 實數 FFT（LSD, MFCC） | required |
| hound | 3.5 | WAV 讀寫 | required |
| plotters | 0.3 | 報告圖表 | **optional** |

**dev-dependencies**：

| 依賴 | 版本 | 用途 |
|------|------|------|
| approx | 0.5 | 浮點測試 |

### phys-piano（鋼琴模型）

> 原則：依賴 phys-core，不直接依賴外部 LA 庫。

| 依賴 | 版本 | 用途 | 類型 |
|------|------|------|------|
| phys-core | workspace | 物理原語 | required |

**dev-dependencies**：

| 依賴 | 版本 | 用途 |
|------|------|------|
| phys-measure | workspace | 量測對比 |
| approx | 0.5 | 浮點測試 |
| proptest | 1.9 | 性質測試 |
| criterion | 0.8 | 效能基準 |
| hound | 3.5 | 測試輸出 WAV |

### phys-export（Bloop 橋接）

> 原則：薄包裝層，將 phys-piano 轉為 Bloop `Instrument` trait。

| 依賴 | 版本 | 用途 | 類型 |
|------|------|------|------|
| phys-piano | workspace | 鋼琴模型 | required |
| serde | 1.0 | JSON 參數表 | required |
| serde_json | 1.0 | JSON 讀取 | required |

### workspace root（benches/）

| 依賴 | 版本 | 用途 | 類型 |
|------|------|------|------|
| criterion | 0.8 | 統一基準測試 | dev |
| textplots | 0.8 | CI 快速可視化 | dev, optional |

---

## 附錄：決策摘要

| Crate | 決策 | 理由 |
|-------|------|------|
| rustfft | **Use** | 已驗證，phys-measure 必備 |
| realfft | **Use** | 實數 FFT 效率提升 2x |
| hound | **Use** | 輕量 WAV I/O，零依賴 |
| cpal | Skip | bloop-phys 不做即時輸出 |
| symphonia | Skip | 只需 WAV，symphonia 過重 |
| nalgebra | Skip (暫) | 小矩陣手寫更快，需要時再引入 |
| ndarray | Skip (暫) | 僅 FDTD 方案需要，目前用 modal |
| faer | Skip (暫) | 需要 eigenvalue 時首選，目前不需 |
| dasp | Skip | 格式轉換太簡單，不值得引入 |
| fundsp | Skip (依賴) | 設計理念不同，但值得學習 |
| biquad | Skip | Bloop 已有自己的實作 |
| criterion | **Use** | 效能基準必備 |
| approx | **Use** | 浮點測試必備 |
| proptest | **Use** | 物理不變量測試最佳工具 |
| plotters | Consider | 研究報告用，作 optional feature |
| textplots | Consider | CI 可視化，dev-dependency |
| std::simd | Skip | nightly only，不穩定 |
| wide | Consider | Phase D 效能最佳化時評估 |

---

## 參考來源

- [rustfft - crates.io](https://crates.io/crates/rustfft) / [GitHub](https://github.com/ejmahler/RustFFT)
- [realfft - crates.io](https://crates.io/crates/realfft) / [GitHub](https://github.com/HEnquist/realfft)
- [hound - crates.io](https://crates.io/crates/hound) / [GitHub](https://github.com/ruuda/hound)
- [cpal - crates.io](https://crates.io/crates/cpal) / [GitHub](https://github.com/RustAudio/cpal)
- [symphonia - crates.io](https://crates.io/crates/symphonia) / [GitHub](https://github.com/pdeljanov/Symphonia)
- [nalgebra - crates.io](https://crates.io/crates/nalgebra) / [GitHub](https://github.com/dimforge/nalgebra)
- [ndarray - crates.io](https://crates.io/crates/ndarray) / [GitHub](https://github.com/rust-ndarray/ndarray)
- [faer - crates.io](https://crates.io/crates/faer) / [GitHub](https://github.com/sarah-quinones/faer-rs)
- [dasp - crates.io](https://crates.io/crates/dasp) / [GitHub](https://github.com/RustAudio/dasp)
- [fundsp - crates.io](https://crates.io/crates/fundsp) / [GitHub](https://github.com/SamiPerttu/fundsp)
- [biquad - crates.io](https://crates.io/crates/biquad) / [GitHub](https://github.com/korken89/biquad-rs)
- [criterion - crates.io](https://crates.io/crates/criterion) / [GitHub](https://github.com/bheisler/criterion.rs)
- [approx - crates.io](https://crates.io/crates/approx) / [GitHub](https://github.com/brendanzab/approx)
- [proptest - crates.io](https://crates.io/crates/proptest) / [GitHub](https://github.com/proptest-rs/proptest)
- [plotters - crates.io](https://crates.io/crates/plotters) / [GitHub](https://github.com/plotters-rs/plotters)
- [textplots - crates.io](https://crates.io/crates/textplots) / [GitHub](https://github.com/loony-bean/textplots-rs)
- [wide - crates.io](https://crates.io/crates/wide) / [GitHub](https://github.com/Lokathor/wide)
- [FFTW Rust bindings](https://github.com/rust-math/fftw) — GPL，不採用
- [The state of SIMD in Rust in 2025](https://shnatsel.medium.com/the-state-of-simd-in-rust-in-2025-32c263e5f53d)
- [RustFFT vs FFTW benchmark](https://github.com/astral4/fft-benchmark)
- [Auto-Vectorization in Rust](https://www.nickwilcox.com/blog/autovec/)
