# Partial Tracking 量測模組設計（草稿）

> 日期：2026-07-06
> 狀態：Draft（Claude Fable 5 建議草稿）
> 上游策略：`2026-07-06-pianoteq-realism-strategy.md` 第 5 節步驟 1
> 下游依賴：`2026-07-06-cmaes-calibration-design.md`（校準迴圈的 loss 來源）

## 1. 目標

給 `phys-measure` 加一個 **逐泛音分析模組**：輸入單音 WAV，輸出每個 partial 的
（頻率、起始振幅、T60、雙段衰減轉折點）+ 音級層級的（f0、inharmonicity B、attack 頻譜）。

解決的問題：Zimtohrli/LSD 只給「距離多遠」，不給「該改哪個參數」。
Partial-level 特徵直接映射到物理參數：

| 量測誤差 | 對應物理參數 |
|---------|-------------|
| 泛音頻率偏移（cents） | `StringParams.b_coefficient` |
| 高次泛音 T60 太短/太長 | `b2_damping`（頻率相依阻尼） |
| 全體 T60 偏差 | `b1_damping`（空氣阻尼） |
| 雙段衰減轉折點位置 | unison 耦合係數 / detune |
| 起始泛音振幅分佈 | hammer `stiffness` / `exponent` / `strike_ratio` |
| attack 0–50ms 頻譜 | hammer 接觸時間（Stulov `alpha`/`beta`） |

## 2. 現狀

`phys-measure` 已有：`stft.rs`（StftConfig/Spectrogram）、`lsd`、`mfcc`、
`dtw`（dtw_align/apply_warp）、`report.rs`（compare API）。
（**勘誤 2026-07-11**：原文誤列 `zimtohrli`——尚未實作，見 master plan Phase Z。）
**缺**：任何 partial-level 分析。`phys-piano/reference/` 目錄尚不存在（無參考錄音）。

## 3. 模組結構

```
crates/phys-measure/src/
  partials.rs      # 新增：pipeline 主體 + 資料結構 + JSON serde
  decay_fit.rs     # 新增：單段/雙段衰減擬合（純數學，獨立測試）
  esprit.rs        # 新增（Phase 2）：高解析度頻率估計
crates/phys-piano/
  reference/                      # 新增：Salamander 參考（gitignore WAV，commit JSON）
    salamander_features/*.json    # 目標特徵表
tools/
  fetch_salamander.sh             # 下載 + resample 腳本
```

新依賴：`serde` + `serde_json`（僅 phys-measure，非 hot path）。
Phase 2 的 ESPRIT 需要 `nalgebra`（SVD）。

## 4. 資料結構

```rust
/// 單一泛音的量測結果。
#[derive(Serialize, Deserialize, Debug, Clone)]
pub struct PartialTrack {
    /// 泛音序號 n（1 = 基頻）。
    pub index: usize,
    /// 量測到的平均頻率（Hz）。
    pub freq_hz: f64,
    /// 相對理想諧波 n·f0 的偏移（cents）——inharmonicity 的直接表現。
    pub cents_dev: f64,
    /// 起始振幅（dB，相對最強 partial = 0 dB）。
    pub initial_db: f64,
    /// Prompt decay T60（秒）。
    pub t60_prompt: f64,
    /// Aftersound T60（秒）；單段衰減時為 None。
    pub t60_after: Option<f64>,
    /// 雙段衰減轉折點（秒，自 onset 起算）。
    pub knee_secs: Option<f64>,
}

/// 一個音（一個 velocity layer）的完整分析。
#[derive(Serialize, Deserialize, Debug, Clone)]
pub struct NoteAnalysis {
    pub midi: u8,
    /// velocity layer 標記（Salamander 1–16；合成端用 MIDI velocity）。
    pub velocity: u8,
    /// 量測到的基頻（Hz）。
    pub f0_hz: f64,
    /// 擬合出的 inharmonicity 係數。
    pub b_coefficient: f64,
    pub partials: Vec<PartialTrack>,
    /// Attack 特徵：onset 後 0–50ms 的 1/3-octave band 能量（dB）。
    pub attack_bands_db: Vec<f64>,
}

/// 分析入口。midi 是先驗（我們永遠知道在分析哪個音）。
pub fn analyze_note(signal: &[f64], sample_rate: f64, midi: u8) -> Result<NoteAnalysis, AnalysisError>;

/// 校準用距離：兩份分析的加權差異（見 calibration 設計文件的 loss 定義）。
pub fn partial_distance(reference: &NoteAnalysis, test: &NoteAnalysis, weights: &PartialWeights) -> f64;
```

## 5. Pipeline 詳細規格

### 5.1 前處理
- Onset 偵測：能量包絡（10ms RMS window）超過 peak−40dB 的第一點。
- 從 onset 切齊，分析長度 = min(訊號長, 10s)。

### 5.2 f0 + B 聯合估計
- 先驗：midi → 理論頻率 f_expected（含 Railsback 偏移容差 ±50 cents）。
- 在 f_expected ±50 cents 內找最強 STFT peak → f0 初估。
- 量測前 K 個 partial 的 peak 頻率（K = min(30, Nyquist/f0)），
  每個 peak 用 quadratic interpolation（三點拋物線）細化 bin 頻率。
- 用剛性弦公式 **f_n = n·f0·√(1 + B·n²)** 做最小平方擬合：
  對 f_n²/n² = f0²·(1 + B·n²) 做線性回歸（x = n², y = f_n²/n²），
  斜率/截距 → B 與修正後 f0。迭代一次（用新 B 重新預測 peak 搜尋窗）。
- 參考：Galembo & Askenfelt 1999（inharmonicity 量測法）。

