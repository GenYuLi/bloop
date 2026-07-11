# Realism 學習地圖(Pull-Based)

> 日期:2026-07-11
> 狀態:Reference — 配套 `2026-07-11-realism-master-plan.md`(下稱 MP)
> 使用原則:**這不是先修課程。** 每一條的格式是「你在做任務 X、需要概念 Y」→
> 打開資源 Z 的那幾節。開工不需要讀完任何東西;卡住了才回來查。
> 唯一例外是 §2 的 codebase 導讀——你沒寫過 waveguide,但 repo 裡已經有一份
> 能跑的實作,**讀自己專案的 code 永遠比讀論文快**。

## 1. 第一層索引:你自己的 Phase 0 筆記

`research/notes/` 已經有 10 份筆記,是當初從論文萃取的。查任何東西**先看這裡**,
不夠再往 §4 的外部資源走:

| 筆記 | 涵蓋 | 對應 Phase |
|------|------|------------|
| `01_hammer_physics.md` | Hammer ODE、Hertzian contact、Stulov | C0 參數範圍、P1-Stulov |
| `02_coupled_strings.md` | Unison 耦合、bridge junction、雙段衰減 | C0.2 耦合驗證、P1 |
| `03_stiff_string_waveguide.md` | 剛性弦、dispersion、inharmonicity B | M1.2、§2 導讀配套 |
| `04_soundboard_body.md` | 響板 modal 模型 | P1-響板、P2-DDSP |
| `05_open_source_survey.md` | 開源實作地圖(GPL 汙染邊界) | 隨時 |
| `06_audio_metrics.md` | LSD/MFCC/DTW/量測 pipeline | M1.6、C0.4 |
| `07_string_parameters.md` | 弦物理參數表出處 | C0.3 參數範圍 |
| `08_rust_ecosystem.md` | DSP/數值 crate 生態 | C0.5(cmaes)、P2(nalgebra) |
| `09_modal_extraction_tools.md` | Modal 參數萃取工具 | P2 |
| `10_phase0_summary.md` | 總覽 | 迷路時 |

## 2. Codebase 導讀:用讀 code 學 waveguide(建議在 M0 之前或並行,約 2–3 小時)

你要寫的 M/C 階段是**量測與最佳化**,不直接碰 waveguide;但校準的每個參數
都對應 waveguide 裡的一個物理機制,不懂訊號流就不懂參數在調什麼。
讀法:由內往外,每站帶一個**預測問題**——先寫下你的答案再跑 code 驗證
(可以直接寫個小 `#[test]` 或 example 驗證,這比讀十遍更有效)。

