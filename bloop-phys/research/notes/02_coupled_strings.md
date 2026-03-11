# 耦合鋼琴弦與雙重衰減現象

> 研究報告 -- bloop-phys Phase 3
> 日期: 2026-03-07
> 主題: Weinreich 耦合弦理論、散射矩陣、琴橋阻抗、雙重衰減機制與 DSP 實作考量

---

## 目錄

1. [引言與歷史背景](#1-引言與歷史背景)
2. [Weinreich 1977 耦合弦理論](#2-weinreich-1977-耦合弦理論)
3. [散射矩陣公式推導](#3-散射矩陣公式推導)
4. [雙重衰減機制](#4-雙重衰減機制)
5. [琴橋阻抗模型](#5-琴橋阻抗模型)
6. [弦阻抗與物理參數](#6-弦阻抗與物理參數)
7. [失諧 (Mistuning) 與頻率鎖定](#7-失諧-mistuning-與頻率鎖定)
8. [雙重衰減的定量數據](#8-雙重衰減的定量數據)
9. [兩偏振方向的角色](#9-兩偏振方向的角色)
10. [DSP 實作考量](#10-dsp-實作考量)
11. [散射耦合演算法虛擬碼](#11-散射耦合演算法虛擬碼)
12. [參數表](#12-參數表)
13. [與現有原型的對照](#13-與現有原型的對照)
14. [關鍵洞見與 bloop 實作建議](#14-關鍵洞見與-bloop-實作建議)
15. [參考文獻](#15-參考文獻)

---

## 1. 引言與歷史背景

鋼琴音色的核心特徵之一是其「雙重衰減」(dual decay / double decay) 包絡:
一段快速衰減的「前期音」(prompt sound) 之後，接著一段緩慢衰減的「餘音」
(aftersound)。這個現象使鋼琴擁有既有力度的起音、又有歌唱般延音的獨特音色。

Gabriel Weinreich 在 1977 年的經典論文 "Coupled piano strings"（JASA 62(6),
pp.1474-1484）中首次系統性地分析了這個現象。他指出：**鋼琴琴橋的導納
(admittance) 將同一音符的 2-3 根齊奏弦 (unison strings) 耦合成一個單一的動力學系
統**，而這個耦合系統的正規模態 (normal modes) 具有顯著不同的衰減速率，從而產生
雙重衰減。

後續的重要研究包括:
- **Nakamura 1989**: 以等效電路模型進行電腦模擬，驗證了耦合弦衰減特性
- **Chaigne & Askenfelt 1994**: 建立鋼琴弦的有限差分物理模型，提供完整參數表
- **Bank & Sujbert 2005**: 縱波與橫波耦合、幻影泛音 (phantom partials)
- **Chabassier et al. 2010/2013**: 能量守恆的非線性哈密頓系統數值格式
- **Woodhouse 2021**: "A necessary condition for double-decay envelopes in stringed instruments"，將雙重衰減理論推廣到所有弦樂器
- **Julius O. Smith III (CCRMA)**: 數位波導合成中的散射接合理論

---

## 2. Weinreich 1977 耦合弦理論

### 2.1 基本設定

考慮 N 根齊奏弦（中高音區 N=3，低音區 N=2 或 N=1）連接到同一個琴橋點。
每根弦具有特徵阻抗 Z_i，琴橋提供負載阻抗 Z_bridge。

**核心物理圖像**: 當弦振動到達琴橋端時，一部分能量被反射回弦中（弦繼續振動），
一部分透過琴橋傳遞到音板（發出聲音），一部分傳遞到其他弦（弦間耦合）。

### 2.2 導納方程

Weinreich 使用集總參數 (lumped parameter) 模型。在琴橋處，所有弦施加的力之和
等於琴橋的反作用力:

```
v_bridge = Y_bridge * F_bridge
F_bridge = F_1 + F_2 + F_3
```

其中 Y_bridge = 1/Z_bridge 是琴橋的驅動點導納。

### 2.3 耦合模態分析 (N=2 完全齊奏)

對於兩根完全相同的弦（頻率相同、阻抗相同），系統有兩個正規模態:

1. **對稱模態 (symmetric mode)**: 兩弦同相振動
   - 琴橋受力 = 2F（兩弦力相加）
   - 衰減速率 = 2 x 單弦衰減速率（因為琴橋看到的有效阻抗加倍）
   - 這就是「前期音」

2. **反對稱模態 (antisymmetric mode)**: 兩弦反相振動
   - 琴橋受力 = 0（兩弦力抵消）
   - 衰減速率 ≈ 僅內部阻尼（琴橋幾乎不動）
   - 這就是「餘音」

### 2.4 耦合模態分析 (N=3)

對於三根弦，正規模態更豐富:

1. **全對稱模態**: 三弦同相，琴橋受力 = 3F，衰減最快
2. **兩個反對稱模態**: 弦間力抵消，琴橋受力接近零，衰減極慢

一般化: N 根齊奏弦有 1 個高衰減率模態和 (N-1) 個低衰減率模態。

---

## 3. 散射矩陣公式推導

### 3.1 波變數定義

在數位波導模型中，弦上的行波以波變數表示:

```
v_i^+ = 入射波（從弦往琴橋方向）
v_i^- = 反射波（從琴橋往弦方向）
```

弦的力 (force) 和速度 (velocity) 與波變數的關係:

```
v_i = v_i^+ + v_i^-         (速度 = 入射 + 反射)
F_i = Z_i * (v_i^+ - v_i^-)  (力 = 阻抗 x (入射 - 反射))
```

### 3.2 散射矩陣推導

在琴橋接合點，邊界條件為:
- 所有弦端點與琴橋具有相同的速度: v_1 = v_2 = ... = v_N = v_j (接合點速度)
- 力平衡: sum(F_i) = F_bridge = Z_bridge * v_j

由速度連續性:

```
v_j = v_i^+ + v_i^-  對所有 i
```

由力平衡:

```
sum_i [Z_i * (v_i^+ - v_i^-)] = Z_bridge * v_j
```

解出接合點速度:

```
v_j = 2 * sum_i(Z_i * v_i^+) / (Z_1 + Z_2 + ... + Z_N + Z_bridge)
    = 2 * sum_i(Z_i * v_i^+) / Z_total
```

其中 Z_total = sum(Z_i) + Z_bridge。

反射波:

```
v_i^- = v_j - v_i^+
```

因此散射關係為:

```
v_i^- = [2 * sum_k(Z_k * v_k^+) / Z_total] - v_i^+
```

### 3.3 散射矩陣的矩陣形式

寫成矩陣形式 v^- = S * v^+:

```
S = I - (2 / Z_total) * Z_col * 1_row^T
```

其中:
- I 是 N x N 單位矩陣
- Z_col = [Z_1, Z_2, ..., Z_N]^T（列向量）
- 1_row = [1, 1, ..., 1]（行向量）
- Z_total = sum(Z_i) + Z_bridge

**展開式** (N=3, 齊奏弦 Z_1 = Z_2 = Z_3 = Z_s):

```
Z_total = 3*Z_s + Z_bridge

S_ii = 1 - 2*Z_s / Z_total        (對角元素: 反射係數)
S_ij = -2*Z_s / Z_total  (i!=j)    (非對角元素: 傳輸係數)
```

定義阻抗比 r = Z_bridge / Z_s:

```
S_ii = 1 - 2/(3+r) = (1+r)/(3+r)
S_ij = -2/(3+r)
```

### 3.4 散射矩陣的性質

**能量守恆**: 對於無損耗琴橋（純實數阻抗），散射矩陣滿足:

```
S^T * S = I - (4*Z_bridge / Z_total^2) * Z_col * Z_col^T
```

嚴格來說，S 不是正交矩陣（因為琴橋吸收能量），但保證系統被動
(passive)，即 ||v^-|| <= ||v^+||。

**極端情況**:
- r -> infinity (Z_bridge >> Z_s): S -> I（弦完全獨立，無耦合）
- r -> 0 (Z_bridge << Z_s): S -> I - (2/N)*ones_matrix（最大耦合）
  - 對於 N=3: S_ii = 1/3, S_ij = -2/3

**典型鋼琴** (r ≈ 20):
- S_ii = (1+20)/(3+20) = 21/23 ≈ 0.9130（大部分能量反射回原弦）
- S_ij = -2/23 ≈ -0.0870（少量能量傳到其他弦）
- 每次琴橋反彈的弦間能量傳遞 ≈ 2 * S_ij^2 ≈ 1.5%

### 3.5 特徵值分析

散射矩陣 S 的特徵值:

```
lambda_1 = (1+r-2)/(3+r) = (r-1)/(r+3)    (對稱模態, 特徵向量 [1,1,1]^T)
lambda_{2,3} = (1+r)/(3+r)                   (反對稱模態, 任意正交於 [1,1,1]^T)
```

對於 r=20:
- lambda_1 = 19/23 ≈ 0.8261（對稱模態: 反射較小 -> 衰減較快）
- lambda_{2,3} = 21/23 ≈ 0.9130（反對稱模態: 反射較大 -> 衰減較慢）

每次琴橋反彈的能量比:
- 對稱模態保留: lambda_1^2 ≈ 0.682
- 反對稱模態保留: lambda_{2,3}^2 ≈ 0.834

衰減率之比 = log(lambda_1^2) / log(lambda_{2,3}^2) ≈ 0.383 / 0.182 ≈ 2.1x

這意味著對稱模態（前期音）的衰減速度約為反對稱模態（餘音）的 2 倍。
實際的比率遠大於此（約 4-10x），因為失諧使得琴橋的能量吸收更複雜。

---

## 4. 雙重衰減機制

### 4.1 物理過程

鋼琴槌擊弦時，所有齊奏弦最初幾乎完全同相振動（因為槌同時擊打所有弦）。

**Phase 1 -- 前期音 (Prompt Sound)**:
- 弦同相振動，對琴橋施加大的淨力
- 琴橋有效地將振動能量傳遞到音板
- 音板輻射強烈的聲音
- 能量快速流失 -> 振幅快速下降
- 典型衰減率: 約 6-20 dB/s（依音域而異）
- 持續時間: 約 0.5-2 秒

**Phase 2 -- 餘音 (Aftersound)**:
- 由於弦之間的微小頻率差（失諧），經過一段時間後弦的相位關係改變
- 反對稱成分（弦反相）開始主導
- 反相弦的琴橋力相互抵消 -> 琴橋幾乎不動
- 能量「被鎖在弦中」，只能透過弦本身的內部阻尼緩慢消散
- 典型衰減率: 約 1-3 dB/s
- 持續時間: 可達數十秒

### 4.2 轉換過程

前期音到餘音的轉換不是突然的，而是漸進的。轉換時間取決於:
- 失諧量 (mistuning): 失諧越大，轉換越快
- 琴橋耦合強度: 耦合越強，轉換越明顯

典型的轉換點大約在 0.5-2.0 秒（中音區約 1-1.5 秒）。

### 4.3 Woodhouse 2021 的必要條件

Woodhouse 在其 2021 年的論文中提出雙重衰減的必要條件:

> 產生雙重衰減需要兩個耦合模態具有顯著不同的總衰減率。兩個模態各自
> 具有相同的本質阻尼（弦的內部阻尼），因此要產生衰減率的強對比，
> 必須有一個模態能夠透過琴橋損失顯著更多的能量。

對於鋼琴:
- 對稱模態大量損失能量到音板 -> 高衰減率
- 反對稱模態幾乎不損失能量到音板 -> 低衰減率
- 差異足夠大 -> 雙重衰減在大部分音域都可見

對於吉他:
- 雙重衰減僅在少數音符（靠近強琴身共振的音）出現
- 大部分音符只有單一衰減

---

## 5. 琴橋阻抗模型

### 5.1 琴橋/音板阻抗的測量值

琴橋驅動點阻抗是一個複雜的頻率函數，但具有以下一般特徵:

| 頻率範圍 | 典型阻抗量級 | 備註 |
|----------|-------------|------|
| 100 Hz | ~1000 kg/s | 低頻區，模態稀疏 |
| 200 Hz | ~800 kg/s | 開始進入模態密集區 |
| 500 Hz | ~500-800 kg/s | 中頻平台 |
| 1 kHz | ~400-600 kg/s | 頻率響應最大處 |
| 2 kHz | ~200-400 kg/s | 開始下降 |
| 5 kHz | ~100-200 kg/s | 肋條效應出現 |
| 10 kHz | ~50-100 kg/s | 高頻衰減 |

**重要測量值** (文獻來源):
- Wogram 1980, Conklin 1996: 平均琴橋阻抗在 100-1000 Hz 約為 800 kg/s
- Giordano 1998: 直立鋼琴音板，100 Hz 處約 1000 kg/s
- Askenfelt: 鋼琴製造者經驗性地達到約 10^3 kg/s 的阻抗值，這提供了適當的耦合和衰減率
- Ege & Boutillon 2010: 合成描述確認平均低頻準位接近 10^3 kg/s

### 5.2 頻率依賴性

琴橋阻抗的頻率依賴性對音色有重要影響:

1. **低頻** (< 200 Hz): 模態稀疏，阻抗波動大，但平均值高（~1000 kg/s）
2. **中頻** (200-2000 Hz): 模態密集，阻抗趨於平均值（~500-800 kg/s）
3. **高頻** (> 2000 Hz): 肋條間效應 (inter-rib effect) 導致阻抗下降

**有限琴橋阻抗引入的衰減時間隨頻率的平方反比變化**:

```
tau_n ~ 1/f_n^2
```

這表示高次泛音衰減更快，這與聽感一致（鋼琴音色隨時間變暗）。

### 5.3 DSP 模型簡化

對於即時合成，通常做以下簡化:

**方法 1: 頻率無關阻抗（最簡單）**

```
Z_bridge = constant = Z_string * BRIDGE_IMPEDANCE_RATIO
```

典型 BRIDGE_IMPEDANCE_RATIO ≈ 10-100（見下文詳細討論）。

**方法 2: 一階頻率依賴**

```
Z_bridge(f) = Z_0 / (1 + f/f_c)
```

其中 Z_0 是低頻阻抗，f_c 是轉角頻率（~2-5 kHz）。

**方法 3: 阻抗濾波器**

用一個低階 IIR 濾波器來模擬琴橋阻抗的頻率響應:

```
H_bridge(z) = b0 / (1 - a1*z^{-1})
```

這允許更真實的頻率依賴衰減。

### 5.4 BRIDGE_IMPEDANCE_RATIO 的選擇

這是 DSP 實作中最關鍵的參數之一。

| Z_bridge / Z_string | 物理意義 | 音響效果 |
|---------------------|---------|---------|
| 5-10 | 強耦合 | 快速衰減，明顯雙重衰減，短前期音 |
| 10-30 | 中等耦合（典型鋼琴） | 平衡的雙重衰減 |
| 30-100 | 弱耦合 | 慢衰減，長延音，雙重衰減不明顯 |
| 100-1000 | 極弱耦合 | 幾乎獨立弦行為 |

**文獻中的典型值**:
- Smith (CCRMA) 建議: Z_bridge / Z_string ≈ 1000（高音區簡化模型）
- 實際測量（中音區 C4）: Z_string ≈ 0.5-2 kg/s，Z_bridge ≈ 500-1000 kg/s
  -> 比值 ≈ 250-2000
- **但**: 琴橋在不同頻率的有效阻抗變化很大

**建議 bloop 使用的策略**:

由於 bloop 的目標是可聽的雙重衰減效果（而非精確的物理模擬），建議使用較小的
BRIDGE_IMPEDANCE_RATIO（約 15-30），以使耦合效果在合成音色中清楚可聞。
現有原型使用 20，這是合理的選擇。

---

## 6. 弦阻抗與物理參數

### 6.1 弦特徵阻抗公式

弦的特徵阻抗（波阻抗）:

```
Z_string = sqrt(T * mu)
```

其中:
- T = 弦張力 (N)
- mu = 線密度 (kg/m) = rho * pi * (d/2)^2

對於鋼弦:
- rho_steel = 7800 kg/m^3
- mu = 7800 * pi * (d/2)^2

### 6.2 各音域弦參數

以下參數取自 Fletcher & Rossing 1998 和 Chaigne & Askenfelt 1994:

| 音符 | 頻率 (Hz) | 弦長 (m) | 直徑 (mm) | 張力 (N) | 線密度 (g/m) | 弦數 | Z_string (kg/s) |
|------|-----------|----------|-----------|----------|-------------|------|-----------------|
| A0   | 27.5      | 1.95     | 1.05      | 750      | 6.75^*      | 1    | 2.25^*          |
| A1   | 55.0      | 1.37     | 0.95      | 700      | 5.53        | 2    | 1.97            |
| C3   | 130.81    | 0.70     | 0.85      | 650      | 4.43        | 3    | 1.70            |
| C4   | 261.63    | 0.62     | 0.80      | 700      | 3.92        | 3    | 1.66            |
| A4   | 440.0     | 0.37     | 0.78      | 700      | 3.73        | 3    | 1.62            |
| C5   | 523.25    | 0.31     | 0.75      | 680      | 3.45        | 3    | 1.53            |
| C6   | 1046.5    | 0.16     | 0.70      | 600      | 3.00        | 3    | 1.34            |
| C7   | 2093.0    | 0.08     | 0.60      | 500      | 2.20        | 3    | 1.05            |

^* 低音弦為纏繞弦 (wound string)，實際線密度遠大於裸鋼弦計算值。
A0 等低音弦的線密度可能高達 50-100 g/m（因銅纏繞），此處數值為裸鋼芯估算。

**計算範例** (C4):
```
d = 0.80 mm = 0.80e-3 m
mu = 7800 * pi * (0.40e-3)^2 = 7800 * pi * 1.6e-7 = 3.92e-3 kg/m
T = 700 N
Z = sqrt(700 * 3.92e-3) = sqrt(2.744) = 1.66 kg/s
```

### 6.3 弦阻抗的音域趨勢

從表中可以看出:
- 低音弦: Z_string 較大（高張力、大直徑）
- 高音弦: Z_string 較小（較低張力、小直徑）
- 範圍大約 1.0 - 2.5 kg/s（裸鋼弦）

與琴橋阻抗（~500-1000 kg/s）相比:
- 阻抗比 Z_bridge/Z_string ≈ 300-1000
- 這意味著弦端幾乎是剛性終端（反射率 > 99%）

---

## 7. 失諧 (Mistuning) 與頻率鎖定

### 7.1 實際鋼琴中的失諧量

鋼琴齊奏弦的失諧是**有意為之**的，調音師利用微小的失諧來控制雙重衰減的特性。

| 類別 | 失諧量 | 效果 |
|------|--------|------|
| 精確齊奏 | < 0.1 cents | 無拍頻 (beat)，雙重衰減取決於偏振方向 |
| 小失諧 | 0.1-0.5 cents | 無可聽拍頻，但控制餘音音量 |
| 中等失諧 | 0.5-2.0 cents | 可能產生慢拍頻，明顯雙重衰減 |
| 大失諧 | 2-5 cents | 可聽拍頻，音色「不穩定」 |
| 走音 | > 5 cents | 音色品質下降 |

**Kirk 1959 的觀察**: 一架仔細調音的鋼琴，其齊奏弦之間的微小差異似乎是隨機的
（約 0-2 cents），但優秀的調音師會利用這些差異來均勻化每個音符的餘音音量。

**Weinreich 關於頻率鎖定的發現**:
對於中音域鋼琴弦的典型參數，當失諧小於約 **0.3 Hz** 時，弦會透過琴橋耦合
「鎖定」到共同頻率。此時不會產生拍頻，失諧的效果僅在於控制餘音的相對音量。

### 7.2 失諧量計算

將 cents 轉換為 Hz:

```
delta_f = f0 * (2^(delta_cents/1200) - 1)
```

C4 (261.63 Hz) 的範例:
- 0.5 cents -> delta_f = 261.63 * (2^(0.5/1200) - 1) ≈ 0.076 Hz
- 1.0 cents -> delta_f ≈ 0.151 Hz
- 1.5 cents -> delta_f ≈ 0.227 Hz（接近鎖定閾值）
- 2.0 cents -> delta_f ≈ 0.302 Hz（超過鎖定閾值，開始拍頻）

### 7.3 拍頻率

三弦系統（弦調為 f0-delta, f0, f0+delta）:
- 基本拍頻 = 2 * delta_f
- 例: 1.5 cents 在 C4 -> 拍頻 ≈ 0.45 Hz（每 2.2 秒一個拍）

### 7.4 各音域建議失諧量

| 音域 | 建議失諧 (cents) | 理由 |
|------|-----------------|------|
| 低音 (A0-C2) | 0 (單弦/雙弦) | 低音弦多為 1-2 根，失諧靠偏振 |
| 中低音 (C2-C3) | 0.3-0.8 | 保持鎖定，控制餘音 |
| 中音 (C3-C5) | 0.5-1.5 | 經典雙重衰減區域 |
| 中高音 (C5-C6) | 1.0-2.0 | 稍大失諧補償較短延音 |
| 高音 (C6-C8) | 1.5-3.0 | 高音區延音短，需較大失諧產生效果 |

---

## 8. 雙重衰減的定量數據

### 8.1 衰減率測量

以下數據綜合自多個來源 (Weinreich 1977, Nakamura 1989, Cheng et al. 2015, Euphonics):

| 音域 | 前期音衰減率 | 餘音衰減率 | 比值 | 轉換時間 |
|------|-------------|-----------|------|---------|
| 低音 (A0-C2) | 3-5 dB/s | 0.5-1.0 dB/s | 4-6x | 2-4 s |
| 中低音 (C2-C4) | 6-10 dB/s | 1.0-2.0 dB/s | 5-8x | 1-2 s |
| 中音 (C4-C5) | 8-15 dB/s | 1.5-3.0 dB/s | 5-8x | 0.5-1.5 s |
| 高音 (C5-C7) | 15-30 dB/s | 3-8 dB/s | 4-6x | 0.2-0.5 s |
| 極高音 (C7-C8) | > 30 dB/s | > 10 dB/s | 3-4x | < 0.2 s |

**Eb3 (311 Hz) 的具體測量** (Weinreich):
- 前期音: 約 8 dB/s
- 餘音: 約 2 dB/s
- 比值: 4x

### 8.2 T60 (衰減 60 dB 所需時間)

| 音符 | T60 (典型三角鋼琴) | 備註 |
|------|-------------------|------|
| A0 | 20-30 s | 長延音，低音區 |
| C2 | 15-20 s | |
| C3 | 10-15 s | |
| C4 | 8-12 s | 中音區典型值 |
| A4 | 6-10 s | |
| C5 | 4-8 s | |
| C6 | 2-4 s | |
| C7 | 1-2 s | 高音區，延音短 |

### 8.3 前期音持續時間

前期音持續的時間主要取決於弦由同相振動轉為反相振動的速度，這受失諧量控制:

```
T_prompt ≈ 1 / (2 * delta_f)
```

其中 delta_f 是弦之間的頻率差。

例: C4 失諧 1 cent:
```
delta_f = 0.151 Hz
T_prompt ≈ 1 / (2 * 0.151) ≈ 3.3 s
```

但由於阻尼同時作用，實際聽感中的轉換點通常更早（約 1-1.5 s）。

---

## 9. 兩偏振方向的角色

### 9.1 垂直與水平偏振

Weinreich 指出，即使是**單根弦**，也可能產生雙重衰減，因為弦的振動有兩個偏振方向:

1. **垂直偏振** (vertical): 弦在垂直於音板方向振動
   - 琴橋導納大（音板容易在此方向運動）
   - 衰減快（能量有效傳遞到音板）
   - 這是琴槌主要激發的方向

2. **水平偏振** (horizontal): 弦在平行於音板方向振動
   - 琴橋導納小（音板在此方向較剛性）
   - 衰減慢（能量難以傳遞到音板）
   - 初始振幅小（琴槌間接激發）

### 9.2 導納比

垂直與水平方向的琴橋導納差異:
- Weinreich 測量: **反應性導納 (reactive admittance) 的角度變化至少比阻性導納
  (resistive admittance) 小 10 倍**
- 實際的導納比（阻性部分）約為 5-20 倍（取決於頻率和琴橋位置）

### 9.3 單弦的雙重衰減

在低音區（單弦音符），雙重衰減完全依賴兩個偏振方向:

```
Phase 1: 垂直偏振主導（高振幅，快衰減）
Phase 2: 水平偏振主導（低初始振幅，但衰減極慢）
```

這也是 Woodhouse 2021 論文的核心論點: 雙重衰減的必要條件是兩個模態（無論是
齊奏弦的對稱/反對稱模態，還是單弦的垂直/水平偏振模態）具有顯著不同的衰減率。

### 9.4 DSP 建模考量

完整建模兩個偏振方向需要:
- 每根弦使用兩個延遲線（垂直和水平）
- 兩個不同的琴橋阻抗（Z_bridge_v 和 Z_bridge_h）
- 偏振之間的耦合（非線性，難以有效實作）

**簡化建議**: 對於 bloop 的即時合成需求，可以:
- 使用單一偏振 + 多弦耦合散射矩陣
- 透過琴橋阻抗比來隱式地包含偏振效應
- 或者: 使用兩個不同衰減率的延遲線，不需物理意義上的兩個偏振

---

## 10. DSP 實作考量

### 10.1 架構選擇

有兩種主要的架構選擇:

**方案 A: 完整散射矩陣 (per-sample)**
- 每個樣本: 讀取 N 個弦端值 -> 散射矩陣乘法 -> 寫回 N 個弦
- 優點: 物理正確，能量保守
- 缺點: N^2 計算量（N=3 時 9 次乘法 + 加法）

**方案 B: 接合點速度法 (per-sample, 減少乘法)**
- 每個樣本: 計算接合點速度 v_j -> 各弦反射值 = v_j - v_i^+
- 優點: 只需 N+1 次乘法（計算加權平均 + N 次減法）
- 缺點: 數值上等價，只是計算效率不同

**建議**: 方案 B，因為對於 N=3:
- 方案 A: 9 次乘法
- 方案 B: 4 次乘法 + 3 次減法

### 10.2 在延遲線迴路中的插入位置

散射接合應插入在**琴橋端**:

```
[琴弦延遲線] -> [損耗濾波器] -> [散射接合 (琴橋)] -> [反射回延遲線]
                                      |
                                      v
                                [音板輻射 (輸出)]
```

具體而言:
1. 從每根弦的延遲線讀取琴橋端輸出（入射波 v_i^+）
2. 計算接合點速度: v_j = 2 * sum(Z_i * v_i^+) / Z_total
3. 計算反射波: v_i^- = v_j - v_i^+
4. 將反射波經過損耗濾波器後寫回延遲線
5. 音板輸出 = v_j * Z_bridge（或簡化為 sum(v_i^+)）

### 10.3 穩定性保證

**被動性 (Passivity) 是穩定性的關鍵**:

散射接合天然保證被動性，前提是:
- 所有阻抗值為正: Z_i > 0, Z_bridge > 0
- 琴橋阻抗為實數（或其實部為正）

這意味著散射矩陣本身不會引入不穩定。穩定性風險來自:

1. **損耗濾波器的增益**: 確保 |H_loss(z)| <= 1 對所有頻率
2. **數值精度**: 使用 f64 可避免大部分問題
3. **回饋增益**: feedback < 1.0（bloop 使用 0.99997）

**能量監測**: 可在 debug 模式中計算總弦能量:

```
E = sum_i sum_n (buffer_i[n])^2
```

若 E 單調遞增，表示系統不穩定。

### 10.4 計算成本

假設 N=3（三弦齊奏），每個樣本的額外計算:
- 3 次延遲線讀取（已包含在基本 KS 中）
- 3 次加權乘法 + 1 次求和 + 1 次除法（計算 v_j）
- 3 次減法（計算反射波）
- 損耗濾波器（已包含在基本 KS 中）

**總增量**: 約 10 次浮點運算/樣本（相對於基本 KS 的約 5 次）

與單弦 KS 相比，3 弦耦合的總成本約為 3x（主要來自 3 條延遲線，散射矩陣的開
銷相對較小）。

### 10.5 分數延遲

三根失諧弦具有略微不同的延遲長度。使用整數延遲會導致失諧量化，可能與目標失諧
偏差。**必須使用分數延遲插值** (fractional delay interpolation):

- **線性插值**: 最簡單，但在高頻有明顯的低通效應
- **Allpass 插值**: 更精確，且不影響振幅響應
- **Lagrange 插值**: 3-5 階，優良的頻率響應

建議: 使用 **1 階 allpass 分數延遲**:

```
y[n] = a * x[n] + x[n-1] - a * y[n-1]
a = (1 - frac) / (1 + frac)
```

其中 frac 是延遲長度的小數部分。

---

## 11. 散射耦合演算法虛擬碼

### 11.1 基本演算法 (per-sample)

```
struct CoupledStrings {
    delays: [DelayLine; 3],      // 三條延遲線
    loss_filters: [OnePole; 3],  // 損耗濾波器
    Z_strings: [f64; 3],         // 弦阻抗 (通常相等)
    Z_bridge: f64,               // 琴橋阻抗
    Z_total: f64,                // = sum(Z_strings) + Z_bridge
    alpha: [f64; 3],             // = 2 * Z_i / Z_total (預計算)
    feedback: f64,               // 回饋增益 (< 1.0)
}

impl CoupledStrings {
    fn new(f0: f64, detune_cents: f64, bridge_ratio: f64) -> Self {
        // 計算三根弦的頻率
        let factor = 2.0_f64.powf(detune_cents / 1200.0);
        let freqs = [f0 / factor, f0, f0 * factor];

        // 初始化延遲線 (使用分數延遲)
        let delays = freqs.map(|f| DelayLine::new(SR / f));

        // 預計算散射參數
        let Z_s = 1.0;  // 正規化 (只有比值重要)
        let Z_b = Z_s * bridge_ratio;
        let Z_total = 3.0 * Z_s + Z_b;
        let alpha = [2.0 * Z_s / Z_total; 3];

        // ...
    }

    fn process_sample(&mut self) -> f64 {
        // 1. 讀取琴橋端入射波
        let v_in = [
            self.delays[0].read_bridge(),
            self.delays[1].read_bridge(),
            self.delays[2].read_bridge(),
        ];

        // 2. 計算接合點速度 (阻抗加權平均)
        let v_j = self.alpha[0] * v_in[0]
                + self.alpha[1] * v_in[1]
                + self.alpha[2] * v_in[2];

        // 3. 計算反射波
        let v_out = [
            v_j - v_in[0],
            v_j - v_in[1],
            v_j - v_in[2],
        ];

        // 4. 損耗濾波 + 回饋 + 寫回延遲線
        for i in 0..3 {
            let filtered = self.loss_filters[i].tick(v_out[i]);
            self.delays[i].write_bridge(filtered * self.feedback);
        }

        // 5. 輸出 = 琴橋力 (正比於入射波之和)
        v_in[0] + v_in[1] + v_in[2]
    }
}
```

### 11.2 激發

所有弦初始同相激發（模擬琴槌同時擊打）:

```
fn excite(&mut self, hammer_signal: &[f64]) {
    for i in 0..3 {
        self.delays[i].inject(hammer_signal);
    }
}
```

### 11.3 輸出信號

輸出可以選擇:
1. **sum(v_in)**: 入射波之和（正比於琴橋力，最簡單）
2. **v_j * Z_bridge**: 接合點速度乘以琴橋阻抗（更精確的輻射力）
3. **sum(v_in) - sum(v_out)**: 淨能量流入琴橋（最物理正確）

對於合成目的，選項 1 通常已足夠。

### 11.4 區塊處理最佳化

由於散射矩陣計算很輕量，可以直接在 per-sample 迴路中執行。
不需要特別的區塊最佳化。

```
fn process_block(&mut self, output: &mut [f64; BLOCK_SIZE]) {
    for i in 0..BLOCK_SIZE {
        output[i] = self.process_sample();
    }
}
```

---

## 12. 參數表

### 12.1 散射矩陣參數

| 參數 | 符號 | 典型值 | 範圍 | 單位 | 來源 |
|------|------|--------|------|------|------|
| 琴橋阻抗比 | Z_bridge/Z_string | 20 | 10-100^1 | 無量綱 | Weinreich 1977, Smith CCRMA |
| 弦數量 | N | 3 | 1-3 | - | 低音1弦, 中低音2弦, 其餘3弦 |
| 失諧量 | delta | 1.0 | 0.3-3.0 | cents | Kirk 1959, Weinreich 1977 |
| 頻率鎖定閾值 | f_lock | 0.3 | - | Hz | Weinreich (中音域) |

^1 合成用途建議 10-100；物理測量值為 250-2000（但效果不明顯，需搭配雙偏振模型）。

### 12.2 弦阻抗參數

| 音域 | Z_string (kg/s) | 典型張力 (N) | 線密度 (g/m) | 弦數 |
|------|-----------------|-------------|-------------|------|
| 最低音 (A0) | 1.5-3.0^* | 700-800 | 50-100^* | 1 |
| 低音 (A1-C2) | 1.5-2.5 | 650-750 | 4-8 | 2 |
| 中音 (C3-C5) | 1.3-1.8 | 650-700 | 3.5-5.0 | 3 |
| 高音 (C6-C8) | 1.0-1.4 | 500-600 | 2.0-3.5 | 3 |

^* 低音纏繞弦的線密度遠大於裸鋼弦。

### 12.3 琴橋阻抗參數

| 頻率範圍 | Z_bridge (kg/s) | 測量來源 |
|----------|----------------|---------|
| 100-200 Hz | 800-1200 | Wogram 1980, Giordano 1998 |
| 200-1000 Hz | 500-800 | Conklin 1996, Ege & Boutillon 2010 |
| 1-5 kHz | 200-500 | Giordano 1998 |
| > 5 kHz | 50-200 | Ege & Boutillon 2010 |

### 12.4 雙重衰減參數

| 音域 | 前期音衰減 (dB/s) | 餘音衰減 (dB/s) | 前期音持續 (s) | T60 (s) |
|------|------------------|----------------|--------------|---------|
| 低音 | 3-5 | 0.5-1.0 | 2-4 | 20-30 |
| 中低音 | 6-10 | 1.0-2.0 | 1-2 | 10-15 |
| 中音 | 8-15 | 1.5-3.0 | 0.5-1.5 | 6-12 |
| 高音 | 15-30 | 3-8 | 0.2-0.5 | 2-4 |
| 極高音 | > 30 | > 10 | < 0.2 | 1-2 |

### 12.5 bloop 建議預設值

| 參數 | 常數名 | 建議值 | 備註 |
|------|--------|--------|------|
| 琴橋阻抗比 | BRIDGE_IMPEDANCE_RATIO | 20.0 | 現有原型值，合理 |
| 基本失諧 (中音) | UNISON_DETUNE_CENTS | 1.0 | 現有值 0.5 偏小，建議 0.8-1.5 |
| 低音失諧 | BASS_DETUNE_CENTS | 0.5 | 低音弦需較小失諧 |
| 高音失諧 | TREBLE_DETUNE_CENTS | 2.0 | 高音弦可用較大失諧 |
| 回饋增益 | STRING_FEEDBACK | 0.99997 | 現有值，合理 |
| 損耗係數 | LOSS_COEFF | 0.14 | 中音區; 可依音域調整 |
| 弦數量 (低音) | N_STRINGS_BASS | 1-2 | A0-B1: 1弦, C2-B2: 2弦 |
| 弦數量 (其餘) | N_STRINGS | 3 | C3 以上: 3弦 |

---

## 13. 與現有原型的對照

### 13.1 prototypes/03_coupled_strings/scattering_matrix.py

現有原型正確實作了核心散射矩陣公式:

```python
S = I - (2 / Z_total) * Z_col @ ones_row
```

驗證:
- 公式與 Weinreich 1977 和 Smith (CCRMA) 的推導一致
- Z_total = sum(Z_strings) + Z_bridge 正確
- 對角/非對角元素的物理意義清楚

### 13.2 prototypes/03_coupled_strings/dual_decay_demo.py

現有原型展示了雙重衰減效果。觀察:
- 使用 1.5 cents 失諧（Bloop piano.rs 的值）
- BRIDGE_IMPEDANCE_RATIO = 20
- 前期音/餘音轉換點設為 1.5 秒

### 13.3 prototypes/common/physics_constants.py 的改進建議

1. **BRIDGE_IMPEDANCE_RATIO = 20.0**: 合理的合成用值。如果需要更物理正確的行為
   ，可考慮改為頻率依賴的阻抗比。

2. **UNISON_DETUNE_CENTS = 0.5**: 偏小。建議改為 0.8-1.0 cents 以獲得更明顯的
   雙重衰減效果。但 dual_decay_demo.py 已經手動覆蓋為 1.5 cents。

3. **缺少音域相關的失諧表**: 建議添加 `DETUNE_BY_REGISTER` 字典。

---

## 14. 關鍵洞見與 bloop 實作建議

### 14.1 核心洞見

1. **散射矩陣是正確的物理框架**: 現有原型已經實作了正確的公式。Rust 實作只需
   翻譯 Python 代碼。

2. **接合點速度法比矩陣乘法更高效**: 不需存儲 3x3 矩陣，只需存儲 alpha 權重
   向量 (3 個值) 和 Z_total。

3. **失諧量是最重要的調音參數**: 它直接控制前期音到餘音的轉換速度。應做為
   instrument parameter 暴露給使用者。

4. **琴橋阻抗比控制整體衰減**: 較小的比值 = 更短的延音但更明顯的雙重衰減。
   目前的 20.0 是合理的合成用值。

5. **穩定性是免費的**: 散射接合天然保證被動性，只要阻抗值為正。不需額外的穩定
   性措施。

### 14.2 Rust 實作建議

**新節點: `ScatteringJunction`**

```
位置: src/dsp/graph/nodes/scattering_junction.rs
功能: N 路散射接合（N = 1-3）
介面: process_one(&mut self, inputs: &[f64; 3]) -> (reflected: [f64; 3], bridge_out: f64)
```

**鋼琴修改: `src/synth/piano.rs`**

```
目前: 3 個獨立 KS 延遲線 + 混合
改為: 3 個 KS 延遲線 + ScatteringJunction 耦合
```

**關鍵設計決策**:
- 散射接合放在 per-sample 迴路中（process_one）
- 不需要 Vec 分配（固定 3 路）
- alpha 權重可在 note_on 時預計算
- 失諧量可依音符高度自動調整

### 14.3 參數設計

建議暴露的 instrument parameters:

| 參數 | 名稱 | 預設 | 範圍 | 說明 |
|------|------|------|------|------|
| bridge_coupling | Bridge Coupling | 20.0 | 5-200 | Z_bridge/Z_string 比值 |
| detune_cents | String Detune | 1.0 | 0.1-5.0 | 齊奏弦失諧量 (cents) |
| n_strings | Unison Strings | 3 | 1-3 | 齊奏弦數量 |

### 14.4 實作優先順序

1. **ScatteringJunction 節點**: 使用接合點速度法，固定 3 路
2. **整合到 Piano**: 替換現有的獨立混合邏輯
3. **音域相關失諧**: 高音區更大失諧
4. **（可選）頻率依賴琴橋阻抗**: 用一階 IIR 近似
5. **（可選）雙偏振**: 每弦兩條延遲線

---

## 15. 參考文獻

### 核心文獻

1. **Weinreich, G.** (1977). "Coupled piano strings." *Journal of the Acoustical Society of America*, 62(6), 1474-1484.
   - 奠基性論文，建立耦合弦理論和雙重衰減分析

2. **Weinreich, G.** (1979). "The coupled motion of piano strings." In *Five Lectures on the Acoustics of the Piano*, Royal Swedish Academy of Music.
   - https://www.speech.kth.se/music/5_lectures/weinreic/strings.html
   - 更完整的講義版本，包含實驗數據和雙偏振討論

3. **Nakamura, I.** (1989). "Fundamental theory and computer simulation of the decay characteristics of piano sound." *Journal of the Acoustical Society of Japan (E)*, 10(5), 289-297.
   - 等效電路模型，電腦模擬驗證雙重衰減

### 琴橋阻抗測量

4. **Wogram, K.** (1980). "The strings and the soundboard." In *Five Lectures on the Acoustics of the Piano*, Royal Swedish Academy of Music.
   - https://www.speech.kth.se/music/5_lectures/wogram/impedance.html
   - 早期琴橋阻抗測量

5. **Conklin, H.A. Jr.** (1996). "Piano design factors—their influence on tone and acoustical performance." In *Five Lectures on the Acoustics of the Piano*.
   - https://www.speech.kth.se/music/5_lectures/conklin/strings.html
   - 鋼琴設計參數

6. **Giordano, N.** (1998). "Mechanical impedance of a piano soundboard." *Journal of the Acoustical Society of America*, 103(4), 2128-2133.
   - 完整的音板阻抗測量 (50-10000 Hz)

7. **Ege, K. & Boutillon, X.** (2010). "Synthetic description of the piano soundboard mechanical mobility." ISMA 2010.
   - https://hal.science/hal-00558193
   - 合成阻抗模型

### DSP 實作

8. **Smith, J.O. III.** "Physical Audio Signal Processing." Online textbook, CCRMA, Stanford.
   - https://ccrma.stanford.edu/~jos/pasp/Coupled_Strings.html
   - https://ccrma.stanford.edu/~jos/pasp/String_Coupling_Effects.html
   - 數位波導中的散射接合理論

9. **Smith, J.O. III.** "Aspects of Digital Waveguide Networks for Acoustic Modeling Applications."
   - https://ccrma.stanford.edu/~jos/wgj/Example_Bridge_Coupling_Piano.html
   - 鋼琴琴橋耦合的具體範例

10. **Faust, J.** "String Coupling in Piano Synthesis." Stanford project.
    - https://sites.google.com/site/julianfaust/projects/coupled-piano-strings
    - Faust 語言的耦合弦實作

### 鋼琴弦物理模型

11. **Chaigne, A. & Askenfelt, A.** (1994). "Numerical simulations of piano strings. I & II." *JASA*, 95(2), 1112-1118 and 95(3), 1631-1640.
    - 有限差分物理模型，完整參數表

12. **Fletcher, N.H. & Rossing, T.D.** (1998). *The Physics of Musical Instruments*. 2nd ed. Springer.
    - 弦樂器物理學的標準教科書

13. **Bank, B. & Sujbert, L.** (2005). "Generation of longitudinal vibrations in piano strings: from physics to sound synthesis." *JASA*, 117(4), 2268-2278.
    - 縱波耦合和幻影泛音

### 能量守恆數值方法

14. **Chabassier, J. & Joly, P.** (2010). "Energy preserving schemes for nonlinear Hamiltonian systems of wave equations." *Computer Methods in Applied Mechanics and Engineering*, 199(45-48), 2779-2795.
    - 非線性弦振動的能量守恆數值格式

15. **Chabassier, J., Chaigne, A. & Joly, P.** (2013). "Modeling and simulation of a grand piano." *JASA*, 134(1), 648-665.
    - 完整的鋼琴物理模型（弦+音板+腔體）

### 雙重衰減的一般理論

16. **Woodhouse, J.** (2021). "A necessary condition for double-decay envelopes in stringed instruments." *JASA*, 150(6), 4375-4384.
    - https://pubs.aip.org/asa/jasa/article/150/6/4375/994397
    - 雙重衰減的必要條件，推廣到所有弦樂器

17. **Cheng, T., Dixon, S. & Mauch, M.** (2015). "Modelling the decay of piano sounds." ICASSP 2015.
    - https://www.eecs.qmul.ac.uk/~simond/pub/2015/ChengDixonMauch-ICASSP2015-Decay.pdf
    - 鋼琴衰減的統計建模

### 線上資源

18. **Euphonics** - "Multiple strings and double decays"
    - https://euphonics.org/7-3-multiple-strings-and-double-decays/
    - Woodhouse 的科普解說

19. **Euphonics** - "Parameter values for piano simulations"
    - https://euphonics.org/12-2-1-parameter-values-for-piano-simulations/
    - 完整的鋼琴模擬參數表
