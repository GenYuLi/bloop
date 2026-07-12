# Realism 總藍圖與執行計畫(Master Plan)

> 日期:2026-07-11
> 狀態:**Active** — 這是 realism 路線的主計畫,其他文件是它的詳細設計附件
> 工作模式:**Mode A** — Withers 寫所有 code,Claude 做架構 + review,每個 Phase 結束有 Feynman checkpoint
> 配套學習資源:`2026-07-11-learning-map.md`(pull-based 查閱索引,不是先修課程)

## 0. 文件地圖

| 文件 | 角色 |
|------|------|
| **本文件** | 總路線圖:現狀實查、Phase 分解、任務清單、里程碑、風險 |
| `2026-07-06-pianoteq-realism-strategy.md` | 為什麼走「自動校準」路線(策略依據) |
| `2026-07-06-partial-tracking-design.md` | Phase M1 的詳細規格(資料結構、pipeline、測試表) |
| `2026-07-06-cmaes-calibration-design.md` | Phase C0–C4 的詳細規格(參數空間、loss、流程) |
| `2026-07-06-realism-tech-notes.md` | 技術背景與選型理由(CMA-ES、ESPRIT、DDSP 地圖) |
| `research/notes/01–10` | Phase 0 研究筆記(物理與演算法基礎,學習地圖的第一層) |
| `../../../docs/superpowers/specs/2026-04-22-phys-model-structural-fix-design.md` | 結構性補強的既有設計(P1 參照) |

**勘誤**:strategy 文件引用的 `2026-03-17-phys-piano-v2.md` 不存在,
實際結構設計文件是上表最後一列(主 repo 的 superpowers/specs 下)。

## 1. 願景與終點

**目標**:PhysPiano 的音色品質達到「量測指標 + 盲聽」雙重驗證下接近 Pianoteq 9
等級的物理建模鋼琴。手段不是加深物理,而是建立 **render → 量測 → 最佳化 → 重來**
的自動校準迴圈,把現有物理結構的潛力全部榨出,再由量測數據決定補哪個結構。

**怎麼知道到了**(逐級收緊):
1. 錨點音(A1/C4/C7 × pp/mf/ff)校準後感知距離較校準前下降 > 30%(C2)。
2. 88 鍵參數全部有出處(校準產物,不再手調)(C3)。
3. Partial-level 診斷報告能明確指出剩餘差距在哪個頻段/哪種行為(隨時)。
4. 盲聽:單音與和弦與 Salamander 對比「分不出哪個是合成」為長期北極星(P1+)。

**明確不做**(non-goals):
- End-to-end neural 合成(NSynth / MiniMax 音訊模型類):不可解釋、不可即時、
  違背物理模型路線。神經網路只允許出現在**工具鏈**(loss、參數 fitting、
  外部評分器),不出現在合成路徑。
- Google 相關技術的定位:Zimtohrli = 感知 loss(Phase Z)、DDSP = 響板參數
  fitting(P2)——都是工具鏈,不是合成器。
- 逐採樣復刻某台琴(Yamaha 式 sample tweaking)。Salamander 是參考系,不是目標本體。

## 2. 現狀盤點(2026-07-11 逐檔實查,非文件轉抄)

### 2.1 已存在且可用

