# CMA-ES 自動參數校準迴圈設計（草稿）

> 日期：2026-07-06
> 狀態：Draft（Claude Fable 5 建議草稿）
> 上游策略：`2026-07-06-pianoteq-realism-strategy.md` 第 5 節步驟 2
> 前置依賴：`2026-07-06-partial-tracking-design.md`（loss 的主要來源）

## 1. 目標

建立 **render → 量測 → 最佳化器調參 → 重來** 的自動校準迴圈，
把 PhysPiano 的每音物理參數 fit 到 Salamander 參考特徵，取代手動聽感調參。

這是整個 realism 策略的核心交付物：Pianoteq 與「手調到死」的分水嶺。

## 2. 現狀

- `PianoModel` 參數散在 `StringParams`（fundamental_hz, b_coefficient, b1_damping,
  b2_damping）、`HammerParams`（mass, stiffness, exponent, strike_ratio, alpha, beta）、
  `CoupledParams`（num_unison, detune…），由 `params_for_note(midi, stretch)` 用
  分段 log-linear 內插產生——內插曲線的錨點值全是文獻值 + 手調。
- `render_note()` **輸出 normalize 到 0.9 peak**——絕對音量資訊被丟掉，
  校準需要新的 `render_note_raw()`（不 normalize）。
- 量測端有 Zimtohrli/LSD/MFCC；partial tracking 完成後有 `partial_distance()`。

## 3. 新 crate：`phys-calib`

```
crates/phys-calib/
  Cargo.toml          # deps: phys-piano, phys-measure, cmaes, rayon, serde, serde_json
  src/
    lib.rs
    param_space.rs    # 參數向量 ↔ 物理參數映射 + bounds
    loss.rs           # 組合 loss
    optimize.rs       # CMA-ES 外圈 + restart 策略
  src/bin/
    calibrate.rs      # CLI: calibrate --midi 60 --layers 2,8,14 --budget 3000
```

離線工具，不進 hot path，無即時效能約束。

## 4. 參數空間（`param_space.rs`）

### 4.1 每音參數向量（初版 11 維）

| # | 參數 | 範圍 | 尺度 | 說明 |
|---|------|------|------|------|
| 0 | hammer.stiffness | [1e8, 1e11] | log | Hertzian K |
| 1 | hammer.exponent | [2.0, 4.0] | linear | p |
| 2 | hammer.strike_ratio | [0.06, 0.16] | linear | 敲擊點 |
| 3 | hammer.alpha | 文獻值 ±5× | log | Stulov 遲滯 |
| 4 | hammer.beta | 文獻值 ±5× | log | Stulov 遲滯 |
| 5 | string.b_coefficient | [1e-5, 0.2] | log | inharmonicity |
| 6 | string.b1_damping | [0.01, 5.0] | log | 頻率無關阻尼 |
| 7 | string.b2_damping | 現值 ±10× | log | 頻率相依阻尼 |
| 8 | unison detune spread | [0.0, 3.0] cents | linear | 雙段衰減 knee 主控 |
| 9 | unison 耦合係數 | 現值 ±5× | log | knee 深度 |
| 10 | output gain | [0.1, 10] | log | 吸收音量自由度 |

**注意**：`f0` 不參與最佳化——直接取自參考錄音量測值（含 stretch tuning），
省一維並避免和 B 糾纏。

### 4.2 正規化

CMA-ES 在 **[0,1]^n 正規化空間**工作：
```rust
pub struct ParamSpec { pub lo: f64, pub hi: f64, pub log_scale: bool }
pub fn decode(x_norm: &[f64], specs: &[ParamSpec]) -> PhysicalParams;  // clamp + 反映射
pub fn encode(p: &PhysicalParams, specs: &[ParamSpec]) -> Vec<f64>;
```
log 尺度參數映射 `lo·(hi/lo)^x`。越界值 clamp + loss 加 penalty（soft barrier）。

## 5. Loss（`loss.rs`）

### 5.1 單一 (note, velocity) 的 loss

```
L = w_f · mean_n |cents_dev_synth(n) − cents_dev_ref(n)| / 10        // 頻率項
  + w_t · mean_n |ln(T60_synth(n) / T60_ref(n))|                     // 衰減項
  + w_a · mean_n |initial_db_synth(n) − initial_db_ref(n)| / 6       // 振幅分佈項
  + w_k · knee_mismatch                                              // 雙段衰減項
  + w_b · mean_band |attack_db_synth − attack_db_ref| / 6            // attack 項
  + w_z · zimtohrli_distance                                         // 感知總項
```

- 初始權重 w_f=w_t=2, w_a=w_k=w_b=1, w_z=4（各項已粗略歸一到同量級，聽測後調）。
- partial 配對：按 index n 對齊；只比雙方都有的 partial；缺失 partial 罰固定值。
- knee_mismatch：兩邊都有 → |ln(knee ratio)|；一邊有一邊沒有 → 罰 1.0。
- **Zimtohrli 只在 refinement 階段開啟**（見 6.3）——它最貴且梯度資訊最模糊。
- **陷阱**：純 spectral loss 對音高不敏感（Turian & Henry），所以 w_f 的
  partial 頻率項必須存在，不能只靠 w_z。