### 5.3 逐 partial 振幅包絡：Heterodyne 解調
對每個 partial n：
1. 乘上 e^(−j2πf_n t) 把該 partial 移到 DC。
2. Low-pass（截止 = min(f0/3, 50 Hz)，4th-order Butterworth，雙向濾波消相位延遲）。
3. 取 magnitude → 該 partial 的振幅包絡（時間解析度遠優於 STFT frame）。

**頻寬約束**：LP 截止必須 < 相鄰 partial 間距的一半。高音高次泛音間距大沒問題；
低音（A0 的 partial 間距 ≈ 27.5 Hz）截止要壓到 ~9 Hz，仍足夠量 T60。

### 5.4 衰減擬合（`decay_fit.rs`）
輸入：log-amplitude 包絡（dB vs 秒），skip 前 30ms（attack transient）。
1. **單段模型**：線性回歸 → slope（dB/s）→ T60 = 60/|slope|。
2. **雙段模型**：knee 位置 grid search（0.1s–4s，步進 50ms），
   兩側各做線性回歸，取總殘差最小的 knee。
3. **模型選擇**：BIC 比較單段 vs 雙段；雙段斜率差 < 20% 時退回單段
   （避免把噪音擬合成假 knee）。
4. 噪音地板保護：包絡低於 noise floor +6dB 的段落不參與擬合。

### 5.5 Attack 頻譜
Onset 後 0–50ms 加 Hann window，FFT，聚合成 1/3-octave bands（100Hz–10kHz，21 bands）。
捕捉 hammer 接觸時間造成的頻譜差異（pp 長接觸 → 高頻少）。

### 5.6 ESPRIT（Phase 2，可延後）
Heterodyne 對「單一 partial 內的 unison 拍頻」（2–3 根弦 detune ~1–2 cents，
頻差 <1 Hz）只能看到拍動的包絡，分不出成分頻率。ESPRIT 子空間法可以：
- 對 heterodyne 後的複數訊號建 Hankel matrix → SVD → rotational invariance → 頻率。
- 用途：驗證 unison detune 與 two-polarization 假設、量測耦合強度。
- **先不做**——雙段衰減擬合（5.4）已足夠餵校準 loss，ESPRIT 是診斷利器但非必需。
- 參考：Roy & Kailath 1989；Badeau, David & Richard 2006（audio 高解析度譜估計）。

## 6. Salamander 參考特徵表（Phase 0 + 收尾）

- **Phase 0**：`tools/fetch_salamander.sh` — 下載 Salamander Grand Piano V3
  （Yamaha C5，48kHz/24bit，16 velocity layers，CC-BY-3.0），
  sox/ffmpeg resample 到 44.1kHz mono f64。WAV 進 `.gitignore`，只 commit 特徵 JSON。
- **收尾**：批次跑 analyze_note，輸出
  `reference/salamander_features/midi{NN}_vel{L}.json`。
  先做錨點音 A1(33)/C4(60)/C7(96) × layer {2, 8, 14}（≈ pp/mf/ff），驗證後掃全部。

## 7. 驗證（TDD——每項先寫測試）

全部用合成訊號、已知 ground truth：

| 測試 | 輸入 | 通過條件 |
|------|------|---------|
| 單段衰減 | 440Hz 正弦 × e^(−t/τ)，T60=2.0s | T60 誤差 < 5% |
| 雙段衰減 | 兩段斜率 −20/−6 dB/s，knee=0.8s | knee ±10%，兩段 T60 誤差 < 10% |
| 假 knee 拒絕 | 單段 + 白噪 SNR 40dB | 回報單段（t60_after = None） |
| B 擬合 | 合成 20-partial 剛性弦頻譜，B=0.0012 | B̂ 相對誤差 < 5% |
| f0 先驗抗擾 | f0 偏移 +30 cents 的訊號 | 正確鎖定，cents_dev ≈ +30 |
| 端到端 | `render_note(60, 80, 2.0, 4.0, 44100)` 的輸出 | partials 數 > 10，全欄位有限值 |
| roundtrip | NoteAnalysis → JSON → NoteAnalysis | 相等 |

最後一關（人工）：對 Salamander C4 mf 跑分析，肉眼檢查
T60 曲線 vs 文獻值（C4 prompt ≈ 5–8 dB/s 量級）合理。

## 8. 效能

離線分析，非 hot path，heap/Vec 隨意。一個 10s 音 × 30 partials 的
heterodyne ≈ 30 × O(N) 濾波，estimate < 1s——校準迴圈內層可接受。
若成瓶頸：partial 迴圈用 rayon 平行。

## 9. 風險

| 風險 | 影響 | 備案 |
|------|------|------|
| Salamander 錄音含房間殘響 | T60 被高估（尤其高頻早期反射） | 只擬合 onset 後 0.1–4s；文獻值 sanity check |
| 高音 B 大 → partial 間距不均 | peak 搜尋窗跑錯 | 迭代 B 修正搜尋窗（5.2 已含） |
| 低音 partial 密集 | heterodyne 頻寬不夠 | 截止壓到 f0/3；仍不行才動用 ESPRIT |
| 極高音（C7+）只有 3–5 個 partial | 特徵太少 | 加重 attack_bands 與 Zimtohrli 權重 |

## 10. 論文參考

| 論文 | 用途 |
|------|------|
| Galembo & Askenfelt 1999 | inharmonicity 量測方法 |
| Weinreich 1977 | 雙段衰減物理解釋（quote 拍頻預期值） |
| Serra & Smith 1990 (SMS) | sinusoidal modeling 框架 |
| Roy & Kailath 1989 | ESPRIT 原始論文 |
| Badeau, David & Richard 2006 | audio 高解析度譜估計實務 |