| 元件 | 位置 | 備註 |
|------|------|------|
| STFT / 窗函數 | `phys-measure/src/stft.rs` | `stft()`、`Spectrogram`、quadratic interp 要自己加 |
| LSD | `phys-measure/src/lsd.rs` | |
| MFCC cosine | `phys-measure/src/mfcc.rs` | |
| DTW 對齊 | `phys-measure/src/dtw.rs` | 校準時**不用**(單音會把 attack 對歪) |
| compare 報告 | `phys-measure/src/report.rs` | `compare()` / `compare_with_config()` |
| 弦模型 | `phys-piano/src/string_model.rs` | `StringParams{b_coefficient, b1_damping, b2_damping,…}` |
| Hammer ODE | `phys-piano/src/hammer.rs` | `HammerParams{mass, stiffness, exponent, strike_ratio}`(Chaigne & Askenfelt 1994 文獻值) |
| Unison 耦合 | `phys-piano/src/coupled_strings.rs` | 見 2.2 的警訊 |
| 響板 | `phys-piano/src/soundboard.rs` | **12 modes**(v2 目標 ~50) |
| 渲染入口 | `phys-piano/src/piano.rs` | `render_note()`(**peak-normalize 0.9**)、`params_for_note(midi) -> CoupledParams` |
| 物理原語 | `phys-core/src/*`(delay_line, allpass, biquad, modal, waveguide) | 學習地圖 §2 的導讀對象 |
| 序列化 | phys-measure 與 phys-piano 都已依賴 serde/serde_json | partials JSON 不用加新依賴 |

### 2.2 文件宣稱有、實際沒有(本計畫已修正)

| 項目 | 文件說法 | 實際狀態 | 影響 |
|------|----------|----------|------|
| Zimtohrli | 「已有」 | **不存在**(grep 全 workspace 無) | 獨立成 Phase Z;粗校本來就不用它,精修可先用 LSD+MFCC 替代 |
| Stulov α/β | 校準參數 #3/#4 | `HammerParams` **沒有這兩個欄位**(hammer.rs 只在 doc comment 引用 Stulov 1995) | 初版參數向量降為 **9 維**;Stulov 遲滯移入 P1 結構候選 |
| Multi-res STFT loss | lib.rs 註解宣稱 | `stft.rs` 沒有對應函數 | 若精修需要,是一個小任務(Z 的替代方案) |
| detune / 耦合係數 | 校準參數 #8/#9 | `UNISON_DETUNE_CENTS = 1.0` 是**寫死常數**;耦合經 `bridge_ratio` | C0 需要「參數外露」工作(C0.2) |

### 2.3 警訊(實查發現,校準會撞到)

`coupled_strings.rs:212-221`:scattering 耦合係數 `coupling = 2/(N + bridge_ratio)`
算出來後 `let _ = coupling;`——**弦與弦之間的能量交換沒有顯式套用**,
註解聲稱「隱含在 bridge impedance 中」。雙段衰減(prompt/aftersound)的 knee
是校準 loss 的重要項;如果耦合路徑實際無效,CMA-ES 怎麼調 detune 都 fit 不出
正確的 knee。**C0.2 必須先驗證這條路徑**(見任務表),否則 C2 會浪費一整輪。

## 3. 全局地圖

```
Phase M0  decay_fit.rs(衰減擬合,純數學)          ── 無依賴,今天就能開工
   ↓
Phase M1  partials.rs(逐泛音分析 pipeline)        ── 依賴 M0
   ↓
Phase M2  Salamander 參考特徵表                     ── 依賴 M1
   ↓                                    ┌─ Phase Z  Zimtohrli 移植(平行,C2 精修前完成即可;
Phase C0  phys-calib 基礎設施            │           替代方案:LSD+MFCC 或補 multi-res STFT loss)
   ↓                                    │
Phase C1  Self-calibration 回收測試 ◀── 分水嶺 gate,不綠不往下
   ↓
Phase C2  錨點音校準(A1/C4/C7 × pp/mf/ff)+ 聽測
   ↓
Phase C3  88 鍵掃描 + 參數曲線平滑化
   ↓
Phase C4  整體驗證(和弦/踏板/全鍵報告)
   ↓
Phase P1  診斷驅動的結構補強(耦合矩陣/雙偏振/響板 modes/Stulov/longitudinal)
   ↓
Phase P2  DDSP 響板 fit(Python 訓練、Rust 推理)+ ESPRIT 診斷工具
   ↓
Phase P3  第二參考源(MAESTRO)抗過擬合
```

核心原則:**先榨乾現有結構(M+C),再加結構(P1),最後上梯度法(P2)。**
每個「要不要做下一步」由 partial-level 診斷數據決定,不靠聽感猜。

