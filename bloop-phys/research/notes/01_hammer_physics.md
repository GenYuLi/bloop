# 鋼琴琴槌-琴弦交互作用物理學

> 研究報告 | 2026-03-07
> 專案：bloop-phys (物理模型合成器)
> 目的：為 Rust 實作 HammerODE DSP 節點提供理論基礎

---

## 目錄

1. [赫茲接觸模型 (Hertzian Contact Model)](#1-赫茲接觸模型)
2. [琴槌參數表](#2-琴槌參數表)
3. [接觸時間與速度的關係](#3-接觸時間與速度的關係)
4. [磁滯模型 (Hysteresis)](#4-磁滯模型)
5. [力脈衝頻譜分析](#5-力脈衝頻譜分析)
6. [琴槌 ODE 數值積分](#6-琴槌-ode-數值積分)
7. [與弦延遲線的耦合](#7-與弦延遲線的耦合)
8. [穩定性條件](#8-穩定性條件)
9. [DSP 實作要點](#9-dsp-實作要點)
10. [參考文獻](#10-參考文獻)

---

## 1. 赫茲接觸模型

### 1.1 基本力學定律

鋼琴琴槌與琴弦的交互作用可由非線性接觸力描述：

```
F(t) = K * max(0, eta_H(t) - y(x_0, t))^p
```

其中：
- `F(t)` — 琴槌施加於琴弦的接觸力 (N)
- `K` — 氈毛剛度係數 (N/m^p)，取決於琴槌硬度與琴鍵位置
- `eta_H(t)` — 琴槌頭部位移 (m)
- `y(x_0, t)` — 琴弦在打擊點 x_0 處的位移 (m)
- `p` — 非線性剛度指數 (無量綱)，p > 1 表示硬化彈簧特性
- `max(0, ...)` — 確保力僅在接觸時存在 (單邊約束)

氈毛壓縮量定義為：

```
delta(t) = max(0, eta_H(t) - y(x_0, t))
```

當 delta > 0 時，琴槌與琴弦接觸；當 delta = 0 時，琴槌已脫離琴弦。

### 1.2 物理直覺

鋼琴琴槌使用羊毛氈覆蓋。羊毛氈是一種**非線性硬化彈簧**：壓縮越深，有效剛度越高。這表示：

- **輕觸 (pp)**：氈毛柔軟，接觸時間長 (~4-6 ms)，力脈衝窄頻，音色暗沉
- **重擊 (ff)**：氈毛硬化，接觸時間短 (~1-2 ms)，力脈衝寬頻，音色明亮

這正是鋼琴「越大聲越亮」的物理根源——非線性氈毛的剛度隨力增加而增加，縮短接觸時間，從而激發更多高頻泛音。

### 1.3 琴槌運動方程

琴槌視為質點 (集中質量)，受接觸力反作用：

```
m_H * d^2(eta_H)/dt^2 = -F(t)
```

即：

```
m_H * d^2(eta_H)/dt^2 = -K * max(0, eta_H(t) - y(x_0, t))^p
```

初始條件：
- `eta_H(0) = 0`（琴槌初始位置在琴弦表面）
- `d(eta_H)/dt |_{t=0} = v_0`（琴槌初始速度，由演奏力度決定）

### 1.4 力的注入

琴弦方程（考慮阻尼與剛度的 Euler-Bernoulli 弦）在打擊點 x_0 受力：

```
rho * d^2y/dt^2 = T * d^2y/dx^2 - E*I * d^4y/dx^4
                  - 2*b_1 * dy/dt - 2*b_2 * d^3y/(dx^2 dt)
                  + F(t) * delta_Dirac(x - x_0) / rho
```

在數位波導模型中，此力以速度增量注入延遲線的讀取點。

---

## 2. 琴槌參數表

### 2.1 Smith/Stulov 連續公式 (依琴鍵編號 n)

Julius O. Smith III (Stanford CCRMA) 整理了 Stulov (SMAC03) 的測量數據，
提供以琴鍵編號 n (1=A0, 49=A4, 88=C8) 為變數的連續公式：

**琴槌質量：**
```
m_H(n) = 11.074 - 0.074*n + 0.0001*n^2    [公克]
```

**剛度指數：**
```
p(n) = 3.7 + 0.015*n    [無量綱]
```

**剛度係數：**
```
K(n) = 183 * exp(0.045*n)    [N/mm^p]
```

**磁滯鬆弛時間：**
```
alpha(n) = 248 + 1.83*n - 0.055*n^2    [微秒]
```

> 注意：上述公式中的 K 單位為 N/mm^p，因指數 p 隨琴鍵變化，K 的量綱也隨之改變。
> 實作時需統一轉換為 SI 制 (N/m^p)：K_SI = K * (1e3)^p。

### 2.2 離散參數表 (Chaigne & Askenfelt 1994 + 文獻綜合)

以下參數表綜合了 Chaigne & Askenfelt (1994)、Hall & Askenfelt (1988)、
Conklin (1996)、Stulov (1995/2003)、以及 Chabassier et al. (2012) 的測量結果。

| 音符 | 鍵號(n) | m_H (g) | p | K (N/m^p) | x_0/L | 接觸時間 (ms) |
|------|---------|---------|-----|-----------|-------|---------------|
| A0   | 1       | ~11.0   | ~2.0| ~4.0e8    | ~1/8  | ~8            |
| C2   | 16      | ~9.8    | ~2.3| ~4.0e8    | ~1/8  | ~4            |
| C3   | 28      | ~8.5    | ~2.5| ~2.0e9    | ~1/7.8| ~3            |
| C4   | 40      | ~7.0    | ~2.8| ~4.5e9    | ~1/7.5| ~2            |
| C5   | 52      | ~5.5    | ~3.2| ~2.0e10   | ~1/8  | ~1.5          |
| C6   | 64      | ~4.5    | ~3.5| ~1.0e11   | ~1/10 | ~1.0          |
| C7   | 76      | ~3.8    | ~3.7| ~1.0e12   | ~1/12 | ~0.7          |
| C8   | 88      | ~3.5    | ~4.0| ~5.0e12   | ~1/14 | ~0.5          |

> **資料來源說明：**
> - m_H：Smith 公式 + Conklin (1996) 測量。低音 ~11g，高音 ~3.5g。
> - p：Smith 公式。低音 ~2.0，高音 ~4.0。Hall & Askenfelt 報告範圍 1.5-3.5。
> - K：Chaigne & Askenfelt (1994) Table II。C4 = 4.5e9 已確認。其餘為文獻推估。
> - x_0/L：Conklin (1996)。低音 ~1/8，中音漸減，C5 以上急降至 1/12-1/17。
> - 接觸時間：Askenfelt & Jansson。低音 ~4ms，中音 ~2ms，高音 <1ms。mf 力度。

### 2.3 打擊位置比 (x_0/L) 詳細說明

Conklin (1996) 測量顯示打擊位置比 d/L 的分布：

- **低音區 (A0-C3)**：d/L 略小於 1/8 (~0.120-0.125)
- **中音區 (C3-A4)**：d/L 從 1/8 緩慢下降至 ~1/9 (~0.125 -> 0.111)
- **中高音 (A4-C6)**：d/L 開始快速下降 (~0.111 -> 0.083)
- **高音區 (C6-C8)**：d/L 降至 1/12 - 1/17 (~0.083 -> 0.059)

此設計的物理原因：
1. 打擊在 1/n 處會消除第 n 號泛音及其整數倍
2. 低音區在 ~1/8 處消除第 8 泛音（不和諧），保留基頻
3. 高音區需更小比例以獲得最大音量（短弦需在更近端點處打擊）

### 2.4 琴槌速度與力度的對應

| 力度記號 | 琴槌速度 (m/s) | 力度描述 | 音色特徵 |
|----------|---------------|----------|----------|
| pp       | 0.5 - 1.0     | 極弱     | 暗沉、基頻為主 |
| p        | 1.0 - 1.5     | 弱       | 柔和 |
| mp       | 1.5 - 2.0     | 中弱     | 溫暖 |
| mf       | 2.0 - 3.0     | 中強     | 平衡 |
| f        | 3.0 - 4.5     | 強       | 明亮 |
| ff       | 4.5 - 6.0     | 極強     | 輝煌、高頻泛音豐富 |

> **來源：** Askenfelt & Jansson 測量。正常演奏動態範圍 1-6 m/s。
> 鍵盤表面的按鍵速度約 0.3-1.0 m/s (mf-f)，通過動作機構放大為琴槌速度。

---

## 3. 接觸時間與速度的關係

### 3.1 非線性接觸時間公式

對於**剛性目標**上的琴槌衝擊（忽略琴弦反應），接觸時間可解析求得：

```
tau_e ~ F_max^((1-p)/(2p))
```

由於 F_max 與 v_0 呈正相關（更快的琴槌產生更大的力），
而 p > 1 使指數 (1-p)/(2p) < 0，所以：

**接觸時間隨速度增加而減少** — 這是非線性彈簧的關鍵特性。

更精確地，對於自由飛行琴槌撞擊剛壁：

```
tau = (2 * m_H / K)^(1/(1+p)) * v_0^((1-p)/(1+p)) * C(p)
```

其中 C(p) 是僅依賴 p 的常數（涉及 Beta 函數）：

```
C(p) = 2 * sqrt(pi) * Gamma(1/(1+p) + 1/2) / ((1+p) * Gamma(1/(1+p)))
```

### 3.2 數值估計

以 C4 (n=40) 為例，m_H = 7g，K = 4.5e9 N/m^2.8，p = 2.8：

| v_0 (m/s) | 力度 | 估計接觸時間 (ms) | 估計峰值力 (N) |
|-----------|------|-------------------|----------------|
| 1.0       | pp   | ~3.5              | ~5             |
| 2.0       | mf   | ~2.5              | ~15            |
| 4.0       | f    | ~1.8              | ~40            |
| 6.0       | ff   | ~1.5              | ~70            |

> 注意：這些是琴槌撞擊**剛壁**的估計。實際琴弦會反彈，
> 使接觸時間略短、峰值力略低。精確值需數值求解耦合 ODE。

### 3.3 線性 vs 非線性的比較

若琴槌是**線性彈簧** (p=1)：
- 力脈衝為半正弦波
- 接觸時間 tau = pi * sqrt(m_H / K)，與速度**無關**
- 力度只影響音量，不影響音色

非線性琴槌 (p>1) 的關鍵差異：
- 力脈衝為**非對稱**形狀（上升比下降快）
- 接觸時間隨速度增加而**減少**
- 力度同時影響音量**和**音色（越大聲越明亮）

這就是為什麼靜態激發（預先計算的頻譜包絡）無法真實模擬鋼琴——
力脈衝的頻譜形狀是速度依賴的，必須即時計算。

---

## 4. 磁滯模型

### 4.1 Stulov (1995) 磁滯模型

Stulov 發現琴槌氈毛的力-壓縮曲線呈現顯著的磁滯現象：
壓縮路徑與釋放路徑不同，形成封閉迴路。

物理原因：羊毛氈是**記憶材料**，微觀纖維在壓縮後需要時間恢復。

Stulov 的模型使用歷史相依運算子：

```
F(t) = K_0 * [delta(t)^p + mu * d(delta(t)^p)/dt]
```

其中：
- `K_0` — 瞬時剛度係數
- `mu` — 磁滯參數（鬆弛時間常數）
- `delta(t)^p` — 非線性壓縮項
- `d(delta(t)^p)/dt` — 壓縮的時間導數，引入歷史依賴性

等效地，Smith 的形式：

```
F(t) = Q_0 * [delta^p + alpha * d(delta^p)/dt]
```

alpha(n) = 248 + 1.83*n - 0.055*n^2 [微秒]。

### 4.2 磁滯的效果

1. **壓縮階段**：d(delta^p)/dt > 0，有效剛度 = K_0 * (1 + 正項)，**更硬**
2. **釋放階段**：d(delta^p)/dt < 0，有效剛度 = K_0 * (1 - 正項)，**更軟**
3. **能量損失**：迴路面積 = 每次衝擊的能量耗散

### 4.3 簡化模型 (適合即時合成)

對於 DSP 實作，Stulov 的完整歷史模型計算量大。
Bank & Sujbert (2003) 提出簡化方案：

**方案 A：分段剛度**
```
F_compress = K_c * delta^p       (delta 增加時)
F_release  = K_r * delta^(p+q)   (delta 減少時)
```
其中 K_r < K_c，q > 0 使釋放更快。

**方案 B：一階鬆弛** (推薦用於 bloop)
```
F(t) = K * delta^p * (1 + alpha_hyst * sgn(d(delta)/dt) * |d(delta)/dt|^beta)
```

其中 alpha_hyst ~ 0.1-0.3，beta ~ 0.3-0.5。

> **DSP 實作建議：** 先實作無磁滯的純非線性模型 (F = K * delta^p)，
> 驗證音色正確後再加入磁滯項。磁滯主要影響力脈衝的尾部形狀，
> 對感知音色的影響次於非線性指數 p。

---

## 5. 力脈衝頻譜分析

### 5.1 頻譜隨速度的變化

力脈衝 F(t) 的頻譜形狀直接決定了琴弦激發的泛音分布。

**pp (v_0 ~ 1 m/s)**：
- 接觸時間長 (~3-4 ms)
- 力脈衝近似寬半正弦
- 頻譜：低通，截止頻率 ~250-300 Hz
- 音色：暗沉、基頻為主、"溫暖"

**mf (v_0 ~ 2-3 m/s)**：
- 接觸時間中等 (~2 ms)
- 力脈衝較尖銳
- 頻譜：截止頻率 ~500-800 Hz
- 音色：平衡、"正常"

**ff (v_0 ~ 5-6 m/s)**：
- 接觸時間短 (~1-1.5 ms)
- 力脈衝窄而尖
- 頻譜：截止頻率 ~1000-2000 Hz
- 音色：明亮、泛音豐富、"輝煌"

### 5.2 頻譜包絡近似

力脈衝的頻譜包絡可近似為：

```
|F(omega)| ~ F_max * tau * sinc(omega * tau / (2*pi))
            * window_correction(p)
```

其中 sinc 函數的第一零點在 f = 1/tau。

更精確地，對於非線性彈簧的力脈衝：
- 頻譜包絡在低頻平坦
- 在 f ~ 1/(2*tau) 處開始滾降
- 滾降斜率約 -6 dB/oct（對比半正弦的 -12 dB/oct）
- 非線性越強 (p 越大)，高頻成分越多

### 5.3 與靜態激發的比較

**靜態激發** (bloop 當前 piano.rs 的方式)：
- 預計算一個固定的頻譜包絡
- 音量通過整體增益調整
- 問題：pp 和 ff 的音色相同，只有音量不同

**動態琴槌 ODE** (本研究的目標)：
- 即時求解琴槌 ODE，獲得時變力脈衝 F(t)
- 力脈衝的形狀自動隨 v_0 改變
- pp 自然暗沉，ff 自然明亮
- 物理正確的速度-音色耦合

這是靜態激發的三大致命缺陷之一（參見 MEMORY.md Phase 3b 分析）。

---

## 6. 琴槌 ODE 數值積分

### 6.1 系統重寫

將二階 ODE 重寫為一階系統：

```
d(eta_H)/dt = v_H                          (位置更新)
d(v_H)/dt   = -F(eta_H, y_string) / m_H    (速度更新)
```

其中：
```
F(eta_H, y_string) = K * max(0, eta_H - y_string)^p
```

### 6.2 Stormer-Verlet (Leapfrog) 方法

Stormer-Verlet 是二階辛積分器 (symplectic integrator)，具有以下優點：
1. **能量守恆**：長時間模擬不會漂移
2. **時間可逆**：物理上正確
3. **二階精度**：O(dt^2)
4. **計算簡單**：每步只需一次力計算

演算法（位置形式 Verlet）：

```
# 初始化
eta_H[0] = 0                          # 琴槌初始位置
v_H[0]   = v_0                        # 琴槌初始速度 (由力度決定)

# 第一步需要 eta_H[-1]，使用 Taylor 展開：
eta_H[-1] = eta_H[0] - v_H[0]*dt + 0.5*a[0]*dt^2

# 主迴圈
for n = 1, 2, 3, ...:
    # 1. 讀取弦在打擊點的位移
    y_s = read_string_at(x_0)

    # 2. 計算壓縮量
    delta = max(0, eta_H[n-1] - y_s)

    # 3. 計算接觸力
    F = K * delta^p

    # 4. 計算加速度
    a = -F / m_H

    # 5. Verlet 位置更新
    eta_H[n] = 2*eta_H[n-1] - eta_H[n-2] + a * dt^2

    # 6. 速度估計 (中心差分，用於輸出/監控)
    v_H[n] = (eta_H[n] - eta_H[n-2]) / (2*dt)

    # 7. 將力注入弦延遲線
    inject_force_to_string(F, x_0)

    # 8. 檢查脫離條件
    if delta == 0 and v_H[n] < 0:
        # 琴槌已脫離，停止 ODE 積分
        break
```

### 6.3 速度形式 Verlet (Velocity Verlet) — 推薦

Velocity Verlet 更適合 DSP 實作，因為每步同時更新位置和速度：

```
# 每個取樣步驟：
for each sample n:
    # 1. 半步速度更新
    v_H_half = v_H + 0.5 * a_prev * dt

    # 2. 全步位置更新
    eta_H = eta_H + v_H_half * dt

    # 3. 讀取弦位移，計算新的力和加速度
    y_s = read_string_at(x_0)
    delta = max(0, eta_H - y_s)
    F = K * delta^p
    a_new = -F / m_H

    # 4. 完成速度更新
    v_H = v_H_half + 0.5 * a_new * dt

    # 5. 保存加速度供下一步使用
    a_prev = a_new

    # 6. 注入力至弦
    inject_force_to_string(F, x_0)
```

### 6.4 含磁滯的 Velocity Verlet

若加入 Stulov 磁滯項：

```
F(t) = K * [delta^p + alpha * d(delta^p)/dt]
```

需要追蹤 delta^p 的時間導數：

```
delta_p_current = delta^p
d_delta_p_dt = (delta_p_current - delta_p_prev) / dt
F = K * (delta_p_current + alpha * d_delta_p_dt)
F = max(0, F)    # 力不能為負 (單邊約束)
delta_p_prev = delta_p_current
```

### 6.5 完整虛擬碼 (含磁滯)

```
struct HammerODE {
    eta_H: f64,           // 琴槌位置
    v_H: f64,             // 琴槌速度
    a_prev: f64,          // 前一步加速度
    delta_p_prev: f64,    // 前一步 delta^p (磁滯用)
    m_H: f64,             // 琴槌質量 (kg)
    K: f64,               // 剛度係數 (N/m^p)
    p: f64,               // 剛度指數
    alpha: f64,           // 磁滯參數 (秒)
    active: bool,         // 琴槌是否仍在運動
    contact_count: u32,   // 接觸取樣數 (偵測脫離用)
}

fn process_one(&mut self, y_string: f64, dt: f64) -> f64 {
    if !self.active { return 0.0; }

    // Velocity Verlet: 半步速度
    let v_half = self.v_H + 0.5 * self.a_prev * dt;

    // 全步位置
    self.eta_H += v_half * dt;

    // 壓縮量
    let delta = (self.eta_H - y_string).max(0.0);

    // 非線性力
    let delta_p = delta.powf(self.p);

    // 磁滯修正
    let d_delta_p_dt = (delta_p - self.delta_p_prev) / dt;
    let F = (self.K * (delta_p + self.alpha * d_delta_p_dt)).max(0.0);
    self.delta_p_prev = delta_p;

    // 加速度
    let a_new = -F / self.m_H;

    // 完成速度更新
    self.v_H = v_half + 0.5 * a_new * dt;
    self.a_prev = a_new;

    // 追蹤接觸狀態
    if delta > 0.0 {
        self.contact_count += 1;
    } else if self.contact_count > 0 && self.v_H < 0.0 {
        // 曾經接觸過，現在已脫離且遠離 → 停止
        self.active = false;
    }

    return F;
}
```

---

## 7. 與弦延遲線的耦合

### 7.1 數位波導中的力注入

在 Karplus-Strong / 數位波導模型中，弦表示為兩條反向傳播的延遲線：

```
y(x, t) = y_right(t - x/c) + y_left(t + x/c)
```

在打擊點 x_0，琴槌力 F(t) 轉換為速度增量注入：

```
v_inject = F(t) / (2 * Z)
```

其中 Z = rho * c 是弦的波阻抗 (characteristic impedance)：

```
Z = sqrt(T * rho_L)
```

- T = 弦張力 (N)
- rho_L = 弦的線密度 (kg/m)

注入至兩條延遲線：

```
y_right(x_0) += v_inject * dt    # 或等效地注入速度波
y_left(x_0)  += v_inject * dt
```

### 7.2 打擊點位置的實作

打擊點 x_0 將弦分為兩段：
- 琴橋側：長度 L - x_0（較長）
- 弦枕側：長度 x_0（較短）

在延遲線中，x_0/L 對應的延遲取樣數：

```
N_total = round(f_s / f_0)         # 總延遲長度
N_bridge = round(N_total * (1 - x_0/L))   # 琴橋側
N_nut    = N_total - N_bridge              # 弦枕側
```

琴槌力在位置 N_nut 處注入（從弦枕端算起）。

### 7.3 讀取弦位移

每個取樣步驟，琴槌 ODE 需要讀取弦在 x_0 的當前位移：

```
y_string = delay_right[N_nut] + delay_left[N_bridge]
```

這形成**雙向耦合**：
1. 琴槌力 → 弦位移 (注入)
2. 弦位移 → 琴槌力 (ODE)

### 7.4 因果性與一取樣延遲

耦合迴路中存在代數迴路 (algebraic loop)：
- 計算 F(t) 需要 y_string(t)
- 計算 y_string(t) 需要 F(t)

解決方案：
1. **一取樣延遲**：使用 y_string(t-1) 代替 y_string(t)。在高取樣率下誤差極小。
2. **隱式求解**：使用 Newton 迭代求解 F 和 y_string 的一致值。更精確但計算量大。
3. **散射矩陣** (scattering junction)：Smith 的方法，將力與波分開處理，天然無迴路。

> **DSP 實作建議：** 對於 44.1 kHz 或更高取樣率，方案 1（一取樣延遲）已足夠。
> 若使用 4x 超取樣 (176.4 kHz)，誤差更是可以忽略。
> Chaigne & Askenfelt (1994) 的模擬使用 176.4 kHz 取樣率。

---

## 8. 穩定性條件

### 8.1 時間步長限制

Stormer-Verlet 方法對線性彈簧 (F = K*x) 的穩定性條件為：

```
dt < 2 / omega_max = 2 * sqrt(m_H / K_eff)
```

對於非線性彈簧，有效剛度隨壓縮增加：

```
K_eff(delta) = K * p * delta^(p-1)
```

最大有效剛度出現在最大壓縮處。對於 ff 力度 (v_0 = 6 m/s)：

```
delta_max ~ (m_H * v_0^2 / (2*K))^(1/(p+1))
K_eff_max = K * p * delta_max^(p-1)
```

穩定性要求：

```
dt < 2 / sqrt(K_eff_max / m_H)
```

### 8.2 各音域的穩定性分析

| 音符 | K_eff_max (N/m) | f_max (Hz) | 所需 dt_max (us) | 所需 f_s_min (kHz) |
|------|----------------|------------|------------------|-------------------|
| C2   | ~1e6           | ~160       | ~6.3             | ~160              |
| C4   | ~5e7           | ~1300      | ~0.77            | ~1300             |
| C7   | ~5e9           | ~11200     | ~0.089           | ~11200            |

> **關鍵結論：**
> - 低音區在 44.1 kHz 下穩定
> - 中音區需要至少 4x 超取樣 (176.4 kHz) 才穩定
> - 高音區可能需要 8-16x 超取樣
>
> 這解釋了為何 Chaigne & Askenfelt 使用 176.4 kHz 模擬。

### 8.3 穩定化策略

**策略 A：全域超取樣**
- 琴槌 ODE 以 4x-8x 超取樣率運行
- 弦延遲線可在正常取樣率運行（低通內插）
- 最簡單但計算量大

**策略 B：自適應超取樣**
- 僅在琴槌接觸期間超取樣（通常 <10 ms）
- 脫離後回到正常取樣率
- 推薦：接觸期間 8x，脫離後 1x

**策略 C：隱式方法**
- 使用向後 Euler 或梯形法
- 無條件穩定但需 Newton 迭代
- 每次迭代包含 powf() 計算，成本較高

**策略 D：限制有效剛度** (推薦用於即時合成)
- 對 K_eff 設上限：K_eff_clamped = min(K_eff, K_eff_max_stable)
- K_eff_max_stable = m_H * (pi * f_s / oversample)^2
- 物理上不完全正確，但對聽感影響極小
- 最簡單且效能最好

> **bloop 實作建議：** 結合策略 B + D。
> 在 note_on 期間使用 4x 超取樣 + 剛度上限。
> 接觸時間通常 < 10 ms，4x 超取樣只增加 ~441 個額外取樣的計算量。

---

## 9. DSP 實作要點

### 9.1 架構設計

```
HammerODE (新 DSP 節點)
    |
    v  F(t) 力脈衝
    |
KarplusStrong (現有弦模型)
    |
    v  y(x_0, t) 弦位移回饋
    |
    +--- 回到 HammerODE
```

HammerODE 的生命週期：
1. `note_on(velocity)` → 設定 v_0，啟動 ODE
2. 每取樣調用 `process_one(y_string)` → 返回 F(t)
3. 接觸結束後 `active = false`，不再計算

### 9.2 參數映射

從 MIDI velocity (0-127) 到琴槌速度：

```
v_0 = 0.5 + (velocity / 127.0) * 5.5    // 0.5 - 6.0 m/s
```

從 MIDI note (0-127) 到琴鍵編號：

```
key_number = midi_note - 20    // A0 = MIDI 21 → key 1
```

然後使用 Smith 公式計算 m_H, K, p, alpha。

### 9.3 效能考量

熱路徑 (process_one) 的注意事項：
- `powf(delta, p)` 是最昂貴的運算。可用快速近似：
  - 若 p 接近整數，展開為乘法鏈
  - 使用 `exp(p * ln(delta))` 的快速版本
  - 預計算查表 (LUT) 用於常見 p 值
- 避免分支預測失敗：用 `max(0, x)` 而非 `if x > 0`
- 琴槌 ODE 只在接觸期間 (<10ms) 活躍，之後零成本
- 超取樣迴圈應展開 (unroll) 以利 SIMD

### 9.4 測試策略

1. **單元測試**：琴槌撞擊剛壁 (y_string = 0)
   - 驗證接觸時間與解析解一致
   - 驗證能量守恆 (無磁滯時)
   - 驗證力脈衝形狀

2. **整合測試**：與 KS 弦耦合
   - 比較 pp/ff 的頻譜差異
   - 驗證 pp 暗、ff 亮
   - A/B 對比靜態激發

3. **音頻測試**：匯出 WAV 聆聽
   - 單音 C4 pp/mf/ff
   - 音階 C2-C7
   - 完整曲目 (starlight_coffee.bloop)

### 9.5 漸進式實作路線

**Phase 1：基本非線性琴槌** (不含磁滯)
- 實作 F = K * delta^p
- Velocity Verlet 積分
- 4x 超取樣 + 剛度限制
- 預計開發時間：1-2 小時

**Phase 2：加入磁滯**
- 實作 Stulov 一階近似
- 驗證力脈衝尾部形狀
- 預計開發時間：30 分鐘

**Phase 3：琴鍵依賴參數**
- Smith 連續公式
- MIDI note → 物理參數映射
- 預計開發時間：30 分鐘

---

## 10. 參考文獻

### 核心文獻

1. **Chaigne, A. & Askenfelt, A. (1994a).** "Numerical simulations of piano strings. I. A physical model for a struck string using finite difference methods." *J. Acoust. Soc. Am.*, 95(2), 1112-1118.
   - 首次完整的鋼琴弦有限差分模型，含非線性琴槌

2. **Chaigne, A. & Askenfelt, A. (1994b).** "Numerical simulations of piano strings. II. Comparisons with measurements and systematic exploration of some hammer-string parameters." *J. Acoust. Soc. Am.*, 95(3), 1631-1640.
   - Table II 提供三組琴槌的 K 和 p 值。模擬使用 176.4 kHz 取樣率。

3. **Boutillon, X. (1988).** "Model for piano hammers: Experimental determination and digital simulation." *J. Acoust. Soc. Am.*, 83(2), 746-754.
   - 首次提出非線性彈簧模型 F = a * (delta)^alpha，alpha 值 2.1, 3.5, 5。

4. **Stulov, A. (1995).** "Hysteretic model of the grand piano hammer felt." *J. Acoust. Soc. Am.*, 97(4), 2577-2585.
   - 完整的磁滯記憶模型，含指數核函數。

5. **Hall, D.E. & Askenfelt, A. (1988).** Piano hammer force-compression measurements.
   - 琴槌力-壓縮靜態測量，p 範圍 1.5-3.5。

### 綜合與參數

6. **Smith, J.O. III.** *Physical Audio Signal Processing.* Stanford CCRMA.
   https://ccrma.stanford.edu/~jos/pasp/
   - 10.2 節 Piano Hammer Modeling。提供 m_H(n), K(n), p(n), alpha(n) 連續公式。

7. **Bank, B. & Sujbert, L. (2003).** "Physically informed signal processing methods for piano sound synthesis: A research overview." *EURASIP J. Adv. Signal Process.*, 2003(10), 941-952.
   - 包含簡化磁滯模型及合成方法概覽。

8. **Chabassier, J. & Duruflé, M. (2012).** "Physical parameters for piano modeling." INRIA Technical Report RT-0425.
   https://inria.hal.science/hal-00688679v2
   - 完整的鋼琴物理參數集，含琴槌、琴弦、響板參數。

9. **Conklin, H.A. Jr. (1996).** "Design and tone in the mechanoacoustic piano." *J. Acoust. Soc. Am.*, 99(6), 3286-3296; 100(1), 695-708; 100(2), 1286-1298.
   - 三篇系列文章。打擊位置、琴槌質量、弦設計的完整數據。

10. **Euphonics.** "Parameter values for piano simulations."
    https://euphonics.org/12-2-1-parameter-values-for-piano-simulations/
    - 綜合各文獻參數的網頁版參考。

### 數位波導耦合

11. **Bank, B. & Sujbert, L. (2002).** "On the nonlinear commuted synthesis of the piano." *Proc. DAFx-02*, Hamburg.
    https://www.dafx.de/paper-archive/2002/DAFX02_Bank_Sujbert_piano_synthesis.pdf

12. **Smith, J.O. III.** "From the Physics of Piano Strings to Digital Waveguides."
    - 波導-琴槌耦合的散射矩陣方法，保證被動性與穩定性。

### 近期研究 (2020+)

13. **Simionato, R., Fasciani, S. & Holm, S. (2023).** "Physics-informed differentiable method for piano modeling." *Front. Signal Process.*, 3, 1276748.
    https://www.frontiersin.org/articles/10.3389/frsip.2023.1276748/full
    - DDSP + 物理約束，自動學習琴槌參數。

14. **Xie, H. (2024).** "Physical Modeling of Piano Sound." arXiv:2409.03481.
    https://arxiv.org/abs/2409.03481
    - 完整的 3D 鋼琴物理模型框架，含琴槌 ODE、剛性弦、響板。

15. **Bank, B. & Chabassier, J. (2019).** "Model-Based Digital Pianos: From Physics to Sound Synthesis." *IEEE Signal Process. Mag.*, 36(1).
    - 從物理到合成的完整綜述，含最新參數表。

16. **Berendes et al. (2023).** "Towards Differentiable Piano Synthesis Based on Physical Modeling." *ISMIR Late-Breaking Demo.*
    https://audiolabs-erlangen.de/resources/MIR/2023-ISMIR-PianoSynth/

### 非線性彈簧測量

17. **Russell, D.A. & Rossing, T.D. (1998).** "Testing the nonlinearity of piano hammers using residual shock spectra." *Acta Acustica*, 84, 967-975.
    https://www.acs.psu.edu/drussell/publications/pianohammer.pdf
    - p 值的實驗測量方法。已用琴槌：2.2-3.5，未用：1.5-2.8。

18. **Russell, D.A.** "The piano hammer as a nonlinear spring."
    https://www.acs.psu.edu/drussell/piano/nonlinearhammer.html
    - 優秀的視覺化教學資源，含力-壓縮測量圖。

---

## 附錄 A：符號表

| 符號 | 描述 | 單位 |
|------|------|------|
| F | 琴槌-琴弦接觸力 | N |
| K | 氈毛剛度係數 | N/m^p |
| p | 非線性剛度指數 | 無量綱 |
| m_H | 琴槌有效質量 | kg |
| eta_H | 琴槌位移 | m |
| v_H | 琴槌速度 | m/s |
| v_0 | 琴槌初始速度 | m/s |
| delta | 氈毛壓縮量 | m |
| y(x,t) | 弦位移 | m |
| x_0 | 打擊點位置 | m |
| L | 弦振動長度 | m |
| x_0/L | 打擊位置比 | 無量綱 |
| tau | 接觸時間 | s |
| alpha | 磁滯鬆弛參數 | s |
| Z | 弦波阻抗 | kg/s |
| T | 弦張力 | N |
| rho_L | 弦線密度 | kg/m |
| n | 琴鍵編號 (1=A0) | 無量綱 |
| dt | 時間步長 | s |
| f_s | 取樣率 | Hz |

---

## 附錄 B：快速參考卡

```
┌─────────────────────────────────────────────┐
│  鋼琴琴槌物理模型 — 快速參考                  │
├─────────────────────────────────────────────┤
│  力學定律:  F = K * max(0, eta - y)^p        │
│  琴槌 ODE:  m_H * eta'' = -F               │
│  積分器:    Velocity Verlet (辛, 二階)       │
│                                             │
│  參數 (C4, key=40):                         │
│    m_H = 7.0 g                              │
│    K   = 4.5e9 N/m^p                        │
│    p   = 3.3                                │
│    x_0/L = 1/7.5 ≈ 0.133                   │
│                                             │
│  速度範圍: 0.5 (pp) → 6.0 (ff) m/s         │
│  接觸時間: ~3.5 ms (pp) → ~1.5 ms (ff)     │
│  超取樣:   4x (176.4 kHz) 推薦              │
│                                             │
│  低音 → 高音趨勢:                            │
│    m_H: 11g → 3.5g  (下降)                  │
│    p:   2.0 → 4.0   (上升)                  │
│    K:   4e8 → 5e12   (急增)                  │
│    x_0/L: 1/8 → 1/14 (下降)                 │
│    tau: 4ms → 0.5ms  (下降)                  │
└─────────────────────────────────────────────┘
```