### 5.2 跨 velocity layer 聯合

Hammer 參數（K, p, alpha, beta）的意義就是「一組參數解釋所有力度」——
分層各自 fit 會讓它們退化成查表。所以：

```
L_note = Σ_{layer ∈ {pp, mf, ff}} L(note, layer)
```

一次最佳化同時 render 3 個 velocity，共用同一參數向量。
弦參數（B, b1, b2）本來就與力度無關，聯合 fit 順便提供一致性約束。

### 5.3 對齊與長度

- 兩邊都從 onset 切齊（partial tracking 的 onset 偵測）。
- render 時長 = 參考裁切長度（Salamander 中音域取 hold 2s + tail 6s）。
- 不用 DTW——單音無時間彎曲需求，DTW 反而可能把 attack 對歪。

## 6. 最佳化流程（`optimize.rs`）

### 6.1 引擎

- Rust `cmaes` crate；population λ = 4 + ⌊3·ln(11)⌋ = 11，初始 σ = 0.25。
- 收斂條件：loss 改善 < 1e-3 連續 20 代，或 budget 用盡（預設 3000 evals）。
- **BIPOP restart**：卡住就以更大 population 重來（loss 面預期多峰）。
- 平行：一代內 λ 個 candidate 用 rayon 平行評估（render 互相獨立）。
- **決定性**：模型內若有噪音源（key click 等）固定 seed，否則 CMA-ES 會追噪音。

### 6.2 成本估算

單 eval = render 3 layers × 8s + 分析 ≈ 1–2s（release build）。
3000 evals / 8 cores ≈ **10–15 分鐘/音**。88 鍵 × 3 layers 一夜可跑完。

### 6.3 兩段式

1. **粗校**：只用 partial loss（w_z=0），budget 2000。
2. **精修**：從粗校結果起步，開啟 Zimtohrli，σ=0.1，budget 1000。

## 7. 執行階段

### Phase C0：基礎設施
`render_note_raw()`（不 normalize）+ param_space + loss 骨架 + CLI 骨架。

### Phase C1：Self-calibration 測試（最關鍵的驗證，先做）
**用已知參數 render 一個「假參考」，擾動參數向量（每維 ±20%），
看最佳化器能否收斂回 ground truth。**

- 通過條件：可辨識參數（B、b1、b2、detune）回收誤差 < 5%；
  loss 降到 < 未擾動 loss 的 1.1×。
- 這一步同時暴露：參數退化（兩參數互相抵消 → 回收不了但 loss 低，
  可接受）、loss 面病態、bug。**在碰真實錄音前必須全綠。**

### Phase C2：錨點音校準
A1(33) / C4(60) / C7(96) × Salamander layer {2, 8, 14}。
產出：3 份校準參數 + before/after WAV + Zimtohrli 對比 + **聽測**。

### Phase C3：88 鍵掃描 + 平滑化
- 全鍵校準 → 每參數得到 88 個點。
- **對 MIDI number 擬合低階曲線**（分段 log-linear 或 3 階 spline，
  沿用 `params_for_note` 的結構）——這是防過擬合的關鍵：
  單音 fit 會吸收該錄音的個體怪癖，平滑曲線只保留物理趨勢。
- 離群點（偏離曲線 >3σ）標記人工檢查——通常是該音的 fit 失敗或錄音異常。
- 最終交付：新的 `params_for_note` 錨點表（取代手調文獻值）。

### Phase C4：整體驗證
88 鍵 render vs Salamander 全面 Zimtohrli 報告 + 和弦/踏板聽測
（校準是單音的，多音交互靠物理結構本身）。

## 8. 成功指標

- Self-calibration 回收測試通過（C1）。
- 錨點音 Zimtohrli distance 較校準前下降 **> 30%**。
- 聽測：pp/mf/ff 音色漸變自然（Stulov 參數 fit 對了的話這是免費的）。
- `params_for_note` 全部錨點值有出處（校準產物，不再是手調）。

## 9. 風險

| 風險 | 影響 | 備案 |
|------|------|------|
| 參數退化（K↑ 可被 gain↓ 抵消等） | 回收失敗、外插不可靠 | C1 揪出；固定 gain 或加 regularization |
| 過擬合單一錄音/房間 | 換參考就難聽 | C3 平滑化；保留 Zimtohrli 對第二來源抽查 |
| Loss 多峰卡局部解 | 校準結果差 | BIPOP restart；粗校/精修兩段式 |
| 模型結構性缺陷（參數怎麼調都到不了） | loss 卡高原 | 這正是有價值的訊號：partial 診斷指出缺哪個機制 → 回頭補結構（如響板 modes） |
| render 太慢拖垮迭代 | 校準跑不完 | 粗校階段縮短 render（hold 1s + tail 3s）；只精修用全長 |

## 10. 論文參考

| 資料 | 用途 |
|------|------|
| Hansen 2016 (CMA-ES tutorial, arXiv:1604.00772) | 演算法 + 超參數選擇 |
| Stulov 1995 | hammer 遲滯參數的物理合理範圍 |
| Bank, Zambon & Fontana 2010 (IEEE TASLP) | 商用級校準流程的參照系 |
| Turian & Henry 2020 ("I'm sorry for your loss") | spectral loss 音高盲點 |