## 4. Phase 細目

任務格式:每個任務 = 檔案 + 介面 + 測試規格 + 完成判準。
**所有 code(含測試)由 Withers 撰寫**;Claude 對每個任務做設計討論與 code review。
TDD:先寫測試看它 fail,再實作到綠,每個任務一個 commit。
學習索引欄位指向 `2026-07-11-learning-map.md` 的對應節。

### Phase M0 — 衰減擬合 `decay_fit.rs`(預估 1–2 個工作天)

> **狀態 2026-07-11**:M0.1–M0.4 code + 測試完成(Claude 代打,Withers 授權;
> 14 個測試全綠)。**待 Withers code review + Feynman checkpoint 後才算關閉。**

目標:輸入 log-amplitude 包絡(dB vs 秒),輸出單段或雙段衰減模型。
純數學、零音訊依賴,是整個量測 pipeline 最深層的地基。

| # | 任務 | 介面(Produces) | 測試規格 | 學習索引 |
|---|------|-----------------|----------|----------|
| M0.1 | 單段線性回歸 | `fit_single(env: &[(f64, f64)]) -> SingleFit { slope_db_per_s, intercept_db, rss }`;`SingleFit::t60()` = 60/\|slope\| | 合成 e^(−t/τ) 包絡,T60=2.0s → 誤差 < 5%;斜率為 0 時 t60 回 `f64::INFINITY` 不是 panic | LM §3-M0 |
| M0.2 | 雙段 + knee 搜尋 | `fit_dual(env, knee_grid) -> DualFit { knee_secs, prompt: SingleFit, after: SingleFit, rss }`(knee grid:0.1–4.0s,步進 50ms) | 合成 −20/−6 dB/s、knee=0.8s → knee ±10%,兩段 T60 誤差 < 10% | LM §3-M0 |
| M0.3 | BIC 模型選擇 | `fit_decay(env) -> DecayFit`(enum Single/Dual);雙段斜率差 < 20% 時退回單段 | 單段訊號 + 白噪 SNR 40dB → 回報 Single(假 knee 拒絕) | LM §3-M0 |
| M0.4 | 噪音地板保護 | `fit_decay_with_floor(env, noise_floor_db)`:低於 floor+6dB 的樣本不參與擬合 | 尾段淹入噪音地板的合成訊號 → T60 不被尾段拉偏(誤差 < 5%) | LM §3-M0 |

**Feynman checkpoint M0**:向 Claude 解釋 (a) 為什麼 BIC 比「殘差誰小選誰」正確;
(b) knee 用 grid search 而不是把 knee 當連續參數做非線性擬合的理由。

### Phase M1 — 逐泛音分析 `partials.rs`(預估 4–6 個工作天)

> **狀態 2026-07-11**:M1.1–M1.6 完成(同 M0 待 review)。實作中兩個計畫外發現:
> (1) f0+B 估計必須用**漸進追蹤**(固定諧波網格在真實 B 下會抓錯高次泛音);
> (2) 新增 `peak_hold` 包絡前處理(unison 拍頻的深 null 會毒化衰減擬合的模型選擇)。

詳細規格見 `2026-07-06-partial-tracking-design.md` §4–5(資料結構 `PartialTrack` /
`NoteAnalysis`、`analyze_note()`、`partial_distance()`)。任務切分:

| # | 任務 | 內容 | 測試規格(全部合成訊號 ground truth) | 學習索引 |
|---|------|------|--------------------------------------|----------|
| M1.1 | Onset 偵測 | 10ms RMS window,超過 peak−40dB 的第一點 | 已知 onset 位置的合成音 → 誤差 < 10ms;前置靜音 1s 不影響 | LM §3-M1 |
| M1.2 | f0 + B 聯合估計 | STFT peak + 三點拋物線插值 → f_n²/n² 對 n² 線性回歸 → (f0, B),迭代一次 | 合成 20-partial 剛性弦(B=0.0012)→ B̂ 相對誤差 < 5%;f0 偏 +30 cents → 正確鎖定 | LM §3-M1(這裡會第一次真正用到 inharmonicity 物理) |
| M1.3 | Heterodyne 解調 | 每 partial 乘 e^(−j2πf_n t) → 4 階 Butterworth LP(截止 min(f0/3, 50Hz))雙向濾波 → magnitude 包絡 | 兩個相距 100Hz 的衰減正弦 → 各自包絡 T60 誤差 < 5%(串 M0 驗證) | LM §3-M1(heterodyne 是本 Phase 最值得學的技巧) |
| M1.4 | Attack 頻譜 | onset 後 0–50ms Hann + FFT → 1/3-octave 21 bands(100Hz–10kHz) | 已知頻譜的合成 attack → band 能量誤差 < 1dB | LM §3-M1 |
| M1.5 | 組裝 + serde | `analyze_note()` 全 pipeline + JSON roundtrip | `render_note(60, 80, 2.0, 4.0, 44100)` → partials > 10、全欄位有限值;JSON roundtrip 相等 | — |
| M1.6 | 距離函數 | `partial_distance(ref, test, weights)`(校準 loss 的主體,公式見 calib 設計 §5.1) | 相同輸入 → 0;單參數擾動 → 距離單調上升 | LM §3-C |

**Feynman checkpoint M1**:(a) 解釋 heterodyne 為什麼能把時間解析度做到比 STFT
frame 好;LP 截止頻率的頻寬約束從哪來。(b) 預測:A0(27.5Hz)的第 3 泛音和
C7 的第 3 泛音,哪個的 cents_dev 大?為什麼?(答案跟 B 隨音高的變化有關。)

### Phase M2 — Salamander 參考特徵表(預估 1–2 個工作天)

> **狀態 2026-07-11**:M2.1/M2.2 完成 — 9 個錨點 JSON 已 commit。Sanity:C4 的 B
> 跨力度一致(2.9e-4)、aftersound ~1 dB/s 吻合 Weinreich;prompt 率 29 dB/s 比
> 文獻陡(近麥 + 兩段模型平均效應,同 pipeline 比較不受影響)。C7 特徵稀疏如預期。
> M2.3(全 88 鍵)依計畫等 C2 通過。

| # | 任務 | 內容 | 完成判準 |
|---|------|------|----------|
| M2.1 | `tools/fetch_salamander.sh` | 下載 Salamander V3(Yamaha C5,48k/24bit,CC-BY-3.0),ffmpeg resample → 44.1kHz mono;WAV 進 `.gitignore` | 錨點音 9 檔(A1/C4/C7 × layer 2/8/14)就位;**只用原生採樣音,pitch-shift 過的 B 是錯的** |
| M2.2 | 批次分析 bin | `analyze_note` 跑錨點音 → `reference/salamander_features/midi{NN}_vel{L}.json` | 9 份 JSON commit;C4 mf 的 T60 對文獻 sanity check(prompt ≈ 5–8 dB/s 量級) |
| M2.3 | 全 88 鍵掃描 | 同上全量 | **等 C2 通過後才做**(避免在 pipeline 還會改時重跑) |

風險備忘:Salamander 有輕微房間聲 → T60 高估;對策是只擬合 onset 後 0.1–4s
並對文獻值 sanity check(partial-tracking 設計 §9)。

### Phase Z — Zimtohrli(平行支線,C2 精修前決策)

| # | 任務 | 內容 |
|---|------|------|
| Z.1 | 選型 spike(半天) | 三選一:(a) FFI binding 到 Google C++ 庫;(b) Rust 移植核心;(c) **先不做**,精修用 LSD+MFCC+新增 multi-res STFT loss 替代 |
| Z.2 | 依 Z.1 決策實作 | 驗證:對同一組 WAV,輸出與參考實作單調一致 |

預設建議:**選 (c) 起步**。粗校(C1–C2 前段)完全不需要感知 metric;
等粗校收斂後聽測,若 LSD+MFCC 精修結果已可接受,Z 直接降級為 P3 工作。
不要讓移植工程擋住主線。

