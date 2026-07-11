# 邁向 Pianoteq 等級真實感的策略

> 日期：2026-07-06
> 狀態：Draft（策略方向，非執行計畫）
> 來源：Claude Fable 5 建議
> 前置：Phase 4A-4E（PhysPiano V2，見 `2026-03-17-phys-piano-v2.md`）

## 1. 背景

目前調音方式是聽感試誤，沒有系統性分析方法，效率低且不易收斂。
目標不是 Yamaha 式錄音採樣微調，而是 Pianoteq 9 等級的物理模型音色。

## 2. 核心結論

Pianoteq 級真實感的關鍵不是更深的物理知識，而是**自動化參數校準迴圈**。
Pianoteq 的物理結構給出正確的參數空間（讓 pp/ff、踏板、力度變化自然湧現），
但具體數值（每根弦損耗、每個 mode 的 Q、hammer 剛性曲線）是用最佳化器對真實錄音
fit 出來的，不是查論文查出來的。Modartt 創辦人 Philippe Guillaume 本身是
最佳化/數值分析背景，這不是巧合。

`phys-measure` 已經有 LSD + MFCC + DTW，等同 loss function
（**勘誤 2026-07-11**：Zimtohrli 尚未實作，原文誤植；見 master plan §2.2 與 Phase Z）。
缺的只是外面那圈迴圈：**render → 量測距離 → 最佳化器調參 → 重來**。
目前手動調參是在做本該由最佳化器做的事，這是「無從下手」的根因。

## 3. 建議學習路徑（按投資報酬率排序）

### 3.1 參數估計 / 最佳化（最缺、報酬最高）

Gradient-free 最佳化，如 CMA-ES、Nelder-Mead。Rust 模型不可微分沒關係，
CMA-ES 可以直接包在外面跑（Rust `cmaes` crate）。單音 20–40 個參數規模完全可行。
這比再學更深物理更重要——現有模型結構已涵蓋 `2026-03-17-phys-piano-v2.md`
差距表裡大部分項目。

### 3.2 訊號分析：Partial tracking（解決「無從下手」的關鍵）

Zimtohrli 給距離數字但不說「該改哪裡」。需要逐 partial 分解：對真實錄音和合成音
各自抽出每個泛音的頻率軌跡、振幅包絡、衰減率 T60，讓誤差直接映射到物理參數：

- 第 7 泛音衰減快 2 倍 → 改 loss filter
- 泛音頻率偏移不對 → 改 inharmonicity B
- 雙段衰減轉折點不對 → 改弦耦合

要學：sinusoidal modeling (SMS)、ESPRIT 高解析度譜估計
（unison 弦雙衰減的頻率成分太接近，FFT 分不開，ESPRIT 可以）。

### 3.3 音樂聲學（針對性查閱，不用系統性啃）

- Julius O. Smith, *Physical Audio Signal Processing*（免費線上書，waveguide 聖經）
- Fletcher & Rossing, *The Physics of Musical Instruments*（鋼琴章節）
- Weinreich 1977（coupled strings 雙段衰減）
- Chaigne & Askenfelt 1994（hammer-string）
- **Bank, Zambon & Fontana 2010, "A Modal-Based Real-Time Piano Synthesizer"
  (IEEE TASLP)** — 商用級 modal 鋼琴（Viscount Physis）完整揭露，架構與
  bloop-phys 最接近，必讀
- Bilbao, *Numerical Sound Synthesis* 只有走 FDTD 才需要，現階段可跳過

## 4. 特徵空間 / DDSP 路線

對應概念是 **DDSP**（Engel et al., ICLR 2020, Google Magenta），已有鋼琴版：
**DDSP-Piano**（Renault, Mignot & Roebel, JAES 2023）——可微分鋼琴合成器，
用 multi-scale spectral loss 對錄音做梯度下降訓練。`bloop-phys/tools/ddsp-trainer/`
目錄顯示這條線早有規劃。

兩種難度不同的用法：

- **特徵空間當 loss、gradient-free 最佳化模型參數**（建議先做）：不需要模型
  可微分，Rust 模型原封不動，外面用 CMA-ES，loss 用「partial-level 誤差 +
  Zimtohrli」加權組合。
- **完全可微分模型**（進階）：waveguide per-sample 回饋迴圈 + hammer ODE 做
  BPTT 很痛苦，**modal 表示法對梯度友善得多**。若走這條，適合先拿
  soundboard/body 開刀——用可微分 modal bank 從 Salamander 錄音直接學響板
  響應，取代手抄 Wogram 數據。

**注意坑**：純 spectral loss 對音高誤差不敏感（Turian & Henry, "I'm sorry for
your loss"），loss 必須混 partial-level 頻率項，不能只靠 STFT/Zimtohrli。

## 5. 建議的具體下一步

1. `phys-measure` 加 partial tracking 模組：輸入 WAV → 輸出每個 partial 的
   (頻率, 初始振幅, T60, 雙段衰減轉折點)。對 Salamander 每個音跑一次存成
   JSON 作為「目標特徵表」。
2. 建 per-note 校準迴圈：CMA-ES 調 PhysPiano 每音參數（hammer 剛性、
   loss filter、B、耦合係數…），loss = partial 誤差 + Zimtohrli。先拿
   低/中/高音域各一音驗證流程，再掃 88 鍵。
3. 校準收斂後若仍聽得出差距，那才是真正的結構問題（如響板 mode 數不夠），
   且 partial-level 診斷會直接指出差在哪個頻段、哪種行為，不用再靠感覺猜。
