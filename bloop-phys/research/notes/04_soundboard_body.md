# 04 共鳴板與共鳴體建模研究報告

## 目錄

1. [鋼琴共鳴板概述](#1-鋼琴共鳴板概述)
2. [模態分解方法](#2-模態分解方法-modal-decomposition)
3. [FDTD 二維網格方法](#3-fdtd-二維網格方法)
4. [共鳴板作為阻抗轉換器](#4-共鳴板作為阻抗轉換器)
5. [吉他共鳴體模態](#5-吉他共鳴體模態)
6. [吉他橋接導納 Y(f)](#6-吉他橋接導納-yf)
7. [參數表](#7-參數表)
8. [演算法虛擬碼](#8-演算法虛擬碼)
9. [模態合成 vs FDTD 比較](#9-模態合成-vs-fdtd-比較)
10. [對 DSP 實作的關鍵啟示](#10-對-dsp-實作的關鍵啟示)
11. [與現有 ModalBank 預設值的比較](#11-與現有-modalbank-預設值的比較)
12. [參考文獻](#12-參考文獻)

---

## 1. 鋼琴共鳴板概述

鋼琴共鳴板是將弦振動轉換為聲音的關鍵元件。它是一塊由雲杉 (spruce) 製成的薄板,
厚度約 7-9.5 mm，安裝於鑄鐵框架上，並以肋條 (ribs) 加固。

### 1.1 材料特性

雲杉是正交各向異性 (orthotropic) 材料，沿纖維方向與橫向的力學性質差異顯著:

| 參數 | 符號 | 典型值 | 單位 | 來源 |
|------|------|--------|------|------|
| 縱向楊氏模量 | E_L | 10-15 GPa | Pa | Chabassier 2012 |
| 徑向楊氏模量 | E_R | 0.5-2.3 GPa | Pa | PMC/MDPI 2024 |
| 剪切模量 | G_LR | 0.6-1.2 GPa | Pa | Chabassier 2012 |
| 密度 | rho | 380-450 kg/m^3 | kg/m^3 | ISMA 2014 |
| 泊松比 | nu_LR | 0.3-0.4 | - | 文獻綜合 |
| 厚度 | h | 7-9.5 mm | m | Conklin, Wogram |
| 損耗因子 | eta | 0.01-0.03 | - | Ege 2013 |

**關鍵觀察**: 雲杉的 E_L/E_R 比值約為 5-20:1，這意味著波在纖維方向傳播速度
遠快於橫向。這種各向異性決定了模態形狀和頻率分布。

### 1.2 共鳴板的兩個振動區間 (Ege & Boutillon 2013)

Ege 等人的研究揭示了鋼琴共鳴板存在兩個截然不同的振動區間:

1. **低頻區 (f < f_lim ~1.1 kHz)**:
   - 共鳴板表現為均質板 (homogeneous plate)
   - 模態可以清晰識別，模態密度較低
   - 模態重疊度 (modal overlap) 從 150 Hz 的 30% 增長到 1 kHz 的 100%
   - 模態形狀為全板範圍的振動模式

2. **高頻區 (f > f_lim ~1.1 kHz)**:
   - 結構波被肋條限制在相鄰肋條之間 (inter-rib confinement)
   - 模態呈局域化 (localized)，可能由於肋條間距和高度的不規則性
   - 模態密度急劇上升
   - 導納 (mobility) 上升 / 阻抗 (impedance) 下降

**f_lim 的物理意義**: 當半波長等於肋條間距時，結構波開始被肋條引導/限制。
以典型肋條間距 ~15 cm、雲杉板速度約 350 m/s 計算:
f_lim ~ c_plate / (2 * d_rib) ~ 350 / (2 * 0.15) ~ 1167 Hz

這與實驗觀測的 ~1.1 kHz 轉折頻率一致。

---

## 2. 模態分解方法 (Modal Decomposition)

### 2.1 基本原理

共鳴板的振動可以分解為一系列獨立的模態 (modes)，每個模態用三個參數描述:

- **頻率 f_k** (Hz): 模態的共振頻率
- **品質因子 Q_k** (無量綱): 反映阻尼，Q = f_k / Delta_f (Delta_f 為半功率頻寬)
- **振幅 A_k** (或增益 g_k): 反映該模態在特定位置的激勵效率和輻射效率

共鳴板響應可表示為並聯二階共振器的疊加:

    H(f) = sum_k [ A_k / (1 - (f/f_k)^2 + j*f/(f_k * Q_k)) ]

其中 j = sqrt(-1)。

在時域中，每個模態等價於一個阻尼簡諧振盪器:

    x_k''(t) + (2*pi*f_k/Q_k) * x_k'(t) + (2*pi*f_k)^2 * x_k(t) = F(t) / m_eff_k

其中 m_eff_k 是模態有效質量。

### 2.2 模態數量與品質

- **低品質 (遊戲/互動應用)**: 10-30 個模態
- **中等品質 (合成器)**: 50-100 個模態
- **高品質 (科學模擬)**: 100-500+ 個模態

**實際考量**: 根據 Ege 等人的研究，在 0-600 Hz 範圍內，模態分析可獲得良好結果。
高於此範圍，模態重疊增加，單一模態的識別和參數提取變得困難。

對於即時合成器，50-100 個模態通常足以捕捉共鳴板的基本聲學特徵。
每個模態需要一個二階 IIR 濾波器 (5 次乘法 + 4 次加法每個樣本)，
100 個模態 = 900 次運算/樣本 = 44100 * 900 ~ 40 MFLOP/s，完全可即時運行。

### 2.3 如何獲取模態參數

#### 方法一: 實驗模態分析 (Experimental Modal Analysis)

Wogram 和 Corradi 等人使用的方法:
1. 在共鳴板上標記測量點網格
2. 用力錘 (配備力感測器) 逐點激勵
3. 用加速度計記錄響應
4. FFT 分析提取頻率、阻尼和模態形狀
5. 高解析度模態分析 (HRMA) 可在模態重疊區間工作 (Ege 2013)

#### 方法二: 有限元分析 (FEM)

使用 FEM 軟體 (如 COMSOL、Abaqus) 對共鳴板幾何體進行網格化，
指定材料參數後求解特徵值問題:

    (K - omega_k^2 * M) * phi_k = 0

其中 K 是剛度矩陣，M 是質量矩陣，omega_k 是角頻率，phi_k 是模態形狀向量。

**Corradi & Miccoli (2010, 2017)** 驗證了 FEM 模型在 300 Hz 以下的精確度良好。

#### 方法三: mesh2faust (Michon & Martin 2017)

mesh2faust 是開源工具，可將 3D 體積網格轉換為 Faust 模態物理模型:

1. 輸入: 3D 體積網格 (如從 CAD 軟體導出)
2. 使用 Vega FEM 進行有限元分析
3. 提取模態頻率、阻尼和模態形狀
4. 生成 Faust DSP 代碼 (並聯二階共振器)

材料參數可配置: 楊氏模量、泊松比、密度、Rayleigh 阻尼係數。
預設材料為鋼; 木材需自定義參數。

**限制**: mesh2faust 假設線性、各向同性材料 (isotropic); 正交各向異性 (orthotropic)
如雲杉需要額外處理。

### 2.4 鋼琴共鳴板典型模態 (Wogram 測量數據)

Wogram 對一架 2.9 m 演奏會三角鋼琴的共鳴板進行了模態分析，
識別出前八個模態:

| 模態 | 頻率 (Hz) | 模態形狀描述 | 估計 Q |
|------|-----------|-------------|--------|
| 1 | 62 | 一個振動最大值，位於前方左三分之一 | 20-40 |
| 2 | 90 | 前半部與後半部反相，橫向節線 | 25-40 |
| 3 | 105 | 類似模態 2，但節線為縱向 | 25-35 |
| 4 | 127 | 四個振動區，三條橫向節線 | 20-30 |
| 5 | 187 | 左部 (低剛度) 運動強烈，三個振動區 | 15-25 |
| 6 | 222 | 左部強烈運動，四個振動區 | 15-25 |
| 7 | 245 | 可識別的振動區，但更複雜 | 10-20 |
| 8 | 325 | 高階模態，振動區難以辨識 | 10-20 |

**注意**: 以上 Q 值為根據 Ege (2013) 損耗因子數據 (eta ~ 1-3%) 估計。
Q = 1/eta，故 Q 約為 33-100。但模態重疊和空氣耦合會降低有效 Q 值。

Wogram 的測量條件: 共鳴板安裝在鋼琴框架上，含弦和鐵板。
第一模態 (49 Hz 為裸板，安裝後升至 62 Hz) 的頻率會因弦和板的附加質量/剛度而改變。

### 2.5 擴展到更高頻率的模態表

根據文獻綜合 (Ege 2013, Boutillon 2013, Corradi 2017)，
以下為典型三角鋼琴共鳴板的模態頻率分布估計:

| 頻率範圍 (Hz) | 預估模態數 | 模態密度 (modes/Hz) | 典型 Q | 輻射效率 |
|---------------|-----------|---------------------|--------|----------|
| 0-100 | 2-3 | ~0.03 | 30-50 | 很低 (< 80 Hz) |
| 100-200 | 3-5 | ~0.04 | 25-40 | 中等 |
| 200-500 | 8-15 | ~0.04 | 15-30 | 中等至高 |
| 500-1000 | 20-40 | ~0.04-0.06 | 10-20 | 高 |
| 1000-2000 | 40-80 | ~0.06-0.10 | 8-15 | 很高 (> 1.4 kHz) |
| 2000-3000 | 50-100 | ~0.08-0.12 | 5-10 | 很高 |

**模態密度轉折**: 在 ~1.1 kHz 處，模態密度從 ~0.04 modes/Hz 急劇上升，
這對應於肋間限制效應的開始。

---

## 3. FDTD 二維網格方法

### 3.1 Kirchhoff 薄板方程

鋼琴共鳴板可建模為 Kirchhoff 薄板 (忽略剪切變形和轉動慣量):

**各向同性薄板**:

    D * nabla^4 w + rho*h * d^2w/dt^2 + sigma * dw/dt = f(x,y,t)

其中:
- w(x,y,t): 橫向位移
- D = E*h^3 / (12*(1-nu^2)): 彎曲剛度
- rho: 密度
- h: 厚度
- sigma: 阻尼係數
- f(x,y,t): 外力 (如弦在橋位置的力)
- nabla^4 = nabla^2(nabla^2): 雙調和運算子 (biharmonic operator)

**正交各向異性薄板** (雲杉共鳴板):

    D_x * d^4w/dx^4 + 2*D_xy * d^4w/(dx^2*dy^2) + D_y * d^4w/dy^4
    + rho*h * d^2w/dt^2 + sigma * dw/dt = f(x,y,t)

其中:
- D_x = E_x * h^3 / (12*(1-nu_xy*nu_yx))
- D_y = E_y * h^3 / (12*(1-nu_xy*nu_yx))
- D_xy = (nu_yx * D_x + nu_xy * D_y) / 2 + G_xy * h^3 / 6

Chabassier (2012) 使用 Reissner-Mindlin 厚板模型，考慮剪切波:

    rho*h * d^2w/dt^2 - div(D * grad(theta)) = f(x,y,t)
    rho*I * d^2theta/dt^2 - kappa*G*h*(grad(w) - theta) + D*nabla^2(theta) = 0

其中 theta 為截面旋轉角，kappa 為剪切修正因子。

### 3.2 有限差分離散化

#### 13 點模板 (Cartesian biharmonic stencil)

對雙調和運算子 nabla^4 w 在矩形網格上的二階精度離散:

```
                    w(i,j+2)
                       |
              w(i-1,j+1) w(i,j+1) w(i+1,j+1)
                   |       |       |
    w(i-2,j) - w(i-1,j) - w(i,j) - w(i+1,j) - w(i+2,j)
                   |       |       |
              w(i-1,j-1) w(i,j-1) w(i+1,j-1)
                       |
                    w(i,j-2)
```

模板係數 (各向同性情形):

    nabla^4 w ≈ (1/h_s^4) * [
        20*w(i,j)
        - 8*(w(i+1,j) + w(i-1,j) + w(i,j+1) + w(i,j-1))
        + 2*(w(i+1,j+1) + w(i-1,j+1) + w(i+1,j-1) + w(i-1,j-1))
        + (w(i+2,j) + w(i-2,j) + w(i,j+2) + w(i,j-2))
    ]

其中 h_s 為空間步長。

#### 時間離散

使用中心差分:

    d^2w/dt^2 ≈ (w^(n+1) - 2*w^n + w^(n-1)) / dt^2

顯式更新方程:

    w^(n+1)(i,j) = 2*w^n(i,j) - w^(n-1)(i,j)
                    - (D*dt^2 / (rho*h)) * nabla^4_h[w^n](i,j)
                    + (dt^2 / (rho*h)) * f^n(i,j)
                    - (sigma*dt / (rho*h)) * (w^n(i,j) - w^(n-1)(i,j))

阻尼項使用後向差分近似以保持顯式格式。

### 3.3 穩定性條件

顯式格式的 CFL 條件 (Bilbao 2009):

    dt <= C_CFL * h_s^2

其中穩定性參數:

    mu = kappa * dt / h_s^2

對於各向同性薄板:

    kappa = sqrt(D / (rho*h))

穩定性要求:

    mu <= 1/sqrt(8)  ≈ 0.354   (各向同性、自由邊界)

**關鍵觀察**: dt 與 h_s^2 成正比 (非線性)。這意味著:
- 空間解析度加倍 (h_s -> h_s/2) 需要時間步長縮小四倍 (dt -> dt/4)
- 總計算量增加 16 倍 (4 倍空間點 x 4 倍時間步)

### 3.4 邊界條件

三種常見邊界條件:

1. **簡支撐 (Simply Supported)**:
   - w = 0 且 nabla^2 w = 0 在邊界上
   - 物理含義: 邊緣位移為零但可自由旋轉
   - 實作: 設 w = 0 在邊界，使用鏡像點處理 nabla^2

2. **固定 (Clamped)**:
   - w = 0 且 dw/dn = 0 在邊界上
   - 物理含義: 邊緣位移和旋轉均為零
   - 鋼琴共鳴板更接近此條件 (邊緣膠合於框架)
   - 實作: 設 w = 0 在邊界和虛擬點

3. **自由 (Free)**:
   - 邊緣無約束，力矩和剪力為零
   - 未膠合的板 (實驗測量情形)
   - 實作最複雜，需特殊處理角點

### 3.5 計算成本

根據 Bilbao (2009) 的估計:

**示例**: 模擬 0.5m x 0.5m 鋼板在 44.1 kHz 取樣率下:

1. 確定最小空間步長 (要解析到 f_max):
   h_s <= sqrt(2*kappa*dt)

   對於 dt = 1/44100 s, kappa = sqrt(D/(rho*h)):
   鋼板: h_s ~ 3 mm
   雲杉板: h_s ~ 1-2 mm (因各向異性需在兩個方向分別考慮)

2. 網格大小:
   鋼板 0.5m: N = 0.5/0.003 ~ 167 x 167 ≈ 28,000 格點
   鋼琴共鳴板 1.5m x 0.6m: N ~ 750 x 300 ≈ 225,000 格點

3. 每時間步運算:
   13 點模板: ~15 次乘法 + 12 次加法/格點
   總計: 225,000 * 27 ~ 6M 運算/時間步

4. 每秒運算:
   44,100 * 6M ~ 264 GFLOP/s

**結論**: 對完整鋼琴共鳴板的 FDTD 模擬，即時運算在單核 CPU 上不可行。
即使 GPU 加速 (Tesla K20 ~ 3.5 TFLOP/s)，也僅能處理小型板或低取樣率。

**備選**: 使用較粗的網格 (犧牲高頻精度) 或混合方法 (低頻模態 + 高頻統計模型)。

---

## 4. 共鳴板作為阻抗轉換器

### 4.1 橋接阻抗 Z_bridge(f)

橋接阻抗定義為弦在橋位置施加的力與橋位置速度之比:

    Z_bridge(f) = F(f) / v(f)

這是共鳴板最重要的參數之一 (Conklin)。

**單共振模型** (JOS Smith):

    R_b(s) = m*s + mu_d + k/s

其中 m 為質量、mu_d 為阻尼係數、k 為彈性係數。
共振頻率 omega_0 = sqrt(k/m)。

**多模態模型**:

    Z_bridge(f) = sum_k [ Z_k(f) ]
    Z_k(f) = m_eff_k * (j*2*pi*f + 2*pi*f_k/Q_k + (2*pi*f_k)^2 / (j*2*pi*f))

或等價地，導納 (admittance):

    Y_bridge(f) = 1/Z_bridge(f) = v(f)/F(f) = sum_k [ A_k / (f_k^2 - f^2 + j*f*f_k/Q_k) ]

### 4.2 橋接阻抗的頻率依賴性

根據 Wogram 和 Conklin 的測量:

- **低頻 (< 200 Hz)**: 阻抗由少數幾個清晰的共振峰主導
- **中頻 (200-1000 Hz)**: 共振峰密度增加，阻抗整體呈下降趨勢
- **高頻 (> 1 kHz)**: 阻抗繼續下降；在肋間限制區域，
  橋上的阻抗遠大於板面阻抗 (在 4 kHz 處約 5 倍)

**橋接阻抗對弦衰減的影響**:

弦-橋介面的反射率:

    rho_b(f) = (Z_bridge(f) - Z_string) / (Z_bridge(f) + Z_string)

其中 Z_string = sqrt(T * rho_L) 為弦的特性阻抗 (T 為張力，rho_L 為線密度)。

**關鍵物理**: 有限橋接阻抗是弦能量損失的主要機制 (Conklin)。
弦的能量損失大部分發生在橋接處，而非直接聲輻射、空氣阻力、內部熱耗散或框架耦合。

橋接阻抗引入的模態衰減時間與頻率平方成反比:

    tau_k ~ 1/f_k^2

這意味著高頻泛音衰減更快——這是鋼琴音色的重要特徵。

### 4.3 輻射效率 vs 頻率

根據 Boutillon & Ege (2013) 的研究:

| 頻率範圍 | 輻射效率 | 物理原因 |
|----------|----------|----------|
| < 80 Hz | 很低 | 板振動波長 >> 聲波波長，近場主導 |
| 100-1000 Hz | 中等至高 | 模態有效輻射面積與聲波波長匹配 |
| > 1400 Hz | 很高 | 板振動波長 ~ 聲波波長 (臨界頻率附近) |

**臨界頻率 (critical frequency)**:

    f_c = c_air^2 / (2*pi) * sqrt(rho*h / D)

在臨界頻率處，板的彎曲波速等於空氣中的聲速，輻射效率達到最大值。

對典型雲杉共鳴板: f_c ~ 1-2 kHz (取決於方向，因各向異性)。

### 4.4 為何 ModalBank (並聯帶通) 與真實共鳴板行為有差異

目前的 ModalBank 使用帶通濾波器 (BPF) 的並聯結構。
這種方法的主要限制:

1. **缺少相位關係**: 真實共鳴板的模態之間有精確的相位關係
   (取決於激勵位置和觀測位置)。並聯 BPF 的相位響應可能不正確。

2. **缺少位置依賴性**: 弦在橋上的不同位置激勵不同模態的效率不同。
   當前設計使用固定增益，不隨音高變化。

3. **無被動性保證**: 真實的導納/阻抗必須是被動的 (passive)，
   即系統不能產生能量。並聯 BPF 的增益如設定不當，
   可能導致人工延長衰減時間或不穩定 (Bank & Karjalainen 2010)。

4. **恆定 Q vs 頻率依賴阻尼**: 真實共鳴板的損耗因子隨頻率變化
   (eta ~ 1-3%)，而目前模型使用固定 Q 值。

5. **共鳴板-空氣耦合**: 真實共鳴板與周圍空氣交互，改變了
   有效阻尼和共振頻率。模態模型中通常將此效應併入有效參數。

---

## 5. 吉他共鳴體模態

### 5.1 三質量模型 (Christensen-Vistisen, Richardson)

吉他低頻響應可用耦合振盪器模型描述。最早由 Christensen & Vistisen (1980)
提出二質量模型 (面板 + 空氣)，後由 Christensen 擴展為三質量模型:

三個耦合元件:
- **面板 (Top plate)**: 質量 m_t，剛度 k_t，阻尼 c_t
- **背板 (Back plate)**: 質量 m_b，剛度 k_b，阻尼 c_b
- **空氣腔 (Air cavity)**: 等效質量 m_a (音孔中的空氣柱)，
  彈性 k_a (腔內空氣的壓縮性)

這三個元件通過空氣腔耦合，形成三個耦合模態:
1. **第一耦合模態 (~95-100 Hz)**: 面板和空氣同相運動
2. **第二耦合模態 (~190-200 Hz)**: 面板和空氣反相運動
3. **第三耦合模態 (~250+ Hz)**: 涉及背板運動

### 5.2 三質量模型參數 (典型古典吉他)

根據 Richardson 等人的測量:

| 參數 | 符號 | 典型值 | 單位 |
|------|------|--------|------|
| 面板有效質量 | m_t | ~0.08 | kg |
| 面板有效面積 | A_t | ~0.055 | m^2 |
| 面板剛度 | k_t | ~70,000 | N/m |
| 面板 Q 值 | Q_t | 20-30 | - |
| Helmholtz 頻率 | f_H | ~100 (取決於體積和音孔) | Hz |
| 耦合模態 1 頻率 | f_1 | ~97 | Hz |
| 耦合模態 2 頻率 | f_2 | ~200 | Hz |

面板無空氣耦合時的固有頻率: f_t ~ 150 Hz (k_t = 70 kN/m, m_t = 0.08 kg)。
空氣耦合將此頻率分裂為 ~97 Hz 和 ~200 Hz 兩個峰。

### 5.3 古典吉他共鳴體模態詳表

以下綜合 Wright (1996)、Hill et al. (2004)、Richardson 等人的測量數據:

| 模態名稱 | 描述 | 頻率 (Hz) | Q 值 | 輻射類型 |
|----------|------|-----------|------|----------|
| A0 (Helmholtz) | 空氣腔共振 (空氣進出音孔) | 90-120 | 10-15 | 單極 (monopole) |
| T(1,1)_1 | 面板基頻 + 空氣同相 | 95-110 | 15-25 | 強單極 |
| T(1,1)_2 | 面板基頻 + 空氣反相 | 180-210 | 20-30 | 強單極 |
| T(2,1) | 面板橫向偶極 | 280-350 | 15-25 | 偶極 (dipole) |
| T(1,2) | 面板縱向偶極 | 350-450 | 12-20 | 偶極 |
| T(3,1) | 面板橫向三極 | 450-550 | 12-18 | 弱輻射 |
| T(2,2) | 面板四極 | 550-700 | 10-15 | 四極 (quadrupole) |
| B(1,1) | 背板基頻 | 200-250 | 15-25 | 單極 (通過空氣腔) |

**模態命名規則**: T(m,n) 表示面板 (Top) 的模態，m 為橫向 (沿弦方向)
反節區數，n 為縱向反節區數。B 為背板，A 為空氣腔。

### 5.4 T(1,1) 分裂現象

吉他獨特的聲學特徵之一是 T(1,1) 模態的分裂。
未耦合的面板基頻 (~150 Hz) 與 Helmholtz 共振 (~100 Hz) 耦合後，
產生兩個模態:

- **T(1,1)_1** (~95-110 Hz): 面板和空氣同相振動。
  空氣體積變化大，強單極輻射。即 "低沉的共鳴"。

- **T(1,1)_2** (~190-210 Hz): 面板和空氣反相振動。
  面板向外推而空氣向內吸 (反之亦然)，但由於不完全抵消
  仍有淨體積變化。即 "溫暖的木質音色"。

這兩個峰之間的頻率比和振幅比決定了吉他的基本音色特徵。
Wright (1996) 發現增強 100-200 Hz 範圍內的低頻共振
不僅使聲音更響亮，也使聽感更明亮。

### 5.5 Dreadnought 鋼弦吉他 vs 古典吉他

| 特徵 | 古典吉他 | Dreadnought 鋼弦 |
|------|----------|------------------|
| 體積 | ~12-14 L | ~16-20 L |
| Helmholtz 頻率 | 95-110 Hz | 85-100 Hz |
| T(1,1)_2 頻率 | 190-210 Hz | 170-195 Hz |
| 面板材料 | 雪松/雲杉 | 雲杉 |
| X 型支撐 | 無 (扇形支撐) | 有 |
| 典型面板 Q | 20-30 | 18-25 |
| 聲音特徵 | 溫暖、圓潤 | 大聲、明亮 |

---

## 6. 吉他橋接導納 Y(f)

### 6.1 定義與測量

橋接導納 (driving-point admittance) 定義為:

    Y(f) = v(f) / F(f) = 1 / Z(f)

測量方法:
1. 在橋上弦固定點處用力錘敲擊 (配備力感測器)
2. 在同一點用加速度計記錄振動
3. 計算頻率響應函數 H(f) = X(f) / F(f)
4. 導納 = j*omega * H(f)

### 6.2 頻率依賴耦合的問題

目前 bloop 的 `STRING_BODY_COUPLING = 5%` 是恆定值，
這在物理上是不準確的。真實的弦-體耦合是頻率依賴的:

**弦→橋的力傳遞**:

    F_bridge(f) = Z_bridge(f) * v_bridge(f)

其中 v_bridge 是弦端點的速度。

**弦端點的反射率**:

    |rho(f)|^2 = |(Z_bridge(f) - Z_string)/(Z_bridge(f) + Z_string)|^2

能量傳輸係數:

    T(f) = 1 - |rho(f)|^2 = 4*R_bridge(f)*Z_string / |Z_bridge(f) + Z_string|^2

其中 R_bridge 是 Z_bridge 的實部。

**物理含義**:
- 當 Z_bridge(f) >> Z_string: |rho| -> 1，幾乎全反射，弦幾乎不損失能量
- 當 Z_bridge(f) ~ Z_string: |rho| -> 0，最大能量傳輸
- 在共振頻率處 Z_bridge 最小 (導納最大)，能量傳輸最大

典型古典吉他:
- Z_string ~ 0.3-0.5 kg/s (鑄弦) 到 0.1-0.3 kg/s (鋼弦)
- Z_bridge 在共振處: ~1-10 kg/s
- Z_bridge 在非共振處: ~10-100 kg/s

因此:
- **共振頻率處**: T(f) ~ 0.1-0.5 (10-50% 能量/反射)
  - 弦的泛音若接近共振體模態，衰減會更快
- **非共振處**: T(f) ~ 0.01-0.05 (1-5% 能量/反射)
  - 弦的非共振泛音衰減較慢

**結論**: 恆定 5% 耦合只是粗略近似。
正確的做法是使用頻率依賴的導納/阻抗模型。

### 6.3 被動導納合成 (Bank & Karjalainen 2010)

Bank 和 Karjalainen 提出了被動導納矩陣建模方法:

1. **模態分解**: 從測量的橋接導納中提取模態參數
   (頻率 f_k、阻尼 alpha_k、複數振幅 A_k)

2. **數位濾波器合成**: 每個模態用一個二階數位共振器實現:

   H_k(z) = (b_0 + b_1*z^-1) / (1 - 2*r_k*cos(theta_k)*z^-1 + r_k^2*z^-2)

   其中:
   - r_k = exp(-pi * B_k / f_s)  (極點半徑，B_k 為頻寬)
   - theta_k = 2*pi * f_k / f_s  (極點角度)
   - f_s 為取樣率

3. **被動性保證**: 確保合成的導納函數是正實的 (positive real)，
   即 Re[Y(f)] >= 0 對所有頻率成立。
   這保證系統不會產生能量，從而保證穩定性。

4. **二維擴展**: 對於考慮橫向和縱向弦偏振的情況，
   導納矩陣為 2x2:

   [v_x]   [Y_xx(f)  Y_xy(f)] [F_x]
   [v_y] = [Y_yx(f)  Y_yy(f)] [F_y]

   使用半正定矩陣分解確保被動性。

---

## 7. 參數表

### 7.1 鋼琴共鳴板模態參數 (建議合成器用)

以下為基於文獻的合成器用簡化模態表。
注意: 真實共鳴板有數百個模態; 這裡僅列出對音色影響最大的模態。

**12 模態簡化模型** (適合即時合成):

| # | 模態 | 頻率 (Hz) | Q 值 | 增益 | 來源/依據 |
|---|------|-----------|------|------|-----------|
| 0 | (1,1) | 65 | 30 | 0.3 | Wogram: 62 Hz; 低輻射效率故增益低 |
| 1 | (2,1) | 90 | 30 | 0.6 | Wogram: 90 Hz; 開始有效輻射 |
| 2 | (1,2) | 110 | 25 | 0.7 | Wogram: 105 Hz |
| 3 | (2,2) | 130 | 22 | 0.8 | Wogram: 127 Hz |
| 4 | (3,1) | 190 | 20 | 1.0 | Wogram: 187 Hz; 高輻射效率 |
| 5 | (1,3) | 225 | 18 | 0.9 | Wogram: 222 Hz |
| 6 | (3,2) | 330 | 15 | 0.6 | 估計; 中頻輻射區 |
| 7 | (2,3) | 480 | 12 | 0.45 | 估計; 中頻區 |
| 8 | (4,1) | 650 | 10 | 0.35 | 估計 |
| 9 | (3,3) | 900 | 8 | 0.25 | 估計; 接近 f_lim |
| 10 | (4,2) | 1200 | 6 | 0.15 | 肋間限制開始 |
| 11 | high | 1800 | 5 | 0.08 | 高頻統計型響應 |

**與現有 piano_soundboard 預設的對比** (見第 11 節)。

### 7.2 古典吉他共鳴體模態參數

**7 模態模型** (基於 Wright 1996 / Hill 2004 / Richardson):

| # | 模態 | 頻率 (Hz) | Q 值 | 增益 | 輻射類型 | 來源 |
|---|------|-----------|------|------|----------|------|
| 0 | A0/Helmholtz | 98 | 12 | 0.9 | 單極 | Wright; Christensen |
| 1 | T(1,1)_1 | 105 | 18 | 1.0 | 強單極 | Richardson; 三質量模型 |
| 2 | T(1,1)_2 | 198 | 25 | 0.8 | 單極 | Richardson; 三質量模型 |
| 3 | T(2,1) | 320 | 20 | 0.5 | 偶極 | Hill 2004 |
| 4 | T(1,2) | 420 | 15 | 0.35 | 偶極 | Hill 2004 |
| 5 | T(3,1) | 530 | 14 | 0.2 | 弱 | 估計 |
| 6 | T(2,2) | 680 | 10 | 0.12 | 四極 | 估計 |

**Dreadnought 鋼弦吉他 7 模態模型**:

| # | 模態 | 頻率 (Hz) | Q 值 | 增益 | 來源 |
|---|------|-----------|------|------|------|
| 0 | A0/Helmholtz | 90 | 10 | 1.0 | 較大體積 → 較低頻率 |
| 1 | T(1,1)_1 | 100 | 15 | 0.9 | X 支撐影響 |
| 2 | T(1,1)_2 | 185 | 22 | 0.85 | |
| 3 | T(2,1) | 300 | 17 | 0.55 | |
| 4 | T(1,2) | 400 | 13 | 0.35 | |
| 5 | T(3,1) | 510 | 12 | 0.22 | |
| 6 | T(2,2) | 650 | 10 | 0.13 | |

---

## 8. 演算法虛擬碼

### 8.1 模態合成演算法 (ModalBank)

```
// 初始化
struct Mode {
    freq: f32,      // 共振頻率 (Hz)
    q: f32,         // 品質因子
    gain: f32,      // 增益
    // 二階 IIR 濾波器係數 (帶通)
    b0, b1, b2: f32,
    a1, a2: f32,
    // 狀態變數 (Direct Form II Transposed)
    z1, z2: f32,
}

struct ModalBank {
    modes: Vec<Mode>,
    sample_rate: f32,
}

// 計算帶通濾波器係數 (Cookbook BPF)
fn compute_bpf_coefficients(freq, q, sample_rate) -> (b0,b1,b2,a1,a2) {
    w0 = 2 * PI * freq / sample_rate
    alpha = sin(w0) / (2 * q)

    b0 =  alpha
    b1 =  0
    b2 = -alpha
    a0 =  1 + alpha
    a1 = -2 * cos(w0)
    a2 =  1 - alpha

    // 正規化
    return (b0/a0, b1/a0, b2/a0, a1/a0, a2/a0)
}

// 單樣本處理 (Direct Form II Transposed)
fn process_one(mode: &mut Mode, input: f32) -> f32 {
    output = mode.b0 * input + mode.z1
    mode.z1 = mode.b1 * input - mode.a1 * output + mode.z2
    mode.z2 = mode.b2 * input - mode.a2 * output
    return output * mode.gain
}

// ModalBank 單樣本處理
fn bank_process_one(bank: &mut ModalBank, input: f32) -> f32 {
    output = 0.0
    for mode in &mut bank.modes {
        output += process_one(mode, input)
    }
    return output
}
```

**計算複雜度**: N_modes 個模態，每個模態 5 乘法 + 4 加法 = 9 運算/樣本。
總計: 9 * N_modes 運算/樣本。

對 7 模態吉他: 63 運算/樣本 ~ 2.8 MFLOP/s @ 44.1 kHz
對 12 模態鋼琴: 108 運算/樣本 ~ 4.8 MFLOP/s @ 44.1 kHz
對 100 模態高品質: 900 運算/樣本 ~ 40 MFLOP/s @ 44.1 kHz

### 8.2 FDTD 2D 薄板演算法

```
// 板參數
struct PlateParams {
    Lx, Ly: f32,           // 板的尺寸 (m)
    D: f32,                // 彎曲剛度 (N*m)
    rho_h: f32,            // 面密度 rho*h (kg/m^2)
    sigma: f32,            // 阻尼係數 (1/s)
    sample_rate: f32,
}

// FDTD 狀態
struct PlateState {
    Nx, Ny: usize,         // 網格點數
    h_s: f32,              // 空間步長 (m)
    dt: f32,               // 時間步長 (s)
    w_curr: Vec<Vec<f32>>, // 當前時間步 w^n
    w_prev: Vec<Vec<f32>>, // 上一時間步 w^(n-1)
    w_next: Vec<Vec<f32>>, // 下一時間步 w^(n+1) (計算用)
}

// 初始化
fn init(params: PlateParams) -> PlateState {
    kappa = sqrt(params.D / params.rho_h)
    dt = 1.0 / params.sample_rate

    // 穩定性條件: h_s >= sqrt(2 * kappa * dt * sqrt(2))
    // (包含安全餘裕)
    h_s = 2.0 * sqrt(kappa * dt)  // 略大於最小值

    Nx = floor(params.Lx / h_s) as usize
    Ny = floor(params.Ly / h_s) as usize

    // 分配網格 (含 2 層邊界虛擬點)
    allocate w_curr, w_prev, w_next as (Nx+4) x (Ny+4) grids

    return PlateState { Nx, Ny, h_s, dt, w_curr, w_prev, w_next }
}

// 13 點雙調和模板 (各向同性)
fn biharmonic(w: &Vec<Vec<f32>>, i: usize, j: usize, h_s: f32) -> f32 {
    h4 = h_s * h_s * h_s * h_s
    return (1.0 / h4) * (
        20.0 * w[i][j]
        - 8.0 * (w[i+1][j] + w[i-1][j] + w[i][j+1] + w[i][j-1])
        + 2.0 * (w[i+1][j+1] + w[i-1][j+1] + w[i+1][j-1] + w[i-1][j-1])
        + w[i+2][j] + w[i-2][j] + w[i][j+2] + w[i][j-2]
    )
}

// 時間步進 (一個取樣點)
fn step(state: &mut PlateState, params: &PlateParams,
        force_x: usize, force_y: usize, force_val: f32) -> f32 {

    mu = params.D * state.dt * state.dt / (params.rho_h * state.h_s.powi(4))
    sigma_dt = params.sigma * state.dt

    for i in 2..state.Nx+2 {
        for j in 2..state.Ny+2 {
            biharm = biharmonic(&state.w_curr, i, j, state.h_s)

            // 外力 (如弦的力集中在橋位置)
            f_ij = if i == force_x+2 && j == force_y+2 { force_val } else { 0.0 }

            // 顯式更新
            state.w_next[i][j] = (
                (2.0 - sigma_dt) * state.w_curr[i][j]
                - (1.0 - sigma_dt) * state.w_prev[i][j]
                - mu * biharm * state.h_s.powi(4)
                + state.dt * state.dt / params.rho_h * f_ij
            ) / (1.0 + sigma_dt)
        }
    }

    // 應用邊界條件 (簡支撐)
    apply_simply_supported_bc(&mut state.w_next, state.Nx, state.Ny)

    // 讀取觀測點的輸出 (如共鳴板中心)
    output = state.w_next[state.Nx/2 + 2][state.Ny/2 + 2]

    // 輪換緩衝區
    swap(state.w_prev, state.w_curr)
    swap(state.w_curr, state.w_next)

    return output
}

// 簡支撐邊界條件
fn apply_simply_supported_bc(w: &mut Vec<Vec<f32>>, Nx: usize, Ny: usize) {
    // w = 0 在邊界
    // 鏡像點用於 nabla^2 w = 0 條件
    for i in 0..Nx+4 {
        w[i][1] = 0.0;  w[i][Ny+2] = 0.0     // y 邊界
        w[i][0] = -w[i][2]                      // 鏡像 (nabla^2 = 0)
        w[i][Ny+3] = -w[i][Ny+1]
    }
    for j in 0..Ny+4 {
        w[1][j] = 0.0;  w[Nx+2][j] = 0.0     // x 邊界
        w[0][j] = -w[2][j]
        w[Nx+3][j] = -w[Nx+1][j]
    }
}
```

**計算複雜度**: N_x * N_y 格點，每格點 ~27 運算/時間步。
以 200x100 格點為例: 20,000 * 27 = 540,000 運算/樣本 ~ 23.8 GFLOP/s @ 44.1 kHz。

---

## 9. 模態合成 vs FDTD 比較

| 特性 | 模態合成 (ModalBank) | FDTD 2D 網格 |
|------|---------------------|--------------|
| **品質 (低頻 < 500 Hz)** | 高 (若模態參數準確) | 很高 (物理精確) |
| **品質 (高頻 > 1 kHz)** | 需要大量模態 | 高 (自然產生高頻模態) |
| **計算成本 (7 模態)** | ~3 MFLOP/s | N/A |
| **計算成本 (50 模態)** | ~20 MFLOP/s | N/A |
| **計算成本 (小板 50x50)** | N/A | ~3 GFLOP/s |
| **計算成本 (鋼琴共鳴板)** | N/A | ~50-260 GFLOP/s |
| **即時可行性** | 易 (100+ 模態仍可即時) | 困難 (需 GPU) |
| **參數化靈活性** | 高 (可獨立調整每個模態) | 低 (需改變物理參數) |
| **物理精確度** | 中 (近似、有限模態數) | 高 (自然包含所有物理) |
| **非線性支持** | 困難 (需特殊處理) | 自然 (可在方程中加入) |
| **位置依賴性** | 手動設定增益 | 自然 (不同格點有不同響應) |
| **橫向耦合** | 不支持 | 自然支持 |
| **記憶體需求** | 低 (~100 bytes/模態) | 高 (~4 bytes * N_x * N_y * 3) |
| **預計算需求** | 需要模態參數 (FEM/實驗) | 僅需物理參數 |
| **SIMD 向量化** | 良好 (並行模態) | 良好 (並行格點) |

### 結論

對於即時合成器 (如 bloop):
- **模態合成是實際選擇**。7-12 個模態提供足夠的音色複雜性，
  計算成本極低，且易於參數化控制。
- FDTD 適合離線研究和參數提取，不適合即時多聲部合成。
- **混合方法**: 使用 FDTD (或 FEM + mesh2faust) 預計算模態參數，
  然後在即時合成中使用模態合成。這是目前最佳實踐。

---

## 10. 對 DSP 實作的關鍵啟示

### 10.1 鋼琴共鳴板

1. **Q 值應更高**: 目前 piano_soundboard 預設 Q 值為 1.8-7.0，
   遠低於文獻值 (Q ~ 10-50)。低 Q 使共鳴板響應過於寬頻，
   缺乏共振特徵。建議: 低頻模態 Q=20-40，中頻 Q=10-20，高頻 Q=5-10。

2. **頻率需調整**: Wogram 的實測值 (62, 90, 105, 127, 187, 222, 245, 325 Hz)
   與目前預設 (80, 155, 210, 295, 390, 500, 650, 850, 1100, 1400, 1800, 2400)
   在低頻差異顯著。

3. **增益分配需考慮輻射效率**: < 80 Hz 輻射效率很低，
   增益應低; 100-1000 Hz 中等; > 1.4 kHz 很高。
   目前的增益分配未反映此趨勢。

4. **考慮位置依賴性**: 不同弦在橋上的位置不同，
   激勵不同模態的效率不同。高音弦接近橋的末端，
   主要激勵高頻模態; 低音弦接近橋的中部，激勵低頻模態更有效。
   可用音高相關的增益調變實現此效果。

5. **共鳴板-空氣耦合**: 考慮在模態模型中加入
   頻率依賴的阻尼 (而非恆定 Q)，以模擬輻射損耗隨頻率增加的效應。

### 10.2 吉他共鳴體

1. **Helmholtz 和 T(1,1) 是兩個獨立但耦合的峰**: 目前的 classical_guitar
   預設正確地分別處理了這兩個峰 (95 Hz 和 195 Hz)，但 Q 值可更精確。
   A0: Q=12 (目前值，合理); T(1,1)_2: Q=25 (目前值，合理)。

2. **增加背板模態**: 目前模型缺少 B(1,1) 背板模態 (~220 Hz)。
   對古典吉他，背板耦合通過空氣腔影響總響應。

3. **頻率依賴耦合取代恆定 5%**: 目前的 STRING_BODY_COUPLING = 0.05
   應替換為頻率依賴的耦合。最簡單的改進:
   對每個弦泛音，查找最近的共鳴體模態，
   根據頻率差異調整耦合強度。

4. **Commuted Synthesis 作為替代**: JOS Smith 的 commuted synthesis
   可將共鳴體的脈衝響應預錄為波表 (wavetable)，
   直接卷積到激勵信號中。這避免了高階濾波器的計算成本，
   但犧牲了即時參數調整的靈活性。
   對需要固定音色的應用 (如採樣式合成器) 更合適。

### 10.3 通用建議

1. **被動性檢查**: 若共鳴板模型連接到弦模型 (而非簡單的信號混合)，
   必須確保導納函數的被動性。否則可能出現能量增長和不穩定。
   Bank & Karjalainen (2010) 提出的方法可作為參考。

2. **激勵方式**: 共鳴體需要寬頻激勵 (脈衝或噪聲突發) 來啟動所有模態。
   目前 AcousticGuitar 的 note_on 噪聲突發方法是正確的。
   但持續的弦→體耦合 (5%) 只傳遞弦的諧波頻率，
   不會激勵非諧波相關的共鳴體模態。

3. **SIMD 優化**: ModalBank 的並行結構天然適合 SIMD。
   可將多個模態的濾波器狀態打包為 SIMD 向量，
   一次處理 4 個 (SSE) 或 8 個 (AVX) 模態。

---

## 11. 與現有 ModalBank 預設值的比較

### 11.1 classical_guitar 預設

| # | 模態 | 目前 freq | 文獻 freq | 目前 Q | 文獻 Q | 目前 gain | 建議 gain |
|---|------|-----------|-----------|--------|--------|-----------|-----------|
| 0 | A0 | 95 | 90-110 | 12 | 10-15 | 1.0 | 0.9 |
| 1 | T(1,1)_1 | 195 | 95-110* | 25 | 15-25 | 0.8 | 1.0 |
| 2 | T(1,1)_2 | 230 | 190-210 | 20 | 20-30 | 0.5 | 0.8 |
| 3 | T(2,1) | 350 | 280-350 | 18 | 15-25 | 0.4 | 0.5 |
| 4 | T(1,2) | 440 | 350-450 | 12 | 12-20 | 0.3 | 0.35 |
| 5 | T(3,1) | 550 | 450-550 | 15 | 12-18 | 0.2 | 0.2 |
| 6 | T(2,2) | 700 | 550-700 | 10 | 10-15 | 0.15 | 0.12 |

*注意: 目前的模態 1 (195 Hz, 標記為 "T(1,1)_1") 實際上對應文獻中的 T(1,1)_2。
真正的 T(1,1)_1 在 ~100 Hz，與 Helmholtz 模態 (95 Hz) 非常接近。
在三質量模型中，A0 和 T(1,1)_1 是同一耦合系統的兩個模態。

**主要問題**:
- 缺少 T(1,1)_1 模態 (~105 Hz)。目前只有 A0 (95 Hz) 和 T(1,1)_2 (195/230)。
  應在 ~105 Hz 增加一個模態 (Q=18, gain=1.0)。
- T(1,1)_2 頻率偏高 (230 vs 198 Hz)。建議降至 ~200 Hz。

### 11.2 piano_soundboard 預設

| # | 目前 freq | 目前 Q | 建議 freq | 建議 Q | 差異說明 |
|---|-----------|--------|-----------|--------|----------|
| 0 | 80 | 3.0 | 65 | 30 | 頻率偏高，Q 值過低 |
| 1 | 155 | 7.0 | 90 | 30 | 頻率嚴重偏高 |
| 2 | 210 | 6.0 | 110 | 25 | 頻率偏高 |
| 3 | 295 | 5.5 | 130 | 22 | 頻率偏高 |
| 4 | 390 | 5.0 | 190 | 20 | 頻率偏高 |
| 5 | 500 | 4.5 | 225 | 18 | 頻率偏高 |
| 6 | 650 | 4.0 | 330 | 15 | |
| 7 | 850 | 3.5 | 480 | 12 | |
| 8 | 1100 | 3.0 | 650 | 10 | |
| 9 | 1400 | 2.5 | 900 | 8 | |
| 10 | 1800 | 2.0 | 1200 | 6 | |
| 11 | 2400 | 1.8 | 1800 | 5 | |

**主要問題**:
1. **Q 值全部過低** (1.8-7 vs 建議 5-30)。
   這使共鳴板響應過於寬頻模糊，缺乏共振特徵感。
   低 Q 的原因可能是擔心與音符頻率產生打拍 (beating)，
   但這恰恰是鋼琴的物理特徵之一。

2. **低頻模態頻率偏高**。Wogram 的實測第一模態為 62 Hz，
   目前使用 80 Hz。前 6 個模態應密集在 60-225 Hz 範圍內
   (根據 Wogram: 62, 90, 105, 127, 187, 222)。

3. **增益分配未反映輻射效率**。< 80 Hz 輻射效率低，
   應降低增益; 100-300 Hz 是最有效的輻射區，應有最高增益。

### 11.3 dreadnought 預設

Dreadnought 預設的問題與 classical_guitar 類似，
但整體參數更合理。主要建議:
- 增加 T(1,1)_1 模態 (~100 Hz)
- 適當提高 A0 的 Q 值

---

## 12. 參考文獻

### 鋼琴共鳴板

1. **Wogram, K.** "The strings and the soundboard." In Five Lectures on the
   Acoustics of the Piano, ed. A. Askenfelt. Royal Swedish Academy of Music, 1990.
   URL: https://www.speech.kth.se/music/5_lectures/wogram/modal.html

2. **Conklin, H.A.** "Design and tone in the mechanoacoustic piano."
   Journal of the Acoustical Society of America, 1996.
   URL: https://www.speech.kth.se/music/5_lectures/conklin/howdoes.html

3. **Giordano, N. & Jiang, M.** "Physical Modeling of the Piano."
   EURASIP Journal on Advances in Signal Processing, 2004.
   URL: https://asp-eurasipjournals.springeropen.com/articles/10.1155/S111086570440105X

4. **Ege, K., Boutillon, X., & David, B.** "Vibroacoustics of the piano soundboard:
   (Non)linearity and modal properties in the low- and mid-frequency ranges."
   Journal of Sound and Vibration, 2013.
   URL: https://arxiv.org/abs/1212.2323

5. **Boutillon, X. & Ege, K.** "Vibroacoustics of the piano soundboard:
   Reduced models, mobility synthesis, and acoustical radiation regime."
   Journal of Sound and Vibration, 2013.
   URL: https://arxiv.org/abs/1305.3057

6. **Chabassier, J.** "Modélisation et simulation numérique d'un piano par
   modèles physiques." Ph.D. thesis, École Polytechnique, 2012.
   URL: https://pastel.hal.science/pastel-00690351

7. **Corradi, R. et al.** "Modal analysis of a grand piano soundboard."
   Proceedings of ISMA 2010.
   URL: https://past.isma-isaac.be/downloads/isma2010/papers/isma2010_0202.pdf

8. **Corradi, R. et al.** "Modal analysis of a grand piano soundboard at
   successive manufacturing stages." Applied Acoustics, 2017.

9. **Bensa, J.** "Analysis and synthesis of piano sounds using physical and
   signal models." Ph.D. thesis, Université de la Méditerranée, 2003.

10. **Bank, B. & Sujbert, L.** "Generation of longitudinal vibrations in piano
    strings: From physics to sound synthesis." JASP, 2003.
    URL: https://home.mit.bme.hu/~bank/publist/jasp03.pdf

### 吉他共鳴體

11. **Wright, H.** "The Acoustics and Psychoacoustics of the Guitar."
    Ph.D. thesis, Cardiff University, 1996.
    URL: http://www.hakwright.co.uk/thesis.html

12. **Hill, T.J.W., Richardson, B.E., & Richardson, S.J.** "Acoustics of the
    classical guitar." In Acoustics of the Guitar, Proceedings of the Institute
    of Acoustics, 2004.

13. **Richardson, B.E.** "The three-mass model for the classical guitar revisited."
    HAL archives, 2013.
    URL: https://hal.science/hal-00811279v1/document

14. **Christensen, O. & Vistisen, B.B.** "Simple model for low-frequency guitar
    function." Journal of the Acoustical Society of America, 1980.
    URL: https://backend.orbit.dtu.dk/ws/files/3580072/Vitsten.pdf

15. **Derveaux, G., Chaigne, A., Joly, P., & Bécache, E.** "Time-domain
    simulation of a guitar: model and method." JASA, 2003.
    URL: https://hal.science/hal-00989042

16. **Bank, B. & Karjalainen, M.** "Passive admittance matrix modeling for
    guitar synthesis." Proc. DAFx-10, 2010.
    URL: https://dafx10.iem.at/proceedings/papers/BankKarjalainen_DAFx10_P60.pdf

### FDTD 與數值方法

17. **Bilbao, S.** "Numerical Sound Synthesis: Finite Difference Schemes and
    Simulation in Musical Acoustics." Wiley, 2009.
    URL: https://ccrma.stanford.edu/~bilbao/nsstop.html

18. **Hamilton, B.** "Finite difference schemes on hexagonal grids for thin
    linear plates." Proc. DAFx-14, 2014.
    URL: https://dafx14.fau.de/papers/dafx14_brian_hamilton_finite_difference_schemes.pdf

### 工具與方法

19. **Michon, R. & Martin, S.** "MESH2FAUST: a Modal Physical Model Generator
    for the Faust Programming Language." Proc. ICMC, 2017.
    URL: https://ccrma.stanford.edu/~rmichon/publications/doc/ICMC17-mtf.pdf

20. **Smith, J.O.** "Physical Audio Signal Processing." Online book, Stanford CCRMA.
    URL: https://ccrma.stanford.edu/~jos/pasp/
    - Commuted Synthesis: https://ccrma.stanford.edu/~jos/pasp/Commuted_Synthesis.html
    - Bridge Modeling: https://www.dsprelated.com/freebooks/pasp/Bridge_Modeling.html
    - Guitar Bridge Admittance: https://www.dsprelated.com/freebooks/pasp/Building_Synthetic_Guitar_Bridge.html

21. **Zhang, M.** "A Survey of Piano Modeling." Stanford CCRMA report, 2019.
    URL: https://ccrma.stanford.edu/~zhangmf/420a/Piano_Modeling.pdf