### Phase C0 — `phys-calib` 基礎設施(預估 3–4 個工作天)

> **狀態 2026-07-11**:C0.1–C0.6 完成。**C0.2 的警訊全數證實並修復**(commit
> cb46c38):scattering 係數真的被丟棄 + `read_raw()` 繞過 Thiran 使 detune
> 整數化歸零 → 兩個 bug 修後 Weinreich 雙衰減真實湧現(有測試釘住)。
> `bridge_ratio` 預設 20 → 2000(舊值是死代碼,啟用後每趟損失 74% 能量)。
> 另修正:render hold 必須蓋滿分析窗(Salamander 主採樣無制音器)。

新 crate `crates/phys-calib/`(結構見 calib 設計 §3)。

| # | 任務 | 內容 | 測試/判準 | 學習索引 |
|---|------|------|-----------|----------|
| C0.1 | `render_note_raw()` | 不 normalize 的渲染入口(絕對音量留給 gain 參數吸收);audit 模型內隨機源並固定 seed | 同參數兩次 render 逐 sample 相等(決定性) | — |
| C0.2 | 參數外露 + **耦合路徑驗證** | `UNISON_DETUNE_CENTS` 常數 → `CoupledParams` 欄位;bridge_ratio 外露;**實驗驗證 2.3 的警訊**:掃 detune 0→3 cents,量 knee 是否移動 | 若 knee 不動 → 耦合路徑失效,先修它(升級為結構 bug fix)再繼續 | LM §3-P1(Weinreich) |
| C0.3 | `param_space.rs` | 9 維向量(K, p, strike_ratio, B, b1, b2, detune, bridge_ratio, gain)↔ [0,1]^9,log/linear 尺度,clamp + soft penalty | encode/decode roundtrip;越界 clamp 正確 | LM §3-C |
| C0.4 | `loss.rs` | partial loss 組合(公式與權重見 calib 設計 §5);跨 velocity 聯合(§5.2) | 相同 → 0;各單項擾動 → loss 上升 | LM §3-C |
| C0.5 | `optimize.rs` | `cmaes` crate 接線,λ = 4+⌊3·ln(9)⌋ = 10,σ₀ = 0.25,BIPOP restart;rayon 平行評估 | sphere function 煙霧測試:30 維內收斂到 < 1e-6 | LM §3-C(Hansen tutorial) |
| C0.6 | CLI | `calibrate --midi 60 --layers 2,8,14 --budget 3000` | 端到端跑通(dummy loss 亦可) | — |

**Feynman checkpoint C0**:(a) 為什麼 f0 不進參數向量(答案在 calib 設計 §4.1,
用自己的話講 B 與 f0 的糾纏);(b) 為什麼 CMA-ES 只看排名不看 loss 絕對值,
這給權重調整帶來什麼自由。

### Phase C1 — Self-calibration 回收測試(gate,預估 1–2 個工作天)

> **狀態 2026-07-11(進行中,已跑 3 輪)**:gate 的診斷價值全數兌現 —
> 第一輪 FAIL 直接揪出三個模型結構問題(B 實現率 1.5%、力頻譜過陡、
> strike 幾何加倍;全數修復,見 commit 3a74c61)。修復後 **B 回收 0.28%、
> b1 3.4%、detune 3.9%** 全過。
>
> **退化報告**(C1 的正式交付物):
> 1. **b2 條件可辨識**:nut filter 的固定 HF 衰減(C4 約 −45dB/s)是 b2 的
>    地板 — b2 低於地板時 loss 對它全平,回收值無意義但 loss 等價(無害);
>    高於地板才可辨識。實務含義:C3 平滑化時 b2 只在其可辨識區間可信。
> 2. **stiffness ↔ output_gain ↔ preemph_gain 三角退化**:三者都塑形
>    「亮度 × 音量」,單音特徵無法完全分離(K 592%/gain 157%/preemph 23%
>    誤差但 loss 持平)。對策(計畫 §9 預案):跨力度聯合已提供部分約束;
>    若 C3 外插不穩,固定 gain 或加 regularization。