### 站 1:`phys-core/src/delay_line.rs` — waveguide 的本體
一根理想弦的振動 = 兩道反向行進波(d'Alembert 解),數位化就是兩條 delay line。
「弦長」就是 delay 長度:44100Hz 取樣下,261.6Hz(C4)的弦 ≈ 168.6 samples。

**預測 2-1**:delay 長度不是整數(168.6)怎麼辦?看 code 裡怎麼處理小數部分,
以及如果只做四捨五入,音準會差幾 cents?

### 站 2:`phys-core/src/biquad.rs` + `allpass.rs` — 損耗與色散
- Biquad(loss filter):真實弦每反射一次都損失能量,且**高頻損失更多**
  → 這就是 `b1_damping`(頻率無關)與 `b2_damping`(頻率相依)最後的去處,
  也是校準表裡「高次泛音 T60 太長/太短 → 調 b2」的物理來源。
- Allpass(dispersion):鋼琴弦有剛性,高頻波速較快 → 泛音頻率 f_n = n·f0·√(1+B·n²)
  往上偏 → allpass 相位延遲隨頻率變化來模擬。這就是 inharmonicity B 的實作。

**預測 2-2**:把 loss filter 完全拿掉(增益=1),音會怎樣?把 allpass 拿掉,
鋼琴會聽起來像什麼樂器?(提示:B→0 的弦是完美諧波。)

### 站 3:`phys-piano/src/string_model.rs` — 組裝成一根鋼琴弦
看 `StringParams` 每個欄位如何流進 delay/allpass/biquad。這是 C0.3 參數向量
9 維裡 3 維(B, b1, b2)的家。

**預測 2-3**:`b_coefficient` 改成 2 倍,第 10 泛音的頻率偏移(cents)變多少?
先用 f_n 公式手算,再用 M1.2 做好的量測器驗證——這也是 M1.2 的天然驗收測試。

### 站 4:`phys-piano/src/hammer.rs` — 非線性激發
Hammer 是 per-sample ODE:Hertzian 接觸力 F = K·x^p,毛氈越壓越硬(p>1)。
力度大 → 接觸時間短 → 高頻多,這是 pp/ff 音色差異的物理來源,
也是校準表裡「attack 頻譜 → hammer 參數」映射的依據。

**預測 2-4**:velocity 從 30 → 120,接觸時間大概怎麼變?這會在 M1.4 的
attack bands 上呈現什麼形狀差異?(做完 M1 可直接驗證。)

### 站 5:`phys-piano/src/coupled_strings.rs` — 雙段衰減的來源(帶著警訊讀)
2–3 根 unison 弦 detune 1–2 cents,經 bridge 耦合:同相振動 → 快衰減(prompt),
拍到反相 → 慢衰減(aftersound)。knee 位置 ≈ 拍頻半週期。
**讀的時候直接驗證 MP §2.3 的警訊**:`let _ = coupling`(line ~221)——
scattering 係數算了沒用,弦間能量交換是否真的發生?這是 C0.2 的任務。

**預測 2-5**:detune 從 1.0 → 2.0 cents,knee 應該往前還是往後移?移多少倍?
(Weinreich 的拍頻論證可以純心算;然後跑 render + M0 擬合驗證。)

### 站 6:`phys-piano/src/soundboard.rs` + `phys-core/src/modal.rs` — 共鳴體
Modal synthesis:響板 = 一組阻尼諧振器(每個 mode = 頻率/Q/增益)。
目前只有 12 modes(真實響板低頻密度就不止此數)——P1/P2 的主戰場。

**預測 2-6**:modes 太少會在頻譜上呈現什麼?(提示:兩個 mode 之間的頻率
會發生什麼事;這正是 P2 用 DDSP fit 殘差頻譜想解決的。)

## 3. 按 Phase 的查閱索引

### §3-M0(decay_fit:回歸與模型選擇)

| 卡點 | 查什麼 |
|------|--------|
| 線性回歸手寫最小平方 | 任何統計教材;閉式解兩行公式,不需要外部 crate |
| BIC 是什麼、怎麼算 | BIC = k·ln(n) − 2·ln(L̂);高斯殘差下 −2 ln L̂ ≈ n·ln(RSS/n)。查 Wikipedia "Bayesian information criterion" 的 Gaussian special case 一節就夠 |
| 為什麼雙段擬合會把噪音看成 knee | 自由度多的模型永遠殘差更小 → 需要複雜度懲罰,這就是 BIC 的存在理由 |
| dB 與線性振幅、T60 定義 | T60 = 衰減 60dB 所需秒數 = 60/\|slope(dB/s)\|;混響領域的標準量 |

### §3-M1(partials:訊號分析)

| 卡點 | 查什麼 |
|------|--------|
| STFT peak 的頻率精度不夠 | Quadratic (parabolic) interpolation:JOS《Spectral Audio Signal Processing》"Quadratic Interpolation of Spectral Peaks" 一節(線上免費,見 §4) |
| Inharmonicity 公式與量測 | 先讀自己的 `03_stiff_string_waveguide.md`;不夠再 Galembo & Askenfelt 1999(§4) |
| Heterodyne 解調原理 | 概念 = 把目標頻率「搬到 DC」再低通:乘 e^(−j2πft) 是頻譜平移(卷積定理的對偶)。查 JOS PASP 或任何 DSP 教材 "complex demodulation";SMS(Serra & Smith 1990)是它在音樂訊號的經典應用 |
| Butterworth 設計 + 零相位濾波 | 雙向濾波(forward-backward,即 filtfilt)= 相位抵消;離線分析專用,hot path 不可用。`phys-core/biquad.rs` 已有 biquad,串 2 個二階 = 4 階 |
| 1/3-octave bands 定義 | 中心頻率 f_c × 2^(±1/6) 為帶邊;標準 ISO 頻率表查 Wikipedia 即可 |
| 窗函數選擇(為什麼 Hann) | JOS《Spectral Audio》窗函數章;attack 分析 50ms 短窗 → 主瓣寬 vs 洩漏的取捨 |

### §3-C(校準:最佳化)

| 卡點 | 查什麼 |
|------|--------|
| CMA-ES 原理與超參數 | **Hansen 2016 tutorial(arXiv:1604.00772)只讀 practical hints 章節**;演算法內部推導可跳過,你是使用者不是研究者 |
| λ、σ₀、restart 怎麼選 | 同上 practical hints;MP C0.5 已給定起始值(λ=10, σ₀=0.25, BIPOP) |
| 參數為什麼要 log 尺度 | 跨數量級的參數(K:1e8–1e11)在線性空間搜尋等於只搜最大的量級;log 映射讓每個數量級等權 |
| Loss 各項為什麼要歸一化 | CMA-ES 只看排名,但**各項相加前**的量級決定誰主導梯度方向;/10、/6 的除數就是粗略等化(calib 設計 §5.1) |
| Spectral loss 的音高盲點 | Turian & Henry 2020 "I'm sorry for your loss"(§4)——為什麼 w_f 的 partial 頻率項必須獨立存在 |
| 參數退化/可辨識性 | 概念:兩參數的效果在 loss 上互相抵消 → 無窮多組解。C1 的回收測試就是實務檢測法;關鍵詞 "parameter identifiability" |

### §3-P1(結構補強:鋼琴物理)

| 卡點 | 查什麼 |
|------|--------|
| 雙段衰減、拍頻、knee 物理 | 先讀 tech-notes §3 與自己的 `02_coupled_strings.md`;要引數值再開 Weinreich 1977(§4) |
| Hammer 遲滯(felt 記憶效應) | Stulov 1995;自己的 `01_hammer_physics.md` 先 |
| Hammer-string 數值方法 | Chaigne & Askenfelt 1994(現有 `hammer.rs` 的參數就出自它的 Table I) |
| 商用級 modal 鋼琴長什麼樣 | **Bank, Zambon & Fontana 2010(IEEE TASLP)——與 bloop-phys 架構最接近的完整揭露,P1 開工前值得整篇讀**(這是唯一一篇建議完整讀的) |
| 響板物理 | Fletcher & Rossing 鋼琴章;自己的 `04_soundboard_body.md` 先 |
| Waveguide 理論總索引 | JOS《Physical Audio Signal Processing》(§4)——當字典查,不通讀 |

### §3-P2(DDSP / ESPRIT)

| 卡點 | 查什麼 |
|------|--------|
| DDSP 是什麼 | Engel et al. 2020(ICLR);概念:可微分 DSP 模組(oscillator/filter)+ 神經網路出參數 + spectral loss 反傳 |
| 鋼琴版 DDSP 怎麼做響板 | Renault, Mignot & Roebel 2023(JAES)——soundboard 處理與 tech-notes §6 的計畫幾乎同構 |
| ESPRIT 原理 | tech-notes §2 已是入門摘要;實作時開 Badeau, David & Richard 2006(audio 實務版,含 model order 選擇);原始論文 Roy & Kailath 1989 通常不用碰 |
| Multi-scale spectral loss | DDSP 論文 §4;概念:多個 FFT size 的 STFT 差取和,兼顧時間/頻率解析度 |

## 4. 外部資源清單(附「何時打開」)

| 資源 | 何時打開 | 取得 |
|------|----------|------|
| Julius O. Smith,*Physical Audio Signal Processing*(PASP) | waveguide/loss/dispersion 任何細節;當字典 | 免費線上:ccrma.stanford.edu/~jos/pasp/ |
| Julius O. Smith,*Spectral Audio Signal Processing* | M1 的 STFT/窗/peak interpolation | 免費線上:ccrma.stanford.edu/~jos/sasp/ |
| Hansen 2016,CMA-ES tutorial | C0.5 接線前讀 practical hints | arXiv:1604.00772 |
| Galembo & Askenfelt 1999(inharmonicity 量測) | M1.2 卡在 B 擬合細節時 | 期刊論文,搜標題 |
| Weinreich 1977,"Coupled piano strings"(JASA) | C0.2/P1 需要拍頻與雙衰減的定量預測時 | 期刊論文 |
| Chaigne & Askenfelt 1994(hammer-string,兩篇) | P1-Stulov 或 hammer 參數範圍存疑時 | 期刊論文 |
| Stulov 1995(hammer felt 遲滯) | P1 決定加 α/β 時 | 期刊論文 |
| **Bank, Zambon & Fontana 2010**(IEEE TASLP) | **P1 開工前整篇讀**(唯一一篇) | 搜 "A Modal-Based Real-Time Piano Synthesizer" |
| Turian & Henry 2020,"I'm sorry for your loss" | 設計/調整 loss 權重時 | arXiv:2012.04572 |
| Serra & Smith 1990(SMS) | M1 heterodyne 想看框架全貌時(選讀) | 搜 "Spectral Modeling Synthesis" |
| Badeau, David & Richard 2006 | P2 ESPRIT 實作時 | 期刊論文 |
| Engel et al. 2020(DDSP, ICLR) | P2 前 | arXiv:2001.04643 |
| Renault et al. 2023(DDSP-Piano, JAES) | P2 前 | 搜標題,作者有公開版 |
| Fletcher & Rossing,*The Physics of Musical Instruments* | 任何「這物理現象是什麼」;只查鋼琴章 | 書(圖書館/電子版) |
| Salamander Grand Piano V3 | M2.1 | 搜 "Salamander Grand Piano",CC-BY-3.0 |
| Bilbao,*Numerical Sound Synthesis* | **不用開**——只有走 FDTD 才需要,現階段明確跳過 | — |

## 5. Feynman Checkpoint 題庫

每 Phase 結束,Withers 對 Claude 口頭(或文字)回答,講不清就回去補:

- **M0**:BIC 憑什麼判單段/雙段?knee 為何 grid search 而非連續最佳化?
- **M1**:heterodyne 的時間解析度為什麼贏 STFT?LP 截止的頻寬約束怎麼推?
  A0 與 C7 的第 3 泛音誰的 cents_dev 大(答案 + 理由)?
- **C0**:f0 為何不進參數向量?CMA-ES 只看排名帶來什麼不變性?
  log 尺度參數不做 log 會發生什麼?
- **C1**:「回收不了但 loss 低」= 什麼?它對 C3 的曲線外插是什麼威脅?
- **C2**:粗校為何禁用感知 metric?兩段式(σ 縮小)在最佳化上的意義?
- **P1(若做)**:用拍頻論證推 knee 位置與 detune 的關係;雙偏振和 unison
  耦合造成的雙衰減,在量測上怎麼區分?
