# Realism 關鍵技術與方向補充筆記

> 日期：2026-07-06
> 狀態：Reference notes（Claude Fable 5 建議草稿）
> 配套：`2026-07-06-pianoteq-realism-strategy.md`、
> `2026-07-06-partial-tracking-design.md`、`2026-07-06-cmaes-calibration-design.md`

不是執行計畫，是兩份設計草稿背後的技術背景、選型理由、與更長期的方向地圖。

## 1. CMA-ES 入門（為什麼選它）

**是什麼**：Covariance Matrix Adaptation Evolution Strategy——
不需要梯度的連續空間最佳化器。維護一個多維高斯分佈，每代抽 λ 個候選點、
評估、用排名（不是 loss 絕對值）更新分佈的均值與共變異矩陣。

**為什麼適合我們**：
- 模型是 Rust + per-sample 回饋迴圈 + ODE，**不可微分**——梯度法出局。
- 10–50 維是 CMA-ES 的甜蜜區（我們 11 維）。
- 共變異矩陣自動學會參數間的相關性（例如 B 和 f0 的糾纏、K 和 gain 的部分抵消），
  比 Nelder-Mead 在病態 loss 面上穩健得多。
- 只依賴排名 → 對 loss 的單調變換不變，權重調整不用重新調 optimizer。

**實務要點**：
- population λ = 4 + ⌊3·ln(n)⌋（11 維 → 11），初始 σ ≈ 搜尋範圍的 1/4。
- 卡住用 **BIPOP restart**（交替大/小 population 重啟）。
- 候選點評估必須**決定性**——模型裡的隨機源（噪音 exciter）要固定 seed。
- Rust 生態：`cmaes` crate；想先快速驗證流程可用 `argmin` 的 Nelder-Mead
  （更簡單但高維易卡）。
- 文獻：Hansen 2016 tutorial (arXiv:1604.00772)——只需要讀 practical hints 章節。

## 2. ESPRIT 高解析度譜估計入門

**解決的問題**：FFT 的頻率解析度 = sample_rate/N。unison 弦 detune 1–2 cents
在 C4 是 **~0.3 Hz** 的頻差，要 3 秒以上的窗才分得開——但訊號在衰減，
長窗會把時變包絡糊掉。ESPRIT 是參數化方法，假設「訊號 = K 個複指數之和」，
直接解出頻率/衰減率，短窗（幾百 ms）就能分開 0.1 Hz 級的頻差。

**流程**：訊號 → Hankel matrix → SVD 取訊號子空間 → 利用時移不變性
（rotational invariance）解特徵值 → 每個特徵值 = 一個複指數的頻率 + 衰減率。
**衰減率是副產物**——理論上可以直接輸出每個成分的 T60，比包絡回歸更優雅。

**在本專案的定位**：Phase 2 診斷工具，不是校準必需品。用途：
- 驗證 unison detune / two-polarization 的雙衰減假設（Weinreich 1977 的拍頻預測）。
- 偵測 longitudinal phantom partials（不在泛音列上的成分，v2 Phase 4C 的驗證）。

**文獻**：Roy & Kailath 1989（原始）；Badeau, David & Richard 2006
（audio 訊號的實務版本，含 model order 選擇）。Rust 端用 `nalgebra` 的 SVD 即可。

## 3. 雙段衰減的物理備忘（Weinreich 1977）

為什麼鋼琴單音有 prompt sound（快衰減）+ aftersound（慢衰減）：
1. **Unison 耦合**：2–3 根弦同相振動時 bridge 阻抗負載大 → 快衰減；
   拍到反相後 bridge 上的力抵消 → 慢衰減。detune 控制轉換速度。
2. **雙偏振**：垂直偏振（對 bridge 傳能量效率高 → 快）→
   慢慢轉移到水平偏振（效率低 → 慢）。

**量測含義**：knee 位置 ≈ 拍頻半週期的量級 → knee 直接反映 detune；
knee 前後斜率比反映耦合強度。這就是校準 loss 裡 w_k 項的物理依據。
目前模型只有 unison 耦合沒有雙偏振——若校準後 aftersound 斜率
怎麼都 fit 不上，雙偏振是第一個該補的結構。