用已知參數 render「假參考」,擾動每維 ±20%,看 CMA-ES 能否收斂回 ground truth。

- 通過條件:可辨識參數(B、b1、b2、detune)回收誤差 < 5%;loss < 未擾動 loss 的 1.1×。
- 同時交付:**參數退化報告**(哪些參數對互相抵消,如 K↑ vs gain↓)——
  這份報告直接決定 C3 平滑化時哪些參數能信。
- **這一關不全綠,不碰真實錄音。**

**Feynman checkpoint C1**:解釋「回收不了但 loss 很低」為什麼可接受、
它對外插(C3 曲線擬合)意味著什麼。

### Phase C2 — 錨點音校準(預估 2–3 個工作天 + 一夜機器時間)

> **狀態 2026-07-12:計算部分完成,聽測待 Withers。**
> C4 −53.7% ✅(40.44→18.74,達標);A1 −17.5% ⚠️(hammer/bridge 參數
> 跑極端值 = 結構誤差補償,餵 P1);C7 baseline 壞掉(手調表 B 離譜),
> 校準後 56.2 但 detune/preemph 頂上界 → **C3 前先放寬 treble 邊界**。
> 詳細數據見 `2026-07-11-c1-lab-notes.md`。CMA-ES population 平行化已
> 落地(4.5x,commit febcf7d),C3 全鍵掃描的機時預算可下修。

- A1(33) / C4(60) / C7(96) × Salamander layer {2, 8, 14},兩段式
  (粗校 w_z=0 budget 2000 → 精修 budget 1000,精修 metric 依 Z.1 決策)。
- 交付:3 份校準參數 + before/after WAV + 量測對比報告 + **聽測**。
- 成本預期:單 eval(3 layers render + 分析)1–2s,3000 evals / 8 cores ≈ 10–15 分/音。
- 成功判準:感知距離(或 LSD+MFCC 綜合)較校準前降 > 30%;聽測 pp/mf/ff 漸變自然。
- **失敗也是交付**:partial 診斷會指出差距集中在哪(attack 頻譜?aftersound 斜率?
  高頻 T60?)→ 直接餵給 P1 的優先級。

### Phase C3 — 88 鍵掃描 + 平滑化(預估 2–3 個工作天 + 一夜機器時間)

- M2.3 全鍵特徵表 → 全鍵校準 → 每參數 88 個點。
- 對 MIDI number 擬合低階曲線(分段 log-linear 或 3 階 spline,沿用
  `params_for_note` 結構)——**單音 fit 吸收錄音個體怪癖,曲線只留物理趨勢**。
- 離群點(> 3σ)標記人工檢查。
- 交付:新的 `params_for_note` 錨點表,每個值有出處。

### Phase C4 — 整體驗證(1 個工作天)

88 鍵 render vs Salamander 全面量測報告 + 和弦/踏板聽測
(校準是單音的,多音交互靠物理結構本身——這裡聽出的問題屬於 P1)。

### Phase P1 — 診斷驅動的結構補強(範圍由 C2/C4 數據決定)

候選結構與**觸發條件**(不預先全做,診斷指到哪修到哪):

| 候選 | 觸發條件(診斷特徵) | 參照 |
|------|----------------------|------|
| 弦間耦合矩陣真正套用 | C0.2 驗證失敗,或 knee 深度 fit 不上 | Weinreich 1977;tech-notes §3 |
| 雙偏振(two-polarization) | aftersound 斜率怎麼調都 fit 不上 | Weinreich 1977;tech-notes §3 |
| 響板 12 → 50+ modes | 中低頻共振峰形狀差、殘差頻譜有規律尖峰 | Bank/Zambon/Fontana 2010;04-22 結構設計 |
| Stulov α/β 遲滯 | attack 頻譜跨 velocity 的變化趨勢 fit 不上(pp/ff 接觸時間差) | Stulov 1995 |
| Longitudinal phantom partials | 參考錄音有、合成音沒有的非泛音列成分(ESPRIT 可驗) | 04-22 結構設計 |
| Sympathetic 88 弦驗證 | 踏板聽測差 | Salamander pedal 系列樣本當參考 |

