# 03 — 剛性弦數位波導模型與頻率相關損耗濾波器

> 研究日期：2026-03-07
> 目標：為 bloop 鋼琴/弦樂器物理建模提供理論基礎

---

## 目錄

1. [剛性弦偏微分方程](#1-剛性弦偏微分方程)
2. [非諧波係數 B](#2-非諧波係數-b)
3. [數位波導基本架構](#3-數位波導基本架構)
4. [全通色散濾波器設計](#4-全通色散濾波器設計)
5. [頻率相關損耗機制](#5-頻率相關損耗機制)
6. [損耗濾波器設計](#6-損耗濾波器設計)
7. [鋼琴弦參數表](#7-鋼琴弦參數表)
8. [演算法虛擬碼](#8-演算法虛擬碼)
9. [DSP 實作要點](#9-dsp-實作要點)
10. [參考文獻](#10-參考文獻)

---

## 1. 剛性弦偏微分方程

### 1.1 理想弦波動方程

理想（無剛性）弦的振動由經典波動方程描述：

```
d^2 y / dt^2 = c^2 * d^2 y / dx^2
```

其中 `c = sqrt(T / rho_L)` 為橫波傳播速度（`T` = 張力，`rho_L` = 線密度 kg/m）。此方程的解為無色散行進波：所有頻率的波以相同速度傳播，因此泛音精確地為基頻的整數倍 `f_n = n * f_1`。

### 1.2 加入剛性項

真實弦材具有彈性模量，抵抗彎曲。將 Euler-Bernoulli 梁方程的四階項加入波動方程，得到**剛性弦方程**：

```
d^2 y / dt^2 = c^2 * d^2 y / dx^2  -  kappa^2 * d^4 y / dx^4
```

其中：

| 符號 | 意義 | 單位 |
|------|------|------|
| `y(x,t)` | 弦在位置 x、時間 t 的橫向位移 | m |
| `c` | 橫波速度 = `sqrt(T / rho_L)` | m/s |
| `kappa` | 剛性係數 = `sqrt(E * I / rho_L)` | m^2/s |
| `E` | 楊氏模量 | Pa (N/m^2) |
| `I` | 截面慣性矩 = `pi * d^4 / 64`（圓截面） | m^4 |
| `T` | 弦張力 | N |
| `rho_L` | 線密度 | kg/m |

**物理意義**：`c^2 * d^2y/dx^2` 項來自張力的恢復力（wave-like），而 `-kappa^2 * d^4y/dx^4` 項來自材料抵抗彎曲的恢復力（beam-like）。兩者競爭的結果是**色散**：不同頻率的波以不同速度傳播。

### 1.3 加入阻尼項（完整模型）

Chaigne & Askenfelt (1994) 和 Bensa et al. (2003) 使用的完整鋼琴弦方程：

```
d^2 y / dt^2 = c^2 * d^2 y / dx^2
             - kappa^2 * d^4 y / dx^4
             - 2 * b1 * dy/dt
             - 2 * b2 * d^3 y / (dt * dx^2)
```

新增的阻尼項：

| 項 | 物理來源 | 頻率特性 |
|----|----------|----------|
| `-2 * b1 * dy/dt` | 空氣阻力、支撐點摩擦 | 頻率無關（常數阻尼） |
| `-2 * b2 * d^3y/(dt * dx^2)` | 弦內部摩擦（分子間作用力） | 頻率相關（高頻衰減更快） |

`b1` 的單位是 `1/s`，`b2` 的單位是 `m^2/s`。

### 1.4 色散關係

假設解的形式 `y(x,t) = exp(j(omega*t - k*x))`，代入無阻尼剛性弦方程得色散關係：

```
omega^2 = c^2 * k^2 + kappa^2 * k^4
```

其中 `k = n * pi / L`（第 n 個模態的波數）。代入並整理得到**泛音頻率**：

```
f_n = n * f_1 * sqrt(1 + B * n^2)
```

這就是著名的**非諧波頻率公式**。

---

## 2. 非諧波係數 B

### 2.1 定義與推導

非諧波係數 B 是一個無因次數，描述弦剛性對泛音頻率的偏移程度：

```
B = pi^2 * E * I / (T * L^2)
```

對於圓截面鋼弦（截面慣性矩 `I = pi * d^4 / 64`）：

```
B = pi^3 * E * d^4 / (64 * T * L^2)
```

其中：
- `E` = 楊氏模量（鋼琴弦鋼絲：約 200-210 GPa）
- `d` = 弦直徑（m）
- `T` = 弦張力（N）
- `L` = 有效振動長度（m）

### 2.2 物理意義

- **B = 0**：理想弦，泛音完美諧和
- **B > 0**：泛音偏高，偏移量隨 n^2 增長
  - 第 2 泛音偏移約 `1 + 4B` 倍
  - 第 10 泛音偏移約 `1 + 100B` 倍
- 人耳可感知的非諧波閾值：B > 10^-5 時開始可聞

### 2.3 影響 B 值的因素

```
B ∝ d^4 / (T * L^2)
```

| 因素 | 效果 | 設計考量 |
|------|------|----------|
| 弦直徑 d 增加 | B 急劇增大（四次方） | 低音弦用銅纏繞增加質量而非增加直徑 |
| 弦長 L 增加 | B 減小（二次方反比） | 這是為何三角鋼琴比直立鋼琴音色更好的原因之一 |
| 張力 T 增加 | B 減小 | 但張力受琴架強度限制（總張力約 18-20 噸） |

### 2.4 鋼琴各音域 B 值典型範圍

| 音域 | MIDI 範圍 | f_1 (Hz) | B 值典型範圍 | 說明 |
|------|-----------|-----------|-------------|------|
| 最低音 (A0-B1) | 21-35 | 27-62 | 10^-4 ~ 10^-3 | 銅纏繞弦，長且重 |
| 低音 (C2-B2) | 36-47 | 65-123 | 5x10^-5 ~ 5x10^-4 | 銅纏繞弦或裸鋼弦過渡 |
| 中低音 (C3-B3) | 48-59 | 131-247 | 10^-5 ~ 10^-4 | 裸鋼弦，中等長度 |
| 中音 (C4-B4) | 60-71 | 262-494 | 5x10^-5 ~ 3x10^-4 | 裸鋼弦 |
| 中高音 (C5-B5) | 72-83 | 523-988 | 10^-4 ~ 10^-3 | 弦漸短，直徑相對增大 |
| 高音 (C6-B6) | 84-95 | 1047-1976 | 10^-3 ~ 10^-2 | 短弦，高 B |
| 最高音 (C7-C8) | 96-108 | 2093-4186 | 10^-2 ~ 0.1+ | 極短弦，非諧波性顯著 |

**注意**：直立鋼琴的低音弦因長度受限，B 值可能比三角鋼琴高 2-5 倍。上表數據基於標準三角鋼琴（~1.8m）。

**來源**：Fletcher & Rossing 1998 Ch.12, Conklin 1996, Young 1952 測量數據整理。

---

## 3. 數位波導基本架構

### 3.1 原理

數位波導（Digital Waveguide, DWG）基於 d'Alembert 行進波解。波動方程的通解為：

```
y(x,t) = y_+(t - x/c) + y_-(t + x/c)
```

即兩個方向相反的行進波之和。在離散域中，每個行進波用一條**延遲線**（delay line）表示。

### 3.2 基本弦模型結構

```
       ┌─────────────────────────────────────────┐
       │         Delay Line (N/2 samples)         │
  ──>──┤  y+ (rightward traveling wave)           ├──>──┐
       └─────────────────────────────────────────┘     │
                                                        │
       ┌──────────┐    ┌──────────┐                     │
       │ Loss     │<───│ Dispersion│<───────────────────┘
       │ Filter   │    │ Filter    │
       │ H_l(z)   │    │ H_d(z)   │
       └────┬─────┘    └──────────┘
            │
       ┌────v────────────────────────────────────┐
       │         Delay Line (N/2 samples)         │
  ──<──┤  y- (leftward traveling wave)            ├──<──┐
       └─────────────────────────────────────────┘     │
                                                        │
       ┌──────────┐    ┌──────────┐                     │
       │ Loss     │<───│ Dispersion│<───────────────────┘
       │ Filter   │    │ Filter    │
       │ H_l(z)   │    │ H_d(z)   │
       └──────────┘    └──────────┘
```

**簡化結構**（常見實作）：將兩條延遲線合併為一條長 N 的延遲線，終端反射濾波器放在回授迴路中：

```
               excitation
                   │
                   v
  ┌──> [Delay Line, N samples] ──>──┐
  │                                  │
  │    ┌──────────┐                  │
  └────┤ Loop     │<─────────────────┘
       │ Filter   │
       │ H(z)     │
       └──────────┘
           │
           v
        output
```

其中 **Loop Filter** `H(z) = H_l(z) * H_d(z)` 結合了損耗濾波器和色散濾波器。

### 3.3 延遲線長度

基頻 f_0 對應的延遲線總長度 N：

```
N = f_s / f_0
```

其中 `f_s` = 取樣率（如 44100 Hz）。例如 A4 (440 Hz) 的 N = 44100/440 = 100.23 個樣本。

需要**分數延遲**（fractional delay）來精確調音，通常用 allpass 內插器（如 Thiran allpass）實現。

### 3.4 與 Karplus-Strong 的關係

Karplus-Strong (KS) 演算法是最簡單的數位波導，其回授濾波器為簡單平均（`H(z) = (1 + z^-1) / 2`），等價於一階低通。KS 的限制：
- 無法控制個別泛音衰減率
- 無法模擬色散（非諧波性）
- 無法模擬頻率相關的複雜阻尼曲線

---

## 4. 全通色散濾波器設計

### 4.1 目標

色散濾波器的目標是讓波導迴路中第 n 個泛音的**有效延遲**與剛性弦的非諧波頻率匹配。

不帶色散時，波導的第 n 個泛音頻率為 `n * f_1`。帶色散後，目標頻率為：

```
f_n^target = n * f_1 * sqrt(1 + B * n^2)
```

色散濾波器必須是**全通**（allpass）的，因為它只改變相位（延遲），不改變振幅（衰減由損耗濾波器負責）。

### 4.2 目標群延遲推導

波導迴路的總延遲必須使得第 n 個泛音恰好產生建設性干涉。對於第 n 個泛音，所需的迴路總延遲（樣本數）為：

```
D_total(n) = f_s / f_n^target = f_s / (n * f_1 * sqrt(1 + B * n^2))
```

延遲線提供固定延遲 `N_int`（整數樣本），因此色散濾波器需要提供的額外群延遲為：

```
D_disp(f_n) = D_total(n) - N_int
```

在頻率域中，色散濾波器的群延遲為 `tau_d(f)` 樣本，需在 `f = f_n = n * f_1` 處等於 `D_disp(f_n)`。

### 4.3 方法一：一階全通級聯（Rauhala & Valimaki 2006）

**基本想法**：使用 M 個一階全通濾波器級聯，每個濾波器的係數由 Thiran 分數延遲公式的封閉解給出。

一階全通濾波器的傳遞函數：

```
A_k(z) = (a_k + z^-1) / (1 + a_k * z^-1)
```

其群延遲在 DC（f=0）處為：

```
tau_k(0) = (1 - a_k) / (1 + a_k)
```

級聯 M 個後，總群延遲在各頻率處為各個群延遲之和。

**Thiran 分數延遲公式**（一階）：

```
a_k = (1 - D_k) / (1 + D_k)
```

其中 `D_k` 為第 k 個 section 的目標群延遲（樣本數）。

**設計步驟**：

1. 計算各泛音的目標色散延遲 `D_disp(n)` for n = 1, 2, ..., N_partials
2. 將總目標色散延遲分配給 M 個 section
3. 每個 section 的係數由 `a_k = (1 - D_k) / (1 + D_k)` 得出
4. 穩定性要求：`|a_k| < 1`，即 `D_k > 0`

**優點**：封閉公式、易於調參、計算效率高
**缺點**：低頻精度較差（群延遲面積小），高階時需要更多 section

### 4.4 方法二：群延遲面積法（Abel, Valimaki & Smith 2010）

**核心觀察**：一個一階全通（pole-zero pair）貢獻的群延遲面積恰好為 2*pi（在 0 到 pi 的正規化頻率範圍內）。因此，濾波器階數 M 與目標群延遲的總面積直接相關。

**設計演算法**：

1. 計算目標群延遲曲線 `tau_target(f)`
2. 計算總面積 `A = integral(tau_target(f), 0, f_s/2)`
3. 所需濾波器階數 `M = round(A / (2*pi))`
4. 將頻率軸分割為 M 個區間，每個區間的群延遲面積為 2*pi
5. 對每個區間，找到最佳 pole 位置（radial frequency + pole radius）
6. pole frequency 是使面積函數達到 `(2k-1)*pi` 的頻率
7. pole radius 由平滑參數 beta 控制

**極點頻率的解**為四次多項式的根，但可用高效近似：

```
omega_k ≈ omega 處使得 integral(tau_target, 0, omega_k) = (2k-1) * pi
```

**優點**：數值穩定、可達任意精度（增加階數即可）、適合高 B 值
**缺點**：實作較複雜、需要數值積分

### 4.5 各音域所需全通階數

全通濾波器的階數取決於 B 值和目標精度。Abel et al. (2010) 的結果：

| 音域 | B 值範圍 | 所需全通階數 M | 說明 |
|------|----------|---------------|------|
| 最低音 (A0-B1) | 10^-4 ~ 10^-3 | 2-4 | B 小但泛音密集 |
| 低音 (C2-B2) | 5x10^-5 ~ 5x10^-4 | 2-4 | |
| 中音 (C3-B4) | 10^-5 ~ 3x10^-4 | 2-6 | 中等需求 |
| 中高音 (C5-B5) | 10^-4 ~ 10^-3 | 4-8 | B 增加 |
| 高音 (C6-C8) | 10^-3 ~ 0.1 | 6-16+ | B 大，需要高階 |

**經驗法則**：用 8 個二階全通（= 16 階）可以正確調諧大部分鋼琴弦的前數十個泛音。對於低音弦（B 小），4 個一階全通通常足夠。

---

## 5. 頻率相關損耗機制

### 5.1 真實弦的阻尼來源

真實鋼琴弦的能量損耗來自多個物理機制，每個機制有不同的頻率特性。

#### (a) 空氣阻力（Air Damping）

弦在空氣中振動產生的黏滯阻力。

- **頻率特性**：近似頻率無關（常數衰減率）
- **物理模型**：`tau_air^-1 = b_1`（常數）
- **主導範圍**：低頻（< 100 Hz），此時其他機制較弱
- **典型值**：`b_1 ≈ 0.5 ~ 2.0 s^-1`

#### (b) 弦內部摩擦（Internal Friction / Viscoelastic Damping）

弦材料在反覆變形中因分子間摩擦而耗散能量。

- **頻率特性**：與 `omega^2 = (2*pi*f)^2` 成正比
- **物理模型**：`tau_internal^-1 = b_2 * (2*pi*f_n)^2`
- **主導範圍**：高頻（> 1 kHz），這是高頻泛音快速衰減的主要原因
- **典型值**：`b_2 ≈ 10^-5 ~ 10^-4 s`

對於纏繞弦（低音弦），纏繞層之間的摩擦額外增加了此項的影響。

#### (c) 琴碼/音板耦合損耗（Bridge/Soundboard Coupling）

弦的振動能量通過琴碼傳遞到音板。

- **頻率特性**：複雜，取決於音板的模態（共振頻率處損耗大）
- **效果**：在音板共振頻率處造成額外衰減峰值
- **數位波導中的處理**：通常不在弦模型的損耗濾波器中處理，而是由弦-板耦合模型另外處理（如 scattering junction）

#### (d) 熱彈性阻尼（Thermoelastic Damping）

弦振動產生的局部壓縮/拉伸導致溫度梯度，進而產生不可逆熱流。

- **頻率特性**：在特定頻率範圍內有峰值
- **影響**：對鋼琴弦而言為次要效應，通常可忽略
- **在極細弦（如高音區）中可能較為顯著

### 5.2 綜合衰減模型

Chaigne & Askenfelt (1994) 的模型將各機制合併為雙參數阻尼：

```
tau_n^-1 = b_1 + b_2 * (2 * pi * f_n)^2
```

即第 n 個泛音的**衰減時間常數** `tau_n`（秒）。`T60_n`（衰減 60 dB 的時間）與 `tau_n` 的關係為：

```
T60_n = 6.91 * tau_n = 6.91 / (b_1 + b_2 * (2 * pi * f_n)^2)
```

（因為 `exp(-6.91) ≈ 10^-3`，即 -60 dB）

**物理圖像**：

- **低頻**：`b_1` 主導 => `T60 ≈ 6.91 / b_1`（長衰減）
- **高頻**：`b_2 * omega^2` 主導 => `T60 ≈ 6.91 / (b_2 * omega^2)`（短衰減，與 `1/f^2` 成正比）
- **交叉頻率**：`f_cross = sqrt(b_1 / b_2) / (2*pi)`

### 5.3 為何 OnePole 不夠用

傳統 Karplus-Strong 和簡單數位波導使用**一階低通**（OnePole）作為損耗濾波器：

```
H_onepole(z) = (1 - g) / (1 - g * z^-1)
```

其振幅響應 `|H(f)|` 近似 `1/(1 + f/f_c)` 的形式，意味著衰減率大致與 `f` 的一次方成正比（**1/f 衰減**）。

然而，真實弦的阻尼與 `f^2` 成正比（1/f^2 衰減）。這導致：

| | OnePole (1/f) | 真實弦 (1/f^2) |
|---|---|---|
| 低頻衰減 | 過多 | 少（長 sustain） |
| 中頻衰減 | 近似正確 | |
| 高頻衰減 | 不夠 | 非常快 |
| 聽感 | 悶、假、缺乏高頻「金屬感」 | 有 attack 亮度但迅速消退 |

**結論**：需要至少二階（biquad）濾波器才能正確匹配 `1/f^2` 的衰減曲線。

---

## 6. 損耗濾波器設計

### 6.1 目標增益

在數位波導中，損耗濾波器 `H_l(z)` 位於回授迴路中。信號每繞一圈迴路（period = `1/f_0`），振幅乘以 `|H_l(e^{j*omega_n})|`。

設第 n 個泛音的目標衰減時間常數為 `tau_n`（秒），則每個迴路的目標增益為：

```
g_n = exp(-1 / (f_0 * tau_n))
```

或用 T60 表示：

```
g_n = exp(-6.91 / (f_0 * T60_n))
```

等價地，用 dB/s 表示的衰減率 `alpha_n`（dB/s）：

```
g_n = 10^(-alpha_n / (20 * f_0))
```

### 6.2 從物理參數計算目標增益曲線

給定 `b_1` 和 `b_2`：

```
步驟 1：對於第 n 個泛音（n = 1, 2, ..., N_partials）：
  f_n = n * f_1 * sqrt(1 + B * n^2)     // 考慮非諧波性
  tau_n = 1 / (b_1 + b_2 * (2*pi*f_n)^2)
  g_n = exp(-1 / (f_0 * tau_n))

步驟 2：g_n 即為損耗濾波器在 omega_n = 2*pi*f_n/f_s 處的目標振幅
```

### 6.3 方法一：Biquad 損耗濾波器（Bank 2003 / Bensa 2003）

用一個二階 IIR 濾波器（biquad）匹配目標增益曲線。

**一般形式**：

```
H_l(z) = (b0 + b1_z * z^-1 + b2_z * z^-2) / (1 + a1 * z^-1 + a2 * z^-2)
```

**設計方法（加權最小平方法）**：

1. 構建目標增益向量：`G = [g_1, g_2, ..., g_N]^T`
2. 構建頻率點向量：`omega = [omega_1, omega_2, ..., omega_N]^T`
3. 最小化加權誤差：`min sum_n w_n * (|H_l(e^{j*omega_n})| - g_n)^2`

**Bank & Valimaki (2003) 的改進**：

在 T60 域而非增益域進行設計，因為 T60 是感知上更有意義的量：

```
T60_n = -6.91 / (f_0 * ln(|H_l(e^{j*omega_n})|))
```

加權函數基於 T60 誤差的一階 Taylor 展開：

```
w_n = 1 / (f_0 * g_n * tau_n^2)
```

這確保短衰減的泛音（高頻）和長衰減的泛音（低頻）獲得同等重視。

### 6.4 方法二：OnePole + 稀疏 FIR（Multi-Ripple，Bank 2005）

**結構**：

```
H_mr(z) = H_onepole(z) * H_fir(z)
```

其中：
- `H_onepole(z) = (1-g)/(1 - g*z^-1)`：捕捉大致的衰減趨勢
- `H_fir(z) = 1 + c_1*z^-K + c_2*z^-2K + ...`：稀疏 FIR 修正細節

**優點**：計算量接近 OnePole，但精度接近高階 IIR。

### 6.5 從測量數據擬合 b_1, b_2

若有 T60 測量數據（每個泛音的衰減時間），可以擬合 `b_1` 和 `b_2`：

```
1 / tau_n = b_1 + b_2 * (2*pi*f_n)^2

令 x_n = (2*pi*f_n)^2, y_n = 1/tau_n，則：
y_n = b_1 + b_2 * x_n

這是標準的線性回歸問題。用最小平方法：

b_2 = (N * sum(x*y) - sum(x)*sum(y)) / (N * sum(x^2) - (sum(x))^2)
b_1 = (sum(y) - b_2 * sum(x)) / N
```

---

## 7. 鋼琴弦參數表

### 7.1 弦物理參數

以下數據綜合自 Chaigne & Askenfelt 1994, Bensa et al. 2003, Conklin 1996, 和 Euphonics/Woodhouse 測量。E = 200-210 GPa, rho_steel = 7850 kg/m^3。

| 音符 | f_0 (Hz) | L (m) | d_core (mm) | T (N) | 纏繞 | B | 弦數 |
|------|----------|-------|-------------|-------|------|---|------|
| A0 (21) | 27.5 | 2.03* | 1.0 | ~700 | 雙銅 | ~3x10^-4 | 1 |
| C1 (24) | 32.7 | 1.95* | 1.0 | ~700 | 雙銅 | ~2x10^-4 | 1 |
| C2 (36) | 65.4 | 1.52 | 0.93 | ~680 | 單銅 | ~1x10^-4 | 2 |
| C3 (48) | 130.8 | 0.98 | 0.93 | ~700 | 裸鋼 | ~8x10^-5 | 3 |
| C4 (60) | 261.6 | 0.665 | 1.00 | ~780 | 裸鋼 | ~1.2x10^-4 | 3 |
| C5 (72) | 523.3 | 0.373 | 0.93 | ~700 | 裸鋼 | ~4x10^-4 | 3 |
| C6 (84) | 1046.5 | 0.198 | 0.87 | ~600 | 裸鋼 | ~2x10^-3 | 3 |
| C7 (96) | 2093.0 | 0.102 | 0.83 | ~500 | 裸鋼 | ~1x10^-2 | 3 |
| C8 (108) | 4186.0 | 0.051 | 0.79 | ~400 | 裸鋼 | ~0.1 | 3 |

\*低音弦長度為三角鋼琴（~2.7m 型）的數值。直立鋼琴約為 60-70% 長度。

**注意**：纏繞弦的有效線密度比裸鋼弦高很多（纏繞銅的質量），因此儘管 d_core 不大，實際 f_0 仍然低。B 值主要由鋼芯直徑決定（銅纏繞不增加剛性）。

### 7.2 阻尼參數

以下為 Chaigne & Askenfelt (1994) 和 Bensa et al. (2003) 基於實測的阻尼參數：

| 音域 | b_1 (1/s) | b_2 (s) | f_cross (Hz) | T60_fundamental (s) |
|------|-----------|---------|---------------|---------------------|
| 最低音 (A0) | 0.5 | 2.0x10^-5 | ~112 | ~14 |
| 低音 (C2) | 0.8 | 3.0x10^-5 | ~92 | ~8.6 |
| 中低音 (C3) | 1.0 | 5.0x10^-5 | ~71 | ~6.9 |
| 中音 (C4) | 1.1 | 8.0x10^-5 | ~59 | ~6.3 |
| 中高音 (C5) | 1.2 | 1.0x10^-4 | ~55 | ~5.8 |
| 高音 (C6) | 1.5 | 2.0x10^-4 | ~44 | ~4.6 |
| 最高音 (C7) | 2.0 | 5.0x10^-4 | ~32 | ~3.5 |

說明：
- `f_cross = sqrt(b_1/b_2) / (2*pi)` = 空氣阻尼和內部摩擦等量的交叉頻率
- `T60_fundamental = 6.91 / b_1`（低頻由 b_1 主導）
- 上述 T60 為弦自身衰減，不含音板耦合和雙衰減效應
- 真實鋼琴的聽感 T60 因三弦齊奏的雙衰減而更複雜（prompt sound 快衰減 + aftersound 慢衰減）

### 7.3 各泛音衰減時間示例（C4 = 261.6 Hz）

用 `b_1 = 1.1`, `b_2 = 8.0x10^-5` 計算 C4 的各泛音 T60：

| 泛音 n | f_n (Hz) | tau_n (s) | T60_n (s) | 說明 |
|--------|----------|-----------|-----------|------|
| 1 | 261.6 | 0.88 | 6.1 | 基頻 |
| 2 | 523.3 | 0.74 | 5.1 | |
| 3 | 784.9 | 0.57 | 3.9 | |
| 5 | 1308 | 0.30 | 2.1 | |
| 8 | 2093 | 0.14 | 0.96 | |
| 10 | 2616 | 0.095 | 0.66 | |
| 15 | 3925 | 0.047 | 0.32 | |
| 20 | 5233 | 0.028 | 0.19 | 高頻快速衰減 |

可以看到：基頻 T60 約 6 秒，而第 20 泛音只有 0.19 秒。這個 30 倍的差距是 OnePole 無法正確模擬的。

---

## 8. 演算法虛擬碼

### 8.1 全通色散濾波器設計（一階級聯法）

```
function design_dispersion_filter(f0, B, fs, M):
    // 輸入：
    //   f0    = 基頻 (Hz)
    //   B     = 非諧波係數
    //   fs    = 取樣率 (Hz)
    //   M     = 全通級聯階數
    // 輸出：
    //   a[1..M] = 各一階全通的係數

    // 步驟 1：計算整數延遲（考慮色散濾波器群延遲的微調留給分數延遲處理）
    N_total = fs / f0
    N_int = floor(N_total)   // 延遲線長度（整數部分）

    // 步驟 2：計算各泛音的目標延遲偏移
    for n = 1 to N_partials:
        f_n = n * f0 * sqrt(1 + B * n^2)
        D_total_n = fs / f_n
        D_disp_n = D_total_n - N_int    // 色散濾波器需提供的額外延遲

    // 步驟 3：使用群延遲面積法決定各 section 的參數
    // 計算目標群延遲曲線 tau_target(f) 在 [0, fs/2] 上的面積
    // area = integral of tau_target from 0 to fs/2
    // M_needed = round(area / (2*pi))

    // 步驟 4：分配面積給各 section
    // 將 [0, fs/2] 分為 M 個區間，每個區間的群延遲面積 = 2*pi
    // 每個區間的中心頻率即為該 section 的 pole frequency

    // 步驟 5：計算各 section 的全通係數
    for k = 1 to M:
        // 簡化版（Thiran 近似）：
        D_k = D_disp(f_center_k) / M   // 平均分配
        a[k] = (1 - D_k) / (1 + D_k)

        // 進階版（Abel 2010）：
        // 找到使累積面積 = (2k-1)*pi 的 pole frequency omega_k
        // 由平滑參數 beta 決定 pole radius r_k
        // a[k] 由 (omega_k, r_k) 得出

    return a[1..M]
```

### 8.2 Biquad 損耗濾波器設計

```
function design_loss_filter(f0, b1, b2, B, fs):
    // 輸入：
    //   f0    = 基頻 (Hz)
    //   b1    = 頻率無關阻尼 (1/s)
    //   b2    = 頻率相關阻尼 (s)
    //   B     = 非諧波係數
    //   fs    = 取樣率 (Hz)
    // 輸出：
    //   biquad 係數 [b0, b1_z, b2_z, a1, a2]

    // 步驟 1：計算各泛音的目標增益
    N_partials = min(floor(fs / (2 * f0)), 30)  // 取到 Nyquist 或 30 個
    for n = 1 to N_partials:
        f_n = n * f0 * sqrt(1 + B * n^2)
        if f_n > fs / 2: break          // 超過 Nyquist
        tau_n = 1.0 / (b1 + b2 * (2 * pi * f_n)^2)
        g_n = exp(-1.0 / (f0 * tau_n))  // 每迴路增益
        omega_n = 2 * pi * f_n / fs     // 正規化角頻率

    // 步驟 2：構建加權最小平方問題
    // 目標：找 biquad 係數使 |H(e^{j*omega_n})| ≈ g_n
    //
    // Bank & Valimaki 2003 的加權：
    //   w_n = 1 / (f0 * g_n * tau_n^2)
    //
    // 構建矩陣方程（在 log-magnitude 域或 T60 域）：
    // 最小化 sum w_n * (20*log10(|H(e^{j*omega_n})|) - 20*log10(g_n))^2

    // 步驟 3：以解析解或迭代法求解
    // 方法 A（簡化）：用 lowshelf 型 biquad，只需 2 個自由參數
    //   - DC 增益 g_dc = exp(-1 / (f0 * tau_1)) ≈ g_1
    //   - Nyquist 增益 g_ny = exp(-1 / (f0 * tau_last))
    //   - 轉折頻率 fc = f_cross = sqrt(b1/b2) / (2*pi)
    //   - 用 cookbook lowshelf 公式得出 biquad 係數

    // 方法 B（Bank 2003 完整法）：
    //   - 將 biquad 寫成分子和分母多項式
    //   - 用加權最小平方擬合 log-magnitude
    //   - 加入最小相位約束確保穩定性
    //   - 平滑目標曲線以避免 overshoot

    // 步驟 4：驗證穩定性
    // 檢查 poles 在單位圓內
    // 檢查 |H(e^{j*omega})| <= 1 for all omega（必要條件，否則波導不穩定）

    return [b0, b1_z, b2_z, a1, a2]
```

### 8.3 簡化 Low-Shelf 損耗濾波器（實用版）

對於 bloop 實作的簡化方法：

```
function design_lowshelf_loss(f0, b1, b2, fs):
    // 步驟 1：計算 DC 和 Nyquist 的目標增益
    tau_dc = 1.0 / b1                      // DC 衰減常數
    g_dc = exp(-1.0 / (f0 * tau_dc))       // 基頻附近增益

    f_ny = fs / 2
    tau_ny = 1.0 / (b1 + b2 * (2*pi*f_ny)^2)
    g_ny = exp(-1.0 / (f0 * tau_ny))       // Nyquist 附近增益

    // 步驟 2：轉折頻率
    f_cross = sqrt(b1 / b2) / (2 * pi)     // b1 和 b2 等量處

    // 步驟 3：構建 low-shelf biquad
    // 使用 Audio EQ Cookbook (Bristow-Johnson) 的 lowShelf 公式
    // 其中 gain = 20*log10(g_ny/g_dc)，f0_shelf = f_cross
    // 然後整體乘以 g_dc（確保 DC 增益正確）

    A = sqrt(g_ny / g_dc)
    w0 = 2 * pi * f_cross / fs
    alpha = sin(w0) / (2 * Q)              // Q ≈ 0.707 (Butterworth)

    // Low-shelf 係數（Bristow-Johnson cookbook）
    b0 = g_dc * (A*((A+1) - (A-1)*cos(w0) + 2*sqrt(A)*alpha))
    b1_z = g_dc * (2*A*((A-1) - (A+1)*cos(w0)))
    b2_z = g_dc * (A*((A+1) - (A-1)*cos(w0) - 2*sqrt(A)*alpha))
    a0 = (A+1) + (A-1)*cos(w0) + 2*sqrt(A)*alpha
    a1 = -2*((A-1) + (A+1)*cos(w0))
    a2 = (A+1) + (A-1)*cos(w0) - 2*sqrt(A)*alpha

    // 正規化
    b0 /= a0; b1_z /= a0; b2_z /= a0; a1 /= a0; a2 /= a0

    return [b0, b1_z, b2_z, a1, a2]
```

---

## 9. DSP 實作要點

### 9.1 迴路濾波器順序

在波導回授迴路中，各濾波器的順序通常為：

```
output -> [Delay Line] -> [Dispersion Filter] -> [Loss Filter] -> [Fractional Delay] -> (feedback)
```

數學上順序不影響結果（LTI 系統可交換），但實作時需注意：
- Dispersion filter 在 loss filter 之前可避免損耗修改色散（非線性情況下）
- Fractional delay 放最後便於調音

### 9.2 穩定性保證

**關鍵約束**：迴路濾波器的振幅響應在所有頻率下必須 <= 1：

```
|H_loop(e^{j*omega})| <= 1, for all omega in [0, pi]
```

若在任何頻率超過 1，波導將不穩定（指數增長 -> 爆音）。

實作建議：
- 在損耗濾波器設計後，驗證整個迴路增益 < 1
- 加入安全邊際：`g_max = 0.9999`
- 監控信號振幅，如超過閾值則靜音或 soft-clip

### 9.3 計算效率考量

| 組件 | 每樣本運算 | 說明 |
|------|-----------|------|
| Delay line (N samples) | 1 read + 1 write | O(1)，與 N 無關 |
| OnePole loss filter | 2 multiply + 1 add | 極低成本 |
| Biquad loss filter | 5 multiply + 4 add | 合理成本 |
| 1st-order allpass (1個) | 2 multiply + 1 add | |
| M 個 allpass 級聯 | M * (2 mul + 1 add) | M=8 時 16 mul |
| 分數延遲（Thiran 1st） | 2 multiply + 1 add | |
| **總計（典型配置）** | ~30 multiply/sample | 可接受 |

對於鋼琴的 88 鍵 x 3 弦 = 264 個波導，每秒運算量：
- 44100 Hz * 264 弦 * 30 ops ≈ 3.5 億 ops/s
- 現代 CPU 可輕鬆處理（單核 ~10 GFLOPS）

### 9.4 參數插值與調變

色散濾波器的係數在 note_on 時計算一次即可（基頻固定）。但若要實現：
- **滑音（portamento）**：需要重新計算延遲線長度 + 色散濾波器
- **顫音（vibrato）**：用分數延遲調變實現，色散濾波器不需即時更新
- **踏板效果**：改變損耗濾波器增益（模擬止音器）

### 9.5 Bloop 現有架構的對應

| 研究概念 | Bloop 現有實作 | 建議改進 |
|----------|----------------|----------|
| Delay line | `DelayLine` in `delay_line.rs` | OK |
| Dispersion filter | `DispersionAllpass` in `processors.rs` | 用 Abel 2010 方法重新設計 |
| Loss filter | `OnePole` in `processors.rs` | 改用 `BiquadFilter` |
| Fractional delay | 目前線性內插 | 改用 Thiran allpass（精度更高） |
| Loop filter | 各組件分散 | 考慮合併為單一 node 提高效率 |

### 9.6 逐音域設計策略

由於 B, b_1, b_2 隨音域變化顯著，建議：

1. 定義 7-8 個代表音域的 anchor 音（如 C1, C2, C3, ..., C8）
2. 為每個 anchor 音離線計算濾波器係數
3. 中間音用係數插值（線性插值 allpass 係數可能不穩定，建議插值 B 和 b 值後重新計算）
4. 或建立查找表（LUT）每半音一組係數

---

## 10. 參考文獻

### 核心論文

1. **Smith, J.O.** (1992). "Physical Modeling Using Digital Waveguides." *Computer Music Journal*, 16(4), 74-91. [CCRMA](https://ccrma.stanford.edu/~jos/pmudw/)
   - 數位波導合成的奠基論文

2. **Chaigne, A. & Askenfelt, A.** (1994). "Numerical simulations of piano strings. I. A physical model for a struck string using finite difference methods." *J. Acoust. Soc. Am.*, 95(2), 1112-1118.
   - 鋼琴弦 PDE（含 b_1, b_2 阻尼模型）的首次完整數值實現

3. **Chaigne, A. & Askenfelt, A.** (1994). "Numerical simulations of piano strings. II. Comparisons with measurements and systematic exploration of some hammer-string parameters." *J. Acoust. Soc. Am.*, 95(3), 1631-1640.
   - 實測驗證和參數空間探索

4. **Bensa, J., Bilbao, S., Kronland-Martinet, R. & Smith, J.O.** (2003). "The simulation of piano string vibration: From physical models to finite difference schemes and digital waveguides." *J. Acoust. Soc. Am.*, 114(2), 1095-1107. [PDF](https://www.math.kent.edu/~zheng/62262/piano_2.pdf)
   - 統一框架：PDE -> 有限差分 -> 波導等價，含 Table I 弦參數

5. **Bank, B. & Valimaki, V.** (2003). "Robust loss filter design for digital waveguide synthesis of string tones." *IEEE Signal Processing Letters*, 10(1), 18-20.
   - T60 域加權最小平方損耗濾波器設計

6. **Bank, B. & Sujbert, L.** (2005). "Generation of longitudinal vibrations in piano strings: From physics to sound synthesis." *J. Acoust. Soc. Am.*, 117(4), 2268-2278. [PubMed](https://pubmed.ncbi.nlm.nih.gov/15898667/)
   - 鋼琴弦縱向振動（phantom partials）模型

### 色散濾波器設計

7. **Rauhala, J. & Valimaki, V.** (2006). "Tunable dispersion filter design for piano synthesis." *IEEE Signal Processing Letters*, 13(5), 253-256.
   - 一階全通級聯封閉公式，基於 Thiran 分數延遲

8. **Abel, J.S., Valimaki, V. & Smith, J.O.** (2010). "Robust, Efficient Design of Allpass Filters for Dispersive String Sound Synthesis." *IEEE Signal Processing Letters*, 17(4), 406-409. [IEEE](https://ieeexplore.ieee.org/document/5395664/)
   - 群延遲面積法，數值穩定的高階全通設計

9. **Abel, J.S. & Cruz, H.** (2006). "Robust Design of Very High-Order Allpass Dispersion Filters." *Proc. DAFx-06*, Montreal. [PDF](https://www.dafx.de/paper-archive/2006/papers/p_013.pdf)
   - 早期版本的群延遲面積法

### 損耗濾波器設計

10. **Bank, B.** (2005). "Multi-ripple loss filter for waveguide piano synthesis." *Proc. ICMC*, 509-512.
    - OnePole + 稀疏 FIR 的混合損耗濾波器

### 弦物理學

11. **Fletcher, N.H. & Rossing, T.D.** (1998). *The Physics of Musical Instruments*, 2nd ed. Springer. Chapter 12: The Piano.
    - 弦樂器物理學的經典教科書

12. **Conklin, H.A.** (1996). "Design and tone in the mechanoacoustic piano." Parts I-III. *J. Acoust. Soc. Am.*, 99-100.
    - 鋼琴設計參數的工業標準參考

13. **Woodhouse, J.** (2004). "Plucked guitar transients: Comparison of measurements and synthesis." *Acta Acustica united with Acustica*, 90, 945-965.
    - 吉他弦阻尼三機制模型（空氣/內摩擦/彎曲剛性），含測量數據

14. **Young, R.W.** (1952). "Inharmonicity of plain wire piano strings." *J. Acoust. Soc. Am.*, 24(3), 267-273.
    - B 係數的早期精確測量

### DSP 參考

15. **Smith, J.O.** (2010). *Physical Audio Signal Processing*. Online: [CCRMA](https://ccrma.stanford.edu/~jos/pasp/)
    - 綜合教材，含色散濾波器設計章節

16. **Valimaki, V.** (1995). *Discrete-Time Modeling of Acoustic Tubes Using Fractional Delay Filters*. Ph.D. thesis, Helsinki University of Technology. [PDF](http://users.spa.aalto.fi/vpv/publications/vesan_vaitos/ch2.pdf)
    - Thiran allpass 分數延遲的詳細推導

17. **Bristow-Johnson, R.** (2005). "Cookbook formulae for audio EQ biquad filter coefficients." [Web](https://webaudio.github.io/Audio-EQ-Cookbook/audio-eq-cookbook.html)
    - Low-shelf biquad 係數公式

---

## 附錄 A：符號對照表

| 符號 | LaTeX | 意義 | 單位 |
|------|-------|------|------|
| f_n | $f_n$ | 第 n 個泛音頻率 | Hz |
| f_0, f_1 | $f_0$ | 基頻 | Hz |
| B | $B$ | 非諧波係數 | 無因次 |
| b_1 | $b_1$ | 頻率無關阻尼 | 1/s |
| b_2 | $b_2$ | 頻率相關阻尼 | s |
| tau_n | $\tau_n$ | 第 n 泛音衰減時間常數 | s |
| T60_n | $T_{60,n}$ | 第 n 泛音 60dB 衰減時間 | s |
| g_n | $g_n$ | 每迴路目標增益 | 無因次 |
| kappa | $\kappa$ | 剛性係數 | m^2/s |
| E | $E$ | 楊氏模量 | Pa |
| I | $I$ | 截面慣性矩 | m^4 |
| T | $T$ | 弦張力 | N |
| L | $L$ | 弦有效振動長度 | m |
| d | $d$ | 弦直徑 | m |
| rho_L | $\rho_L$ | 線密度 | kg/m |
| f_s | $f_s$ | 取樣率 | Hz |
| N | $N$ | 延遲線長度 | 樣本 |
| M | $M$ | 全通濾波器階數 | 無因次 |
| a_k | $a_k$ | 第 k 段全通係數 | 無因次 |

---

## 附錄 B：快速計算範例

### B.1 C4 鋼琴弦的完整設計

**弦參數**：
- f_0 = 261.6 Hz, L = 0.665 m, d = 1.0 mm, T = 780 N
- E = 200 GPa, I = pi * (0.001)^4 / 64 = 4.909x10^-14 m^4

**B 值**：
```
B = pi^2 * E * I / (T * L^2)
  = 9.870 * 200x10^9 * 4.909x10^-14 / (780 * 0.665^2)
  = 9.870 * 9.818x10^-3 / (344.6)
  = 2.81x10^-4
```

**泛音頻率（前 10 個）**：
```
f_1  = 261.6 * sqrt(1 + 2.81x10^-4 * 1)  = 261.6 * 1.00014  = 261.64
f_2  = 523.3 * sqrt(1 + 2.81x10^-4 * 4)  = 523.3 * 1.00056  = 523.59
f_5  = 1308  * sqrt(1 + 2.81x10^-4 * 25) = 1308  * 1.00351  = 1312.59
f_10 = 2616  * sqrt(1 + 2.81x10^-4 * 100)= 2616  * 1.01398  = 2652.58
```

第 10 泛音偏高約 37 Hz（~24 cent）-- 明顯可聞。

**損耗濾波器**（b_1 = 1.1, b_2 = 8x10^-5）：
```
g_1  = exp(-1/(261.6 * 0.88))  = exp(-0.00434) = 0.99567
g_10 = exp(-1/(261.6 * 0.095)) = exp(-0.0402)  = 0.9606
```

即基頻每迴路損失 0.43%，第 10 泛音每迴路損失 3.94% -- 差異近 10 倍。

### B.2 從 g_n 到 biquad 的直覺

目標增益曲線 `g(f)` 大致形狀：

```
g(f)
1.0  ├──────╲
     │       ╲
     │        ╲
0.99 │         ╲
     │          ╲
     │           ╲
0.96 │            ╲
     │             ╲
     │              ╲╲
0.90 │                ╲╲╲
     │                   ╲╲╲╲
0.80 ├───────────────────────╲╲╲╲
     └──────────────────────────────
     0       1k      2k     4k   f(Hz)
```

這是一個低頻增益接近 1、高頻增益大幅下降的曲線 -- 就是一個 **low-shelf** 形狀。因此 low-shelf biquad 是最直覺的選擇。