## 4. Salamander Grand Piano 資料集備忘

- Yamaha C5 演奏會平台鋼琴，48kHz/24bit，**16 個 velocity layers**，
  每 3 個半音採一個音（其餘 pitch-shift——**注意：只用原生採樣音做參考**，
  被 shift 過的音 inharmonicity 是錯的）。
- 另含 release samples、string resonance samples、pedal down samples——
  pedal 系列日後可當 sympathetic 88 弦（v2 Phase 4B）的驗證參考。
- 授權 CC-BY-3.0，引用註明即可。
- 已知限制：單一琴、單一麥克風位、輕微房間聲。**T60 高估風險**見
  partial-tracking 設計文件 §9。長期可加第二參考源（如 MAESTRO 的
  Disklavier 錄音）做抽查，防過擬合單一錄音。

## 5. Loss 設計的坑（彙整）

| 坑 | 說明 | 對策 |
|----|------|------|
| Spectral loss 音高盲 | STFT bin 內的頻率偏移幾乎不動 loss（Turian & Henry 2020） | partial 頻率項（cents）必須獨立存在 |
| normalize 吃掉音量資訊 | `render_note` peak-normalize → hammer 力度 fit 不到絕對量 | `render_note_raw` + gain 參數顯式吸收 |
| DTW 對單音有害 | 會把 attack transient 對歪去換頻譜相似 | 單音校準用 onset 對齊，不用 DTW |
| 感知 metric 當唯一 loss | Zimtohrli 貴 + 對「哪裡錯」無資訊 | 只在精修階段開，權重佔比 < 50% |
| 追噪音 | 模型隨機源讓同一參數兩次 eval loss 不同 | 固定 seed；或同參數平均 2 次 |

## 6. DDSP / 可微分路線地圖（何時升級）

**現在不做的理由**：CMA-ES + partial loss 已能吃下 11–30 維的校準。
可微分化的成本（PyTorch/JAX 重寫、BPTT through 44100×8 步回饋迴圈）
只在參數量爆炸時才划算。

**第一個值得可微分化的目標：響板**。
- 響板在信號流上是「弦輸出 → 線性濾波器」——**線性時不變**，天生可微分。
- 做法：把 soundboard 表示成可微分 modal bank（每 mode 頻率/Q/gain 是參數，
  50–100 modes = 150–300 維——這就超出 CMA-ES 舒適區、進入梯度法領域），
  用 Salamander 多個音的殘差頻譜（實際錄音 ÷ 弦模型輸出）當目標，
  multi-scale spectral loss + Adam 直接 fit。
- 產出 modal 參數表塞回 Rust `ModalBank`——**訓練用 Python，推理還是純 Rust**，
  `tools/ddsp-trainer/` 的定位正是這個。
- 這會直接取代 v2 Phase 4A「手抄 50 modes 文獻值」的做法，且更準
  （fit 的是這台琴的實際響板+房間，不是 Wogram 的另一台琴）。

**參考**：Engel et al. 2020 (DDSP, ICLR)；Renault, Mignot & Roebel 2023
(DDSP-Piano, JAES)——後者的 soundboard 處理跟上面的做法幾乎同構。

**明確不走的路**：end-to-end neural audio（NSynth 類）——不可解釋、
不可即時、且使用者明確要物理模型路線。

## 7. 方向優先級總圖

```
[P0] Partial tracking 模組          ← 一切的地基（診斷 + loss）
  ↓
[P0] CMA-ES 校準迴圈（C0→C4）       ← 分水嶺；現有結構的潛力全部榨出
  ↓
[P1] 校準後診斷 → 結構補強          ← 這時才知道 v2 Phase 4A-4E 哪些真的需要
  │     （partial 診斷會直接指出：響板? 雙偏振? longitudinal?）
  ↓
[P2] DDSP 響板 fit（150+ 維時）     ← 取代手抄 modal 表
[P2] ESPRIT 診斷工具                ← unison/phantom partial 驗證
[P3] 第二參考源抗過擬合              ← MAESTRO 等
```

**核心原則**：先榨乾現有結構（校準），再加結構（物理），最後才上梯度法（DDSP）。
每一步的「該不該做下一步」由 partial-level 診斷數據決定，不靠感覺。