每補一個結構 → 對應參數進向量 → 重跑該音域校準(迴圈已建好,增量成本低)。

### Phase P2 — DDSP 響板 + ESPRIT(進入條件:P1 指向響板,或參數量 > 50 維)

- DDSP 響板 fit:可微分 modal bank(50–100 modes = 150–300 維,超出 CMA-ES
  舒適區)+ multi-scale spectral loss + Adam;**訓練用 Python
  (`tools/ddsp-trainer/`,目錄尚未建立),推理仍純 Rust**(參數表塞回 `ModalBank`)。
- ESPRIT 診斷工具(`esprit.rs`):驗證 unison detune/雙偏振假設、偵測 phantom
  partials。`nalgebra` SVD 即可。
- 詳見 tech-notes §2、§6。

### Phase P3 — 抗過擬合(長期)

第二參考源(MAESTRO Disklavier 錄音)抽查;若 Z 未做,此時重新評估。

## 5. 里程碑總表

| 里程碑 | 內容 | 預估(15–20h/週) |
|--------|------|------------------|
| **M**:量測地基完成 | M0 + M1 + M2 錨點 | 2–3 週 |
| **C-gate**:回收測試綠 | C0 + C1 | +1.5–2 週 |
| **C-音**:第一個校準音可聽 | C2 | +1 週 |
| **C-全**:88 鍵校準參數表 | C3 + C4 | +1–1.5 週 |
| **P**:結構補強迭代 | P1 起 | 數據決定,逐項 1–2 週 |

第一個「聽得到的成果」(C2 錨點音 before/after)預估在 **6–8 週**後。
中途每個 Phase 都有獨立可驗證的交付物,隨時可停在乾淨的點。

## 6. 風險彙總(新增項在前,舊項見各設計文件)

| 風險 | 影響 | 對策 |
|------|------|------|
| **弦間耦合路徑實際無效**(2.3 警訊) | knee 相關 loss 項永遠 fit 不上,C2 浪費 | C0.2 先做敏感度實驗;失效就先修 |
| **參數外露工程比預期大**(detune/coupling 埋在建構流程) | C0 拖長 | C0.2 只外露校準需要的最小集合,不做通用參數系統 |
| Zimtohrli 移植吸走主線時間 | M/C 停滯 | 預設 Z.1 選 (c) 替代方案,Z 降級為支線 |
| 參數退化(K vs gain 等) | 回收失敗、外插不可靠 | C1 揪出;固定 gain 或 regularization |
| 過擬合單一錄音/房間 | 換參考就難聽 | C3 平滑化;P3 第二來源抽查 |
| 模型結構性缺陷 | loss 卡高原 | 這正是有價值的訊號:診斷指出缺哪個機制 → P1 |
| render 太慢拖垮迭代 | 校準跑不完 | 粗校縮短 render(hold 1s + tail 3s);rayon 平行 |

## 7. 工作方式(Mode A 具體化)

1. 每個任務開工前:Withers 讀學習地圖對應節(若需要),與 Claude 對齊介面設計。
2. **Withers 寫測試 → 看它 fail → 寫實作 → 綠 → commit**(一任務一 commit)。
3. Claude 每個任務做 code review(正確性、rust-conventions、數值穩定性)。
4. 每個 Phase 結束:Feynman checkpoint——Withers 用自己的話解釋核心機制,
   Claude 追問到講得清為止,才進下一 Phase。
5. 聽測規則沿用主線:音訊變更 → WAV export → 人耳確認後才繼續。
   (校準路線的意義正是讓「人耳確認」從調參工具降級為最終驗收。)
