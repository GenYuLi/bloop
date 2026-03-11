# 05 — 開源物理建模鋼琴實作架構調查

> 調查日期：2026-03-07
> 目的：分析現有開源/公開物理建模鋼琴實作的架構設計，為 bloop-phys 鋼琴模型提供設計參考

---

## 目錄

1. [STK — Synthesis ToolKit (Commuted Piano)](#1-stk--synthesis-toolkit-commuted-piano)
2. [Qiano / FigBug Piano (Clayton Otey DWGS)](#2-qiano--figbug-piano-clayton-otey-dwgs)
3. [Pianoteq (Modartt — 商業產品，僅公開資訊)](#3-pianoteq-modartt--商業產品僅公開資訊)
4. [Modal-Based Real-Time Piano (Bank & Zambon)](#4-modal-based-real-time-piano-bank--zambon)
5. [Faust pm.lib (物理建模函式庫)](#5-faust-pmlib-物理建模函式庫)
6. [Resonarium (Waveguide + Modal 統一架構)](#6-resonarium-waveguide--modal-統一架構)
7. [綜合比較表](#7-綜合比較表)
8. [bloop-phys 設計啟示](#8-bloop-phys-設計啟示)
9. [授權合規備註](#9-授權合規備註)
10. [參考文獻與連結](#10-參考文獻與連結)

---

## 1. STK — Synthesis ToolKit (Commuted Piano)

**來源**：[github.com/thestk/stk](https://github.com/thestk/stk) + [radarsat1/stk-piano](https://github.com/radarsat1/stk-piano)
**授權**：MIT (可自由使用、學習、引用)
**作者**：Perry Cook (Princeton) & Gary Scavone (McGill)；stk-piano 版由 Stephen Sinclair (McGill, 2006) 從 SynthBuilder patch 轉為 C++

### 1.1 核心理念：交換合成 (Commuted Synthesis)

交換合成的關鍵洞察：在固定力度下，鋼琴模型是線性時不變 (LTI) 系統。根據 LTI 系統的交換律 (commutativity)，音板＋琴箱濾波器可以與琴弦和琴槌濾波器組交換位置。這意味著：

- **原本**需要用上千個極點/零點的數位濾波器模擬音板
- **交換後**只需將音板的脈衝響應 (impulse response) 存成查詢表，直接當成激發信號使用

這大幅降低了計算成本，是 1990 年代的重要突破。

### 1.2 信號流程

```
┌─────────────────────────────────────────────────────────────┐
│                    STK Commuted Piano                        │
│                                                              │
│  [NoteOn] ──→ 查詢音板脈衝響應表 (Soundboard IR Table)       │
│                    │                                         │
│                    ▼                                         │
│          ┌─── Dry Tap 振幅包絡 ───┐                         │
│          │   (噪聲衰減控制)        │                         │
│          ▼                         ▼                         │
│   [噪聲脈衝] ──→ Hammer Filter ×4 (級聯BiQuad)             │
│          │        (力度相依係數)                              │
│          │                                                   │
│          ▼                                                   │
│   ┌─── DC Blocking Filter ───┐                              │
│   │                           │                              │
│   ▼                           ▼                              │
│  ┌──────────────────────────────────┐                        │
│  │   Coupled Strings (雙延遲線)     │                        │
│  │                                  │                        │
│  │  DelayLine_1 ──→ Stiffness AP ×3 │                       │
│  │       ↑               │          │                        │
│  │       │     Coupling Filter      │                        │
│  │       │               │          │                        │
│  │  DelayLine_2 ──→ Stiffness AP ×3 │                       │
│  └──────────────────────────────────┘                        │
│          │                                                   │
│          ▼                                                   │
│   Strike Position Comb Filter (BiQuad)                       │
│          │                                                   │
│          ▼                                                   │
│       [Output]                                               │
│                                                              │
│  ※ 高音 (>E7): 改用 BiQuad 共振器組取代延遲線               │
└─────────────────────────────────────────────────────────────┘
```

### 1.3 模組分解

| 類別 | 描述 |
|------|------|
| `Piano` | 主樂器類，組合音板與琴弦 |
| `PianoCoupledStrings` | 雙延遲線 + 耦合濾波器 + 每弦 3 個全通濾波器 (剛性) |
| `PianoSoundboard` | 音板脈衝響應表 + 4 個琴槌濾波器 + Dry Tap 包絡 |
| `PianoCoefficients` | 88 鍵的預計算參數查詢表 (LookupTable) |

### 1.4 關鍵設計決策

1. **查詢表驅動**：幾乎所有物理參數（剛性、琴槌濾波器係數、擊弦位置）都用查詢表按 MIDI 音符索引，非即時計算
2. **琴槌=濾波器組**：非 ODE 模擬，而是 4 個級聯 BiQuad 濾波器，係數隨力度變化
3. **耦合弦**：兩條延遲線共享一個耦合濾波器 (模擬橋接耦合)
4. **高音切換**：MIDI 88 (E7) 以上改用 BiQuad 共振器，因為延遲線在高頻太短
5. **不模擬踏板**：踏板濾波器未實作

### 1.5 參數範圍

- 剛性係數 (stiffness)：按鍵查表，乘以「stiffness factor」
- 琴槌濾波器：4 組 BiQuad，係數隨力度查表
- 擊弦位置：每鍵一個靜態 BiQuad 係數
- 調諧：使用全通濾波器 (DelayA) 實現分數延遲

### 1.6 對 bloop-phys 的啟示

- **優點**：極低計算成本，MIT 授權可自由參考
- **缺點**：交換合成犧牲了物理準確性——琴槌非線性被簡化為力度切換的靜態濾波器，無法模擬連續的力度變化
- **可借鑑**：高音切換策略（延遲線→共振器）、查詢表參數管理

---

## 2. Qiano / FigBug Piano (Clayton Otey DWGS)

**來源**：[github.com/claytonotey/qiano](https://github.com/claytonotey/qiano)
**授權**：GPL-2.0 (僅可學習架構，不可複製程式碼)
**作者**：Clayton Otey (Stanford Applied Physics PhD)
**備註**：FigBug/Piano 是 qiano 的 fork，SocaLabs Piano 是其商業版本；SuperCollider 中以 `OteyPiano` / `OteyPianoStrings` 整合

### 2.1 核心理念：DWGS (Digital Waveguide Stiff String)

與 STK 的交換合成不同，Qiano 直接模擬物理交互作用：
- 琴槌使用 ODE 模型（支援 Stulov 和 Banks 兩種琴槌模型）
- 琴弦使用帶色散的數位波導 (DWGS)
- 琴槌-琴弦耦合是雙向的

### 2.2 信號流程

```
┌─────────────────────────────────────────────────────────────┐
│                    Qiano / Otey Piano                        │
│                                                              │
│  [NoteOn + velocity] ──→ Hammer Model (ODE)                 │
│                              │                               │
│                     ┌────────┴────────┐                      │
│                     │  Hammer-String  │                      │
│                     │  Interaction    │                      │
│                     │  (雙向耦合)     │                      │
│                     └────────┬────────┘                      │
│                              │                               │
│                              ▼                               │
│           ┌─────────────────────────────────┐                │
│           │  DWGS (Digital Waveguide        │                │
│           │        Stiff String)            │                │
│           │                                 │                │
│           │  ┌→ DelayLine_upper ──────→┐    │                │
│           │  │                         │    │                │
│           │  │  Dispersion AllPass     │    │                │
│           │  │  (色散全通濾波器)       │    │                │
│           │  │                         │    │                │
│           │  │  Loss Filter (IIR)      │    │                │
│           │  │  (頻率相依損耗)         │    │                │
│           │  │                         │    │                │
│           │  └← DelayLine_lower ←─────┘    │                │
│           └────────────┬────────────────┘    │                │
│                        │                                     │
│                        ▼                                     │
│              Bridge Impedance (Zb)                           │
│                        │                                     │
│                        ▼                                     │
│              Soundboard Model                                │
│                        │                                     │
│                        ▼                                     │
│                    [Output]                                   │
└─────────────────────────────────────────────────────────────┘
```

### 2.3 模組分解

| 模組 | 描述 |
|------|------|
| `Piano` | 主控制器，管理 88 鍵的發聲 |
| `DWGS` (dwgs) | 數位波導剛性弦模型：雙延遲線 + 色散全通 + 損耗濾波器 |
| `Hammer` | 琴槌 ODE 模型 (Stulov / Banks 可選) |
| `SBModel` | 音板模型 |
| `Thiran` | Thiran 全通插值器 (分數延遲) |

### 2.4 關鍵設計決策

1. **真正的琴槌 ODE**：模擬琴槌質量、剛性 (K)、遲滯 (p)、阿爾法 (alpha) 的非線性碰撞
2. **頻率相依損耗**：1 階 IIR 損耗濾波器串聯在色散全通之後，近似模態衰減率差異
3. **橋接阻抗 (Zb)**：明確模擬弦端的特性阻抗
4. **雙琴槌模型**：Stulov (毛氈遲滯) vs Banks (簡化指數) 可切換
5. **無縱向模態**：作者明確指出忽略縱向振動（速度是橫向的 20 倍，效果較小）

### 2.5 OteyPiano 參數

來自 SuperCollider 封裝，展示完整物理參數集：

| 參數 | 預設值 | 物理意義 |
|------|--------|---------|
| `freq` | 440 | 基頻 Hz |
| `vel` | 1 | 力度 (0-1) |
| `rho` | — | 弦密度 |
| `e` | — | 楊氏模量 |
| `zb` | — | 橋接阻抗 |
| `zh` | — | 琴槌阻抗 |
| `mh` | — | 琴槌質量 |
| `k` | 0.2 | 琴槌剛性 |
| `alpha` | 1 | 琴槌非線性指數 |
| `p` | 1 | 遲滯參數 |
| `hpos` | — | 擊弦位置 |
| `loss` | — | 損耗因子 |
| `detune` | 0.0003 | 失調量 |
| `hammer_type` | — | Stulov=0, Banks=1 |

### 2.6 對 bloop-phys 的啟示

- **優點**：完整的物理建模鏈，直接建模琴槌 ODE 和弦-板耦合
- **缺點**：GPL-2 授權，不可直接使用任何程式碼；CPU 密集
- **可借鑑的架構模式**：
  - Hammer ←→ DWGS 的雙向耦合設計模式
  - 損耗濾波器 (IIR) 串聯色散濾波器的方式
  - 將琴槌模型抽象為可互換的策略 (Stulov/Banks)
  - 橋接阻抗作為弦→音板的介面

---

## 3. Pianoteq (Modartt — 商業產品，僅公開資訊)

**來源**：[modartt.com/pianoteq](https://www.modartt.com/pianoteq)
**授權**：商業軟體 (閉源)
**專利**：US 7,915,515 B2 — "Device for producing signals representative of sounds of a keyboard and stringed instrument"
**關鍵研究者**：Philippe Guillaume (INSA Toulouse), Juliette Chabassier (INRIA)

### 3.1 核心理念：有限元素 → 模態預計算 → 即時插值

Pianoteq 的獨特之處在於其**兩階段架構**：

**第一階段 (離線預合成)**：
1. 建立鋼琴的詳細有限元素模型 (FEM)
2. 包含音板 (Reissner-Mindlin 厚板模型)、弦、琴槌
3. 執行多次模擬，變換物理參數（弦長、音板阻抗等）
4. 萃取模態參數 (模態頻率、衰減率、模態形狀)
5. 結果儲存為「音色係數」查詢表

**第二階段 (即時合成)**：
1. 使用者調整物理參數時，在預計算值之間插值
2. 弦振動用模態合成（衰減正弦信號之和）
3. 琴槌-弦交互用非線性信號模型（減法合成方式）
4. 音板用預計算的模態參數

### 3.2 信號流程 (根據公開資訊推測)

```
┌────────────────────────────────────────────────────────────┐
│                      Pianoteq                               │
│                                                             │
│  ┌─────────────────────────────────┐                        │
│  │   離線預合成 (Presynthesis)      │                        │
│  │                                 │                        │
│  │  FEM 模型 ──→ 模態萃取 ──→ 係數表│                        │
│  │  (音板+弦+琴槌)                 │                        │
│  └───────────────┬─────────────────┘                        │
│                  │ 參數插值                                  │
│                  ▼                                           │
│  [NoteOn] ──→ Hammer-String                                 │
│                Interaction                                   │
│                (非線性模型)                                   │
│                  │                                           │
│         ┌────────┴────────┐                                  │
│         ▼                 ▼                                  │
│  ┌─────────────┐  ┌──────────────┐                          │
│  │ 橫向模態合成 │  │ 縱向模態合成  │                          │
│  │ (衰減正弦和) │  │ (phantom      │                          │
│  │             │  │  partials)   │                          │
│  └──────┬──────┘  └──────┬───────┘                          │
│         │                │                                   │
│         ▼                ▼                                   │
│   ┌─────────────────────────┐                                │
│   │    Bridge Coupling      │                                │
│   │  (弦間耦合 / 共振弦)    │                                │
│   └────────────┬────────────┘                                │
│                │                                             │
│                ▼                                             │
│         Soundboard Modal                                     │
│         Filter (模態濾波)                                     │
│                │                                             │
│                ▼                                             │
│     Spatial Radiation                                        │
│     (立體聲空間化)                                            │
│                │                                             │
│                ▼                                             │
│            [Output]                                          │
└────────────────────────────────────────────────────────────┘
```

### 3.3 專利關鍵主張 (US 7,915,515 B2)

根據專利公開內容：
1. 共振器使用數位波導建模
2. 激發源使用非線性信號模型（對應琴槌-弦交互作用），採減法合成方式
3. 音板用線性濾波器組，從真實鋼琴測量值識別
4. 突破：不需要手動調整濾波器，物理參數直接對映到合成參數

### 3.4 使用者可調的音板參數

| 參數 | 物理意義 |
|------|---------|
| Soundboard Impedance | 音板機械阻抗（越大 = 聲音越長） |
| Impedance Cutoff | 阻抗截止頻率（越高 = 更多高泛音） |
| Impedance Slope | 阻抗斜率（越大 = 高泛音衰減越快） |

### 3.5 關鍵創新

1. **FEM → Modal 管線**：離線用精確物理模擬，即時用高效模態合成
2. **參數插值**：允許使用者「旋轉旋鈕」連續改變物理特性
3. **Pianoteq 9 音板增強**：改進立體聲和空間感知
4. **通用引擎 (Syngular)**：2025 年底推出，將物理建模引擎擴展到非鋼琴樂器

### 3.6 對 bloop-phys 的啟示

- **核心架構可借鑑**：預計算 + 插值的理念（但我們用更簡單的實作）
- **模態合成 vs 波導**：Pianoteq 證明模態合成對鋼琴是可行且高效的
- **參數設計**：音板阻抗/截止/斜率 是很好的使用者參數設計範例
- **不可複製**：專利保護，只能學習公開的架構理念

---

## 4. Modal-Based Real-Time Piano (Bank & Zambon)

**來源**：Bank & Zambon, "A Modal-Based Real-Time Piano Synthesizer", IEEE TASLP 2010
**授權**：學術論文，架構可自由學習
**作者**：Balázs Bank (Budapest University of Technology), Sasto Zambon

### 4.1 核心理念：統一模態架構

Bank 的方法將鋼琴的所有振動組件（橫向弦、縱向弦、音板）統一為模態合成：
- 每個組件 = 一組衰減正弦振盪器
- 組件間耦合在模態域中處理
- 高度平行化，適合即時運算

### 4.2 信號流程

```
┌─────────────────────────────────────────────────────────────┐
│              Modal-Based Piano (Bank)                        │
│                                                              │
│  [NoteOn + vel] ──→ Nonlinear Hammer Model                  │
│                         │                                    │
│                    ┌────┴────┐                               │
│                    │ Hammer- │                               │
│                    │ String  │ ←── delay-free loop           │
│                    │ ODE     │     avoidance via             │
│                    └────┬────┘     discretization            │
│                         │                                    │
│              ┌──────────┴──────────┐                         │
│              ▼                     ▼                         │
│     ┌────────────────┐   ┌────────────────┐                  │
│     │ Transverse     │   │ Longitudinal   │                  │
│     │ Modal Bank     │   │ Modal Bank     │                  │
│     │ (主要音色)     │   │ (phantom       │                  │
│     │                │   │  partials)     │                  │
│     │ Σ Aₙ·e^(-αₙt) │   │               │                  │
│     │  ·sin(ωₙt+φₙ) │   │ 頻率 = 橫向   │                  │
│     │                │   │  模態的和/差  │                  │
│     └───────┬────────┘   └───────┬────────┘                  │
│             │                    │                            │
│             │   (unidirectional  │                            │
│             │    coupling)       │                            │
│             │ ←─────────────── ──┘                            │
│             │                                                │
│             ▼                                                │
│     ┌────────────────┐                                       │
│     │ Secondary      │                                       │
│     │ Resonator Bank │  ← beating + dual decay               │
│     │ (多弦耦合)     │    模擬                               │
│     └───────┬────────┘                                       │
│             │                                                │
│             ▼                                                │
│     ┌────────────────┐                                       │
│     │ Sympathetic    │                                       │
│     │ Redistribution │  ← 共振弦效果                         │
│     │ Matrix         │    (輸出重新分配)                      │
│     └───────┬────────┘                                       │
│             │                                                │
│             ▼                                                │
│     Soundboard Radiation                                     │
│     Filter                                                   │
│             │                                                │
│             ▼                                                │
│         [Output]                                             │
└─────────────────────────────────────────────────────────────┘
```

### 4.3 關鍵設計決策

1. **橫向-縱向耦合是單向的**：橫向 → 縱向，不反向。因為縱向振幅遠小於橫向
2. **Phantom Partials**：縱向模態頻率 = 橫向模態頻率的和/差，這是模態域的自然結果
3. **雙衰減 (Dual Decay)**：用次要共振器組模擬多弦耦合產生的 prompt sound + aftersound
4. **共振弦**：不用額外的弦模型，而是將主弦輸出重新分配到其他鍵的共振器
5. **Delay-Free Loop 避免**：透過適當離散化選擇，避免琴槌-弦交互的零延遲迴路

### 4.4 計算效率

- 每個音符 ≈ 橫向模態數 + 縱向模態數 個衰減正弦
- 典型：50-100 個橫向模態 + 20-50 個縱向模態
- 全複音 (88 鍵) 在現代硬體上即時運行

### 4.5 對 bloop-phys 的啟示

- **最佳學術參考**：公開論文，詳細描述所有演算法細節
- **模態 vs 波導選擇**：模態合成在參數獨立可調方面更靈活
- **雙衰減模擬**：次要共振器組是比散射矩陣更簡單的實作方式
- **共振弦技巧**：輸出重新分配比實際模擬 88 條額外弦高效得多

---

## 5. Faust pm.lib (物理建模函式庫)

**來源**：[faustlibraries.grame.fr/libs/physmodels](https://faustlibraries.grame.fr/libs/physmodels/)
**授權**：GPL-2.0 / LGPL (函式庫本身)
**作者**：Romain Michon (Stanford CCRMA) & Julius Smith
**論文**："The Faust Physical Modeling Library: A Modular Playground for the Digital Luthier" (IFC 2018)

### 5.1 核心理念：雙向模組化鏈

Faust pm.lib 的核心抽象是**雙向信號塊 (Bidirectional Block)**：
- 每個塊有 3 個輸入和 3 個輸出
- 信號同時向左和向右傳播
- 塊可以串聯成「鏈 (chain)」，用終止子 (termination) 封閉端點

### 5.2 函式庫結構

```
pm.lib 層次結構
├── 全域變數
│   └── speedOfSound, maxLength, etc.
├── 轉換工具
│   └── f2l (頻率→長度), l2f, etc.
├── 雙向工具
│   ├── chain(A:As)         ── 串聯雙向塊
│   ├── lTermination(B,R)   ── 左端終止
│   ├── rTermination(B,R)   ── 右端終止
│   └── endChain(C)         ── 完整鏈封閉
├── 基本元素
│   ├── waveguideUd          ── 單位延遲波導
│   ├── waveguideFd          ── 分數延遲波導
│   ├── waveguideFd2         ── 2階分數延遲波導
│   └── waveguideFd4         ── 4階分數延遲波導 (預設)
├── 弦樂器
│   ├── openString           ── 開放弦
│   ├── nylonString          ── 尼龍弦 (固定剛性)
│   ├── steelString          ── 鋼弦
│   ├── guitarNuts           ── 吉他弦枕
│   ├── guitarBridge         ── 吉他琴橋
│   └── guitarBody           ── 吉他琴身
├── 完整模型
│   ├── guitarModel          ── 吉他模型 (chain連接)
│   ├── nylonGuitarModel     ── 尼龍吉他
│   └── (其他樂器...)
└── mesh2faust 工具
    └── CAD → 模態物理模型
```

### 5.3 吉他模型的鏈結構範例

```
guitarModel = chain(
    guitarNuts :     ── 左端終止 (弦枕)
    steelString :    ── 波導弦 (可選激發位置)
    guitarBridge :   ── 右端終止 + 耦合
    guitarBody :     ── 琴身共振
    out              ── 輸出
)
```

### 5.4 關鍵設計模式

1. **雙向塊抽象**：統一的 3-in/3-out 介面，任何物理元素都實作此介面
2. **鏈組合**：`chain()` 函式自動處理左行波和右行波的路由
3. **終止子模式**：
   - 剛性終止：`rTermination(basicBlock, *(-1))` (無損反射 + 相位反轉)
   - 吉他弦枕：低通濾波 + 部分反射
4. **mesh2faust**：將 CAD 3D 模型自動轉為模態物理模型
5. **模組即插即用**：換掉 `steelString` 為 `nylonString` 即可改變弦材質

### 5.5 對 bloop-phys 的啟示

- **雙向塊介面**：非常優雅的抽象。bloop-phys 可以設計類似的 `BidirectionalNode` trait
- **chain 組合子**：允許聲明式地組裝物理模型，而非手動接線
- **終止子模式**：將邊界條件抽象為可互換的模組
- **限制**：Faust 是函數式 DSL，Rust 實作需要不同的記憶體管理策略
- **GPL 注意**：只學習設計模式，不複製程式碼

---

## 6. Resonarium (Waveguide + Modal 統一架構)

**來源**：[github.com/gabrielsoule/resonarium](https://github.com/gabrielsoule/resonarium)
**授權**：GPL-3.0 (僅可學習架構)
**作者**：Gabriel Soule
**框架**：JUCE + 修改版 Gin + chowdsp-utils

### 6.1 核心理念：模組化激發-共振架構

Resonarium 不是針對特定樂器（如鋼琴），而是提供通用的物理建模框架：
- 4 個激發器 (Exciter) × 4 個波導塊 (Waveguide Block)
- 每個波導塊有 8 個共振器 (Resonator)
- 共振器可切換：波導合成、模態合成、KS
- 3 種耦合模式改變信號流

### 6.2 信號流程

```
┌────────────────────────────────────────────────────────────┐
│                     Resonarium                              │
│                                                             │
│  ┌──────────────────────────────────────────────┐           │
│  │           Exciter Layer (×4)                  │           │
│  │  ┌─────────┐ ┌─────────┐ ┌────────┐ ┌──────┐│           │
│  │  │Impulse  │ │ Noise   │ │Sequence│ │Sample││           │
│  │  │Exciter  │ │ Exciter │ │Exciter │ │Exciter│           │
│  │  └────┬────┘ └────┬────┘ └───┬────┘ └──┬───┘│           │
│  │       └───────────┴──────────┴─────────┘    │           │
│  └──────────────────────┬──────────────────────┘           │
│                         │                                   │
│                         ▼                                   │
│  ┌──────────────────────────────────────────────┐           │
│  │        Waveguide Block (×4)                   │           │
│  │                                               │           │
│  │  ┌─────────────────────────────────────┐      │           │
│  │  │    Resonator ×8                     │      │           │
│  │  │  ┌───┐┌───┐┌───┐┌───┐┌───┐┌───┐┌──┐│     │           │
│  │  │  │R1 ││R2 ││R3 ││R4 ││R5 ││R6 ││R7││     │           │
│  │  │  └─┬─┘└─┬─┘└─┬─┘└─┬─┘└─┬─┘└─┬─┘└──┘│     │           │
│  │  │    │    │    │    │    │    │        │     │           │
│  │  │  Coupling Mode:                     │     │           │
│  │  │  ├ Parallel:  R1|R2|R3|...|R8       │     │           │
│  │  │  ├ Cascade:   R1→R2→R3→...→R8      │     │           │
│  │  │  └ Interlinked: R1⇄R2⇄R3⇄...⇄R8   │     │           │
│  │  └─────────────────────────────────────┘      │           │
│  └──────────────────────┬──────────────────────┘           │
│                         │                                   │
│                         ▼                                   │
│              ┌───────────────────┐                           │
│              │ Modulation Matrix │                           │
│              │ 4 ADSR + 4 MSEG  │                           │
│              │ 4 LFO + 4 Random │                           │
│              │ MPE + 8 Macros   │                           │
│              └────────┬──────────┘                           │
│                       │                                      │
│                       ▼                                      │
│                   [Output]                                   │
└────────────────────────────────────────────────────────────┘
```

### 6.3 關鍵設計決策

1. **統一共振器介面**：波導、模態、KS 共用同一介面，可平滑切換
2. **耦合模式是一級概念**：
   - **Parallel**：各共振器獨立，輸出混合
   - **Cascade**：串聯，前一個的輸出餵入下一個
   - **Interlinked**：雙向耦合，模擬金屬共振等複雜行為
3. **豐富的激發器**：不只是脈衝，還有噪聲、序列、取樣、外部音訊
4. **深度調變**：ADSR、MSEG、LFO、隨機、MPE、Macro 全部可路由
5. **正在重寫**：開發者正在重寫物理建模引擎，強調快取管理和 SIMD 複音

### 6.4 對 bloop-phys 的啟示

- **耦合模式抽象**：Parallel/Cascade/Interlinked 是很棒的 enum 設計
- **統一共振器介面**：bloop-phys 可以用 trait 統一波導和模態共振器
- **激發器多樣性**：不只用脈衝激發，噪聲和取樣也是有效的激發方式
- **模組化調變**：調變矩陣設計值得參考
- **效能教訓**：即使 JUCE 高效實作，物理建模仍是 CPU 密集的——快取和 SIMD 很重要

---

## 7. 綜合比較表

| 特性 | STK Piano | Qiano/FigBug | Pianoteq | Bank Modal | Faust pm.lib | Resonarium |
|------|-----------|--------------|----------|------------|--------------|------------|
| **授權** | MIT | GPL-2 | 商業 (專利) | 學術論文 | GPL-2/LGPL | GPL-3 |
| **合成方法** | 交換合成 | DWGS 波導 | FEM→模態 | 純模態 | 波導鏈 | 波導+模態 |
| **琴槌模型** | 濾波器組 (查表) | ODE (Stulov/Banks) | 非線性 ODE | 非線性 ODE | N/A (吉他導向) | 脈衝/噪聲 |
| **弦模型** | 耦合延遲線 | DWGS (色散+損耗) | 模態合成 | 模態合成 | 波導FD4 | 延遲線+濾波 |
| **音板** | IR 查詢表 | 簡化模型 | FEM 預計算模態 | 輻射濾波器 | 模態/CAD | 共振器組 |
| **多弦耦合** | 2弦耦合濾波 | 不明確 | 橋接散射 | 次要共振器 | N/A | 可選耦合模式 |
| **縱向模態** | 無 | 無 | 有 | 有 | 無 | N/A |
| **共振弦** | 無 | 無 | 有 | 輸出重分配 | 無 | Interlinked |
| **踏板** | 未實作 | 不明確 | 有 | 有 | 無 | N/A |
| **即時性** | 即時 | 即時 (CPU重) | 即時 | 即時 | 即時 | 即時 (CPU重) |
| **音質** | 中等 | 良好 | 卓越 | 良好 | 吉他專用 | 實驗性 |
| **可用於bloop** | 可直接參考 | 僅學架構 | 僅學概念 | 最佳學術參考 | 學設計模式 | 學架構模式 |

---

## 8. bloop-phys 設計啟示

### 8.1 架構選擇：混合模態-波導

基於調查結果，建議 bloop-phys 採用**混合架構**：

```
建議的 bloop-phys 鋼琴架構：

[Hammer ODE] ←→ [Waveguide String (DWGS)]
                         │
                    Bridge Coupling
                         │
                 [Modal Soundboard]
                         │
                    [Radiation Filter]
                         │
                      [Output]

理由：
- 弦用波導：高效率 + 自然的色散/損耗建模
- 琴槌用 ODE：非線性碰撞必須直接模擬
- 音板用模態：預計算 + 插值，兼顧品質與效率
- 耦合用橋接阻抗：弦和音板的自然介面
```

### 8.2 可行的模組設計

基於調查中的共同模式：

```rust
// 概念性設計（非實際程式碼）

// 1. 琴槌模型 — 可互換策略 (學自 Qiano)
trait HammerModel {
    fn step(&mut self, string_displacement: f64, dt: f64) -> f64;
}

// 2. 弦模型 — DWGS (學自 Qiano 架構)
// 延遲線 + 色散全通 + 頻率相依損耗

// 3. 音板模型 — 模態合成 (學自 Bank)
// 預計算模態參數 + 即時衰減正弦和

// 4. 耦合模式 — enum 抽象 (學自 Resonarium)
// Parallel / Cascade / Interlinked

// 5. 雙向塊介面 — 統一物理元素 (學自 Faust)
trait PhysicalElement {
    fn process_bidirectional(&mut self, right_in: f64, left_in: f64)
        -> (f64, f64); // (right_out, left_out)
}
```

### 8.3 優先實作順序

根據各專案的經驗，建議順序：

1. **HammerODE** — 非線性琴槌碰撞 (已有 Python 原型)
2. **StiffString (DWGS)** — 色散全通 + 頻率相依損耗 (已有 DispersionAllpass)
3. **CoupledStrings** — 雙弦耦合 (STK 的耦合濾波器方法最簡單)
4. **ModalSoundboard** — 模態音板 (已有 ModalBank)
5. **DualDecay** — 雙衰減包絡 (Bank 的次要共振器方法)
6. **SympatheticResonance** — 共振弦 (Bank 的輸出重分配方法)
7. **LongitudinalModes** — 縱向模態 / Phantom Partials (Bank 的單向耦合方法)

### 8.4 關鍵技術教訓

| 教訓 | 來源 | 對 bloop 的意義 |
|------|------|----------------|
| 交換合成犧牲力度連續性 | STK | 不採用純交換合成，保留琴槌 ODE |
| 高音鍵需要特殊處理 | STK | MIDI 80+ 考慮從波導切換到共振器 |
| 橋接阻抗是弦→板的關鍵介面 | Qiano | 明確建模 Zb 參數 |
| 雙衰減用次要共振器比散射矩陣簡單 | Bank | 優先實作次要共振器方法 |
| 縱向模態頻率 = 橫向模態的和/差 | Bank | 可在模態域直接計算，不需額外波導 |
| 預計算+插值是音板的最佳策略 | Pianoteq | 音板模態參數可離線計算 |
| 耦合模式應是一級抽象 | Resonarium | 設計 CouplingMode enum |
| 雙向塊介面統一物理元素 | Faust | 考慮 BidirectionalNode trait |
| SIMD + 快取管理對效能至關重要 | Resonarium | 從一開始就考慮 SIMD 友好的資料佈局 |

### 8.5 應避免的陷阱

1. **不要用交換合成模擬琴槌**：力度連續性太重要了
2. **不要忽略頻率相依損耗**：OnePole 不夠，至少需要 2 階 IIR
3. **不要讓每條弦獨立**：沒有耦合 = 沒有雙衰減 = 不像鋼琴
4. **不要在高音用長延遲線**：88 鍵的最高音在 44100Hz 取樣率下只有 ~10 個樣本
5. **不要在熱路徑分配記憶體**：所有共振器/濾波器都應該預分配

---

## 9. 授權合規備註

### 可自由使用

| 專案 | 授權 | 可做 | 不可做 |
|------|------|------|--------|
| STK | MIT | 參考程式碼、借用演算法、直接使用查詢表格式 | 無限制 |
| Bank 論文 | 學術 | 實作論文中描述的演算法 | 無限制 |
| Pianoteq 專利 | 專利 | 學習公開的架構概念 | 不可實作專利主張的特定方法 |

### 僅可學習架構

| 專案 | 授權 | 可做 | 不可做 |
|------|------|------|--------|
| Qiano | GPL-2 | 學習架構模式、信號流設計 | 複製程式碼、使用具體參數值 |
| FigBug Piano | GPL-3 | 同上 (是 Qiano 的 fork) | 同上 |
| Faust pm.lib | GPL-2/LGPL | 學習設計模式（雙向塊、鏈組合） | 複製函式實作 |
| Resonarium | GPL-3 | 學習模組化架構、耦合模式設計 | 複製程式碼 |

### 安全使用策略

1. **完全原創實作**：所有 Rust 程式碼從物理原理出發自行實作
2. **參考公開學術文獻**：Bank 論文、Smith 教科書 (PASP)、Chabassier 論文
3. **使用 STK 的 MIT 資源**：查詢表格式、高音切換策略等可直接參考
4. **設計模式是安全的**：GPL 不保護抽象概念（如「雙向塊介面」），只保護具體程式碼

---

## 10. 參考文獻與連結

### 開源專案

- [STK (Synthesis ToolKit)](https://github.com/thestk/stk) — MIT
- [stk-piano](https://github.com/radarsat1/stk-piano) — MIT
- [Qiano](https://github.com/claytonotey/qiano) — GPL-2
- [FigBug/Piano](https://github.com/FigBug/Piano) — GPL-3
- [Resonarium](https://github.com/gabrielsoule/resonarium) — GPL-3
- [Faust pm.lib](https://faustlibraries.grame.fr/libs/physmodels/) — GPL-2/LGPL
- [OpenPiano](https://github.com/michele-perrone/OpenPiano) — 開源
- [OteyPiano (SuperCollider)](https://doc.sccode.org/Classes/OteyPiano.html)
- [SocaLabs Piano](https://socalabs.com/synths/piano/) — 商業 (基於 Qiano)

### 學術文獻

- Smith, J.O. "Commuted Piano Synthesis" (1995) — [CCRMA](https://ccrma.stanford.edu/~jos/pasp/Commuted_Piano_Synthesis_Architecture.html)
- Smith, J.O. "Physical Audio Signal Processing" — [線上教科書](https://ccrma.stanford.edu/~jos/pasp/)
- Bank, B. & Zambon, S. "A Modal-Based Real-Time Piano Synthesizer" (IEEE TASLP, 2010) — [PDF](https://home.mit.bme.hu/~bank/publist/taslp10.pdf)
- Bank, B. & Chabassier, J. "Model-Based Digital Pianos: From Physics to Sound Synthesis" (2018) — [HAL](https://inria.hal.science/hal-01894219/document)
- Chabassier, J. "Time domain simulation of a piano" — [INRIA](https://inria.hal.science/hal-00913775/PDF/ChabassierChaigneJoly.pdf)
- Otey, C. "A Physical Model of the Piano for Sound Synthesis" (Stanford PH210, 2007) — [Stanford](http://large.stanford.edu/courses/2007/ph210/otey2/)
- Michon, R. & Smith, J.O. "The Faust Physical Modeling Library" (IFC 2018) — [CCRMA](https://ccrma.stanford.edu/~rmichon/publications/doc/IFC-18-PM.pdf)
- Xie, H. "Physical Modeling of Piano Sound" (2024) — [arXiv](https://arxiv.org/abs/2409.03481)
- Zhang, M. "A Survey of Piano Modeling" — [CCRMA](https://ccrma.stanford.edu/~zhangmf/420a/Piano_Modeling.pdf)

### 專利

- US 7,915,515 B2 — [Google Patents](https://patents.google.com/patent/US7915515B2/en) (Modartt/Pianoteq)

### 商業產品

- [Pianoteq 9](https://www.modartt.com/pianoteq) — Modartt
- [Syngular](https://synthanatomy.com/2025/12/moderatt-syngular-pianoteq-9-finally-has-a-proper-physical-modeling-synthesizer-engine.html) — Modartt 通用物理建模引擎

---

*本文件為 bloop-phys 專案的架構調查研究，僅供設計參考。所有 Rust 實作將基於物理原理和公開學術文獻原創開發，嚴格遵守各專案的授權條款。*
