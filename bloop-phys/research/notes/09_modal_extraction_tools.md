# 09 — 模態參數萃取工具與已發表數據調查

> bloop-phys 物理建模合成器 — 模態參數取得策略
> 日期：2026-03-07
> 目的：評估 mesh2faust 工具鏈、替代 FEM 工具、已發表模態數據，為 bloop-phys 的共鳴體建模選擇最佳參數來源

---

## 目錄

1. [mesh2faust 工具鏈](#1-mesh2faust-工具鏈)
2. [替代 FEM 工具](#2-替代-fem-工具)
3. [已發表模態數據（直接使用，無需執行 FEM）](#3-已發表模態數據)
4. [3D 模型來源](#4-3d-模型來源)
5. [bloop-phys 建議方案](#5-bloop-phys-建議方案)
6. [GPL 合規分析](#6-gpl-合規分析)
7. [參考文獻](#7-參考文獻)

---

## 1. mesh2faust 工具鏈

### 1.1 概述

mesh2faust 是 Faust 生態系中的開源模態物理模型產生器，由 Romain Michon (Stanford CCRMA)
和 Sara R. Martin 於 2017 年開發。它將 3D 網格（.obj 格式）轉換為 Faust DSP 程式碼，
中間經過有限元素分析 (FEM) 萃取模態參數。

**核心管線：**

```
3D 網格 (.obj)
    │
    ▼
[Vega FEM] ── 體積網格化 (tetrahedral meshing)
    │
    ▼
[特徵值分析] ── 計算振動模態
    │
    ▼
[模態參數萃取] ── 頻率、增益、T60 衰減
    │
    ▼
[Faust 程式碼生成] ── 並聯二階共振濾波器組
```

**來源：**
- GitHub: [grame-cncm/faust/tools/physicalModeling/mesh2faust](https://github.com/grame-cncm/faust/tree/master-dev/tools/physicalModeling/mesh2faust)
- 論文: Michon, Martin & Smith, "MESH2FAUST: a Modal Physical Model Generator for the Faust Programming Language — Application to Bell Modeling", ICMC 2017

### 1.2 FEM 引擎

mesh2faust 內建了 Vega FEM 的輕量改版（已包含在 repository 中，無需另外安裝）。
Vega FEM 是 USC 開發的 C++ 3D 可變形物體模擬函式庫。

**FEM 流程：**

1. **網格輸入**：接受 .obj 格式的體積網格（世界單位為公尺）
2. **四面體化**：Vega FEM 將表面網格轉換為體積四面體網格
3. **質量/剛度矩陣組裝**：基於材料參數 (Young's modulus, Poisson ratio, density)
4. **廣義特徵值求解**：求解 K*x = lambda*M*x，得到特徵值 (eigenvalues) 和特徵向量 (eigenvectors)
5. **模態頻率**：由特徵值計算 f_k = sqrt(lambda_k) / (2*pi)
6. **模態增益**：由特徵向量振幅和激發位置計算每個模態在特定位置的增益
7. **T60 衰減**：使用 Rayleigh 阻尼模型估算每個模態的衰減時間

### 1.3 命令列參數

```bash
mesh2faust --infile 3dObject.obj [options]
```

| 參數 | 說明 | 預設值 |
|------|------|--------|
| `--infile` | 輸入 .obj 網格檔案路徑（必要） | 無 |
| `--material` | 材料參數：Young's modulus (N/m^2), Poisson ratio, density (kg/m^3), Rayleigh alpha, Rayleigh beta | 鋁合金預設值 |
| `--nfemmodes` | FEM 分析計算的模態數量 | 200 |
| `--nsynthmodes` | 合成時使用的模態數量（<= nfemmodes） | 全部 |
| `--minmode` | 最低合成頻率 (Hz) | 20 |
| `--maxmode` | 最高合成頻率 (Hz) | 12000 |
| `--lmexpos` | 最大激發位置數量 | 自動 |
| `--freqcontrol` | 啟用頻率控制模式（可移調） | 關閉 |
| `--name` | 生成模型的名稱 | `modalModel` |
| `--debug` | 除錯模式（詳細輸出） | 關閉 |

**注意：** `--nfemmodes` 應大於 `--nsynthmodes`，因為部分 FEM 模態會被
`--minmode` 和 `--maxmode` 篩除。

### 1.4 輸出格式

mesh2faust 產生 Faust 函式庫檔案 (.lib)，核心結構如下：

```faust
// 生成的 Faust 模態物理模型範例（marimba bar）
marimbaBarModel(freq, exPos, t60, t60DecayRatio, t60DecaySlope) =
    _ <: par(i, nModes, modeFilter(modesFreqs(i), modesT60s(i),
         modesGains(int(exPos), i))) :> /(nModes)
with {
    nModes = 50;
    nExPos = 5;
    modesFreqRatios(n) = ba.take(n+1,
        (1, 3.31356, 3.83469, 8.06313, 9.44778, 14.1169,
         18.384, 21.0102, 26.1775, 28.9944, 37.0728, ...));
    modesT60s(n) = ba.take(n+1,
        (0.5, 0.3, 0.28, ...));
    modesGains(p, n) = waveform{...};  // 每個激發位置的增益表
};
```

**關鍵觀察：模態參數以純數字形式存在於 Faust 程式碼中**

- `modesFreqRatios`：頻率比值列表（相對基頻的倍數）
- `modesT60s`：T60 衰減時間列表（秒）
- `modesGains`：增益矩陣（激發位置 x 模態）

這些數字可以直接從生成的 .lib 檔案中解析出來，無需理解 Faust 語法。
只需簡單的正規表達式即可萃取。

### 1.5 能否只萃取數字？

**可以，且非常簡單。** 有兩種方法：

1. **解析 Faust 輸出**：生成的 .lib 檔案包含純文字的數字列表，
   用 regex 或簡單 parser 即可提取 `modesFreqRatios`、`modesT60s`、`modesGains`

2. **修改 mesh2faust 原始碼**：直接在 FEM 分析完成後攔截數據，
   輸出為 JSON/CSV 而非 Faust 程式碼

3. **使用 mesh2audio**：Georgia Tech 的 [mesh2audio](https://github.com/khiner/mesh2audio)
   專案改良了 mesh2faust，使用 Eigen/Spectra 取代 MKL/Pardiso（支援 ARM），
   並用 tetgen 取代 VegaFEM 進行網格轉換。此專案可能更容易提取原始數據

### 1.6 安裝依賴

mesh2faust 的依賴項已大部分內建：

| 依賴 | 狀態 | 說明 |
|------|------|------|
| Vega FEM | 已內建 | 輕量改版，隨 mesh2faust 分發 |
| CMake | 需安裝 | 建置系統 |
| C++ 編譯器 | 需安裝 | g++ 或 clang++ |
| Faust 編譯器 | 非必要 | 僅在需要編譯生成的 .lib 時需要 |

**注意**：不需要安裝完整的 Faust 工具鏈。如果只需要模態參數數字，
只需建置 mesh2faust 本身，然後解析輸出的 .lib 檔案即可。

### 1.7 限制

- **僅支援線性材料**：假設小變形線性彈性體，不適用於非線性行為
- **Rayleigh 阻尼近似**：T60 估算基於 Rayleigh 阻尼 (alpha*M + beta*K)，
  可能不準確，因為真實樂器的阻尼機制複雜（空氣輻射、材料內部損耗、邊界損耗）
- **靜態分析**：不考慮弦-板耦合、預應力等動態效應
- **3D 網格品質**：結果高度依賴網格品質和密度，粗糙網格會導致高頻模態不準

---

## 2. 替代 FEM 工具

### 2.1 FEniCS (LGPL-3.0)

**概述：** Python 平台的 PDE 求解器，功能強大，學術界廣泛使用。

**模態分析能力：**
- 使用 SLEPc 特徵值求解器求解廣義特徵值問題 K*U = lambda*M*U
- 支援 Reissner-Mindlin 板理論（考慮剪切變形）
- 結果與解析解的相對誤差 < 1%
- 完整文件：[comet-fenics.readthedocs.io](https://comet-fenics.readthedocs.io/en/latest/demo/modal_analysis_dynamics/cantilever_modal.html)

**優勢：**
- LGPL 授權（比 GPL 寬鬆）
- Python API，容易腳本化和與 NumPy/SciPy 整合
- 可精確控制邊界條件（夾持、簡支、自由邊）
- 支援正交各向異性材料（木材必需）

**劣勢：**
- 安裝相對複雜（需要 PETSc, SLEPc）
- 需要自行定義弱形式 (weak form)
- 不專門為音響設計，需要自行從特徵值計算音響參數

**典型工作流程：**
```python
from dolfin import *
from slepc4py import SLEPc

# 1. 載入/建立網格
mesh = BoxMesh(Point(0,0,0), Point(Lx,Ly,h), nx, ny, nz)

# 2. 定義材料 (正交各向異性雲杉)
E_L, E_R = 12e9, 1.5e9  # 縱向、徑向楊氏模量

# 3. 組裝剛度矩陣 K 和質量矩陣 M
# 4. 求解特徵值: K*u = lambda*M*u
eigensolver = SLEPcEigenSolver(K, M)
eigensolver.parameters["spectrum"] = "smallest magnitude"
eigensolver.solve(n_modes)

# 5. 提取模態頻率
for i in range(n_modes):
    r, c, rx, cx = eigensolver.get_eigenpair(i)
    freq = sqrt(r) / (2*pi)
```

### 2.2 FreeFEM (LGPL)

**概述：** 專門的 FEM 求解器，有自己的腳本語言，特別適合 2D/3D PDE 問題。

**模態分析能力：**
- 內建 `EigenValue` 函式，支援 Shift-Invert 方法
- 有聲學教學範例（Helmholtz 方程特徵值問題）
- 支援自適應網格細化

**優勢：**
- LGPL 授權
- 語法簡潔，學習曲線較平緩
- 內建網格生成
- 聲學/振動範例豐富

**劣勢：**
- 非 Python，自訂腳本語言
- 社群較 FEniCS 小
- 3D 能力較弱

**來源：** [doc.freefem.org](https://doc.freefem.org/tutorials/acoustics.html)

### 2.3 Elmer FEM (GPL)

**概述：** 芬蘭 CSC 開發的通用多物理 FEM 求解器。

**模態分析能力：**
- 支援 3D 模態分析，使用二階四面體元素可達到 < 2% 誤差
- 已有紅酒杯模態分析範例（模態頻率 113-1351 Hz）
- 支援 MEMS 偏置模態分析（Biased Modal Analysis）
- GUI (ElmerGUI) 可視化模態形狀

**優勢：**
- 成熟的多物理場耦合（結構-聲學）
- GUI 操作友善
- 文件豐富

**劣勢：**
- GPL 授權（工具本身，但輸出不受限）
- 安裝體積大
- 非即時計算

**來源：** [elmerfem.org](https://www.elmerfem.org)

### 2.4 Gmsh (GPL)

**概述：** 開源 3D 有限元素網格生成器，不是 FEM 求解器，而是求解器的前處理工具。

**用途：**
- 將 CAD 幾何（STEP, IGES, BREP）或程序化幾何轉換為 FEM 網格
- 支援結構化/非結構化/混合網格
- 高階曲面元素生成
- Python、C++、Julia、Fortran API

**與 FEM 求解器的搭配：**
- Gmsh (網格) + FEniCS (求解) = 完整管線
- Gmsh (網格) + Elmer (求解) = 完整管線
- Gmsh (網格) + GetDP (求解) = ONELAB 整合方案

**授權注意：** Gmsh 本身為 GPL，但生成的網格是幾何數據，不是衍生作品。

**來源：** [gmsh.info](https://gmsh.info/)

### 2.5 SciPy (BSD)

**概述：** Python 科學計算庫，`scipy.sparse.linalg.eigsh` 可求解稀疏對稱特徵值問題。

**適用場景：**
- 簡單幾何（矩形板、圓形板）的模態分析
- 自行組裝質量/剛度矩陣後，用 eigsh 求解
- 使用 ARPACK 的 Implicitly Restarted Lanczos 方法

**優勢：**
- BSD 授權，完全無 GPL 疑慮
- 極容易安裝 (`pip install scipy`)
- 可與 NumPy 無縫整合
- 支援 Shift-Invert 模式（搜尋特定頻率附近的特徵值）

**劣勢：**
- 需要自行組裝 FEM 矩陣（繁瑣）
- 不適合複雜 3D 幾何
- 無內建網格生成

**矩形板解析解（簡支邊界）可作為驗證基準：**
```
f_{m,n} = (pi/2) * sqrt(D / (rho*h)) * ((m/a)^2 + (n/b)^2)
```
其中 D = E*h^3 / (12*(1-nu^2))，a/b 為邊長，m/n 為模態指標。

**來源：** [docs.scipy.org](https://docs.scipy.org/doc/scipy/reference/generated/scipy.sparse.linalg.eigsh.html)

### 2.6 COMSOL Multiphysics（商業軟體）

**概述：** 業界標準的多物理場模擬平台，學術論文中廣泛使用。

**在樂器聲學中的應用：**
- Brinsmead 鋼琴共鳴板模態分析（特徵頻率 + 模態形狀至 2 kHz）
- 共鳴板阻尼比設定 0.03（所有模態）
- 正交各向異性板模型（雲杉厚度 7-9 mm，邊緣夾持）
- 琴橋和肋條建模

**優勢：**
- 功能最完整，結果最可靠
- 大量已發表的樂器模態分析結果可參考

**劣勢：**
- 商業授權，價格昂貴（學生版約 $300/年，商業版 $4,995+/年）
- 不開源，無法整合進自動化管線
- 我們主要參考 COMSOL 發表的「結果數據」，而非使用工具本身

### 2.7 工具比較表

| 工具 | 授權 | 語言 | 3D | 正交異性 | 安裝難度 | 適合 bloop-phys |
|------|------|------|----|----------|----------|----------------|
| mesh2faust | GPL-2 (Faust) | C++ | 是 | 有限 | 中 | 可用（輸出非 GPL） |
| FEniCS | LGPL-3 | Python | 是 | 是 | 高 | 適合，授權乾淨 |
| FreeFEM | LGPL | 自訂 | 有限 | 是 | 低 | 簡單場景適合 |
| Elmer | GPL | 自訂/GUI | 是 | 是 | 中 | 可用（輸出非 GPL） |
| Gmsh | GPL | C++/Python | 是 | N/A (網格) | 低 | 配合求解器使用 |
| SciPy | BSD | Python | 手動 | 手動 | 極低 | 簡單幾何驗證 |
| COMSOL | 商業 | GUI/MATLAB | 是 | 是 | N/A | 僅參考結果 |
| FEniCS + Gmsh | LGPL+GPL | Python | 是 | 是 | 高 | 最佳全功能方案 |

---

## 3. 已發表模態數據

### 3.1 鋼琴共鳴板

#### 3.1.1 Wogram (1980s) — 三角鋼琴共鳴板模態分析

Klaus Wogram 在 KTH 演講中發表了三角鋼琴共鳴板的前八個模態：

| 模態 | 頻率 (Hz) | 描述 |
|------|-----------|------|
| 1 | 62 | 基本彎曲模態（全板一波腹） |
| 2 | ~90 | 第二模態 |
| 3 | ~105 | 橫向第二模態 |
| 4 | ~127 | 縱向模態 |
| 5 | ~187 | 高階混合模態 |
| 6 | ~222 | 高階混合模態 |
| 7 | ~245 | 可辨識振動區域 |
| 8 | ~325 | 最高可辨識模態 |

**關鍵觀察：** 三角鋼琴共鳴板的最低模態僅 62 Hz，與最低琴鍵 A0 (27.5 Hz)
之間存在顯著間隙。245 Hz 和 325 Hz 以上的模態開始難以辨識獨立振動區域。

**來源：** [speech.kth.se/music/5_lectures/wogram/modal.html](https://www.speech.kth.se/music/5_lectures/wogram/modal.html)

#### 3.1.2 Ege & Boutillon (2013) — 共鳴板振動聲學

兩篇重要論文，涵蓋非線性和模態特性：

**論文 1：(Non)linearity and modal properties (JSV 332(5), 2013, pp. 1288-1305)**

- 使用高解析度模態分析技術識別至 3 kHz 的模態
- 模態損耗因子 (loss factor) 在 1200 Hz 以下範圍：**1% 至 3%**
- 對應 Q 因子：Q = 1/(2*eta) = **17 至 50**
- 非線性響應比線性響應低 30-50 dB（幾乎可忽略）

**論文 2：Reduced models, mobility synthesis (JSV 332(18), 2013)**

- 共鳴板導納 (mobility) 合成
- 兩個振動區間的轉折頻率 f_lim ~ 1.1 kHz
- 低頻 (< f_lim)：全板均質振動，模態可清晰識別
- 高頻 (> f_lim)：肋條間局域化振動

**可用參數摘要：**

| 頻率範圍 | 損耗因子 eta | 對應 Q | 模態密度 |
|----------|-------------|--------|----------|
| < 200 Hz | 0.01-0.015 | 33-50 | 低（~6 modes） |
| 200-500 Hz | 0.015-0.02 | 25-33 | 中 |
| 500-1200 Hz | 0.02-0.03 | 17-25 | 高 |
| > 1200 Hz | > 0.03 | < 17 | 極高（局域化） |

**來源：** [arxiv.org/abs/1212.2323](https://arxiv.org/abs/1212.2323), [hal.science/hal-00817271](https://hal.science/hal-00817271)

#### 3.1.3 Chabassier (2012) — 鋼琴 FEM 全模型

Juliette Chabassier 在 Ecole Polytechnique 的博士論文，建立了完整的鋼琴物理模型：

**共鳴板建模：**
- Reissner-Mindlin 板理論（含剪切變形）
- 正交各向異性雲杉材料
- 肋條和琴橋作為局部非均質性處理
- 至 10 kHz 需約 **2,400 個模態**
- 四階有限元素，約 450,000 自由度

**FEM 計算結果：**
- 提供了完整的特徵頻率和模態形狀
- 包含弦-板耦合的散射矩陣分析
- 考慮了殘留應力效應

**來源：** [inria.hal.science/hal-00913775](https://inria.hal.science/hal-00913775)

#### 3.1.4 Giordano & Jiang (2004) — 鋼琴物理建模

EURASIP Journal on Advances in Signal Processing, 2004, pp. 926-933.

- 目標：完全從牛頓力學計算鋼琴聲音
- 包含共鳴板機械阻抗量測
- 弦-板耦合實驗驗證

**來源：** [asp-eurasipjournals.springeropen.com](https://asp-eurasipjournals.springeropen.com/counter/pdf/10.1155/S111086570440105X.pdf)

#### 3.1.5 Boutillon et al. (2017) — 製造階段模態變化

ScienceDirect, Applied Acoustics, 2017.

在三個製造階段進行實驗模態分析：
1. 自由懸掛的裸板（無琴橋）
2. 加上琴橋
3. 安裝至鑄鐵框架

**量測數據：**
- 31 個模態識別至 280 Hz
- 損耗因子：
  - 裸板/加橋：0.4%-1.0%
  - 安裝至框架：0.8%-3.0%
- 安裝至框架後阻尼增加 2-3 倍

**來源：** [ScienceDirect](https://www.sciencedirect.com/science/article/abs/pii/S0003682X17303444)

#### 3.1.6 鋼琴共鳴板模態數據彙整表

綜合以上文獻，bloop-phys 可用的共鳴板參數：

| 模態 | 頻率 (Hz) | Q 因子 | 增益（相對） | 來源 |
|------|-----------|--------|-------------|------|
| SB-1 | 62 | 40-50 | 1.0 | Wogram |
| SB-2 | 90 | 35-45 | 0.8 | Wogram |
| SB-3 | 105 | 33-40 | 0.7 | Wogram |
| SB-4 | 127 | 30-38 | 0.6 | Wogram |
| SB-5 | 187 | 28-35 | 0.5 | Wogram |
| SB-6 | 222 | 25-33 | 0.4 | Wogram/Ege |
| SB-7 | 245 | 25-30 | 0.35 | Wogram/Ege |
| SB-8 | 325 | 22-28 | 0.3 | Wogram/Ege |
| SB-9+ | 400-1100 | 17-25 | 漸減 | Ege 2013 |
| SB-高頻 | >1100 | <17 | 局域化 | Ege 2013 |

**注意：** 增益值為估算值，取決於激發位置（琴橋位置）。實際使用時需根據
弦的連接位置調整模態增益。

---

### 3.2 吉他共鳴體

#### 3.2.1 模態命名法

吉他共鳴體模態使用 Richardson 命名法：

| 記號 | 全稱 | 說明 |
|------|------|------|
| A0 | Air mode 0 | Helmholtz 共振（聲孔空氣柱振動） |
| T(1,1) | Top (1,1) | 面板壟斷模態（整個面板同相振動） |
| T(1,1)1 | Top (1,1) split 1 | T(1,1) 與空氣耦合的低頻分裂 |
| T(1,1)2 | Top (1,1) split 2 | T(1,1) 與空氣耦合的高頻分裂（「主木頭音」） |
| T(2,1) | Top (2,1) | 面板交叉偶極模態（左右反相） |
| T(1,2) | Top (1,2) | 面板縱向偶極模態（上下反相） |
| T(2,2) | Top (2,2) | 面板四極模態 |
| B(1,1) | Back (1,1) | 背板壟斷模態 |

#### 3.2.2 古典吉他模態數據 — 文獻綜合

**Richardson 研究群組 (Cardiff, 1982-2004)**

Bernard Richardson 及其團隊長期研究古典吉他聲學，以下數據來自多篇論文：

| 模態 | 頻率範圍 (Hz) | 典型值 (Hz) | Q 因子 | 說明 |
|------|--------------|-------------|--------|------|
| A0 | 80-120 | ~98 | 15-25 | Helmholtz 空氣共振 |
| T(1,1)1 | 90-120 | ~103 | 19-22 | 面板-空氣耦合低頻 |
| T(1,1)2 | 170-220 | ~200 | 20-30 | 主面板壟斷（最重要） |
| T(2,1) | 220-280 | ~240 | 15-25 | 交叉偶極 |
| T(1,2) | 270-320 | ~286 | 12-20 | 縱向偶極 |
| T(2,2) | 400-500 | ~436 | 10-18 | 四極模態 |
| B(1,1) | 180-250 | ~220 | 15-25 | 背板壟斷 |

**來源：**
- Richardson, B.E. (1982). "A physical investigation into some factors affecting the musical performance of the guitar." PhD thesis, Cardiff.
- Hill, T.J.W., Richardson, B.E. & Richardson, S.J. (2004). "Acoustical Parameters for the Characterisation of the Classical Guitar." Acta Acustica, 90, pp. 335-348.

**特定吉他量測值：**

Faustino Conde 吉他 (Euphonics 引用)：
- T1: 200 Hz（面板和背板同相運動）
- T2: 240 Hz（呼吸模態）
- T3: 277 Hz（交叉模態，與背板強耦合）
- T4: 317 Hz

手工吉他 vs Jose Ramirez 吉他 (2024 量測)：
- 手工吉他：主體模態 104.7 Hz，FWHM 5.4 Hz，Q = 19.4
- Jose Ramirez：主體模態 111.1 Hz，FWHM 5.1 Hz，Q = 21.8

**來源：**
- [euphonics.org/5-3-signature-modes-and-formants/](https://euphonics.org/5-3-signature-modes-and-formants/)
- [PMC/MDPI (2024)](https://pmc.ncbi.nlm.nih.gov/articles/PMC11360423/)

#### 3.2.3 Wright (1996) — 吉他物理模型

Howard Wright 在 Cardiff 大學的博士論文，師從 Richardson。

**模型架構：**
- 3-4 個面板共振模態（以活塞模型表示）
- 1 個背板模態
- 1 個 Helmholtz 空氣共振
- 參數調整以接近 Richardson 建造的實際吉他

**來源：** [hakwright.co.uk/thesis.html](http://www.hakwright.co.uk/thesis.html)

#### 3.2.4 Derveaux et al. (2003) — 吉他時域模擬

JASA 114, pp. 3368-3383, 2003.

- 完整的 3D 時域數值模型
- 弦激發 + 面板彈性振動 + 聲輻射
- 使用 Kirchhoff-Love 板理論（正交各向異性阻尼材料）
- 空氣-板交互以虛擬域方法 (fictitious domain method) 求解

**來源：** [JASA (2003)](https://pubmed.ncbi.nlm.nih.gov/14714817/)

#### 3.2.5 Lee (2016) — 古典吉他數學建模

包含不同支撐 (bracing) 系統的模態頻率比較：

- 吉他共鳴體的耦合振動模態和固有頻率
- FEM 計算結果與實驗量測的比較
- 支撐系統對模態頻率的影響量化

**來源：** [Hindawi (2016)](https://www.hindawi.com/journals/aav/2016/6084230/)

#### 3.2.6 鋼弦 Dreadnought 吉他模態

模擬與實驗測量的前六個模態（Daniel Gualandri, Illinois, 2013）：

| 模態 | 頻率 (Hz) | 說明 |
|------|-----------|------|
| 1 | 67.4 | 基本空氣-體耦合 |
| 2 | 105 | 第二模態 |
| 3 | 125.8 | 第三模態 |
| 4-6 | ~150-300 | 高階模態 |

**來源：** [courses.physics.illinois.edu](https://courses.physics.illinois.edu/phys406/sp2017/Student_Projects/Spring13/Dan_Gualandri_P406_Final_Project_Report_Sp13.pdf)

#### 3.2.7 吉他共鳴體模態數據彙整表

供 bloop-phys ModalBank 直接使用的古典吉他參數：

```rust
// 古典吉他共鳴體模態 — 文獻綜合值
// 來源：Richardson 1982, Hill 2004, Euphonics, PMC 2024
const CLASSICAL_GUITAR_MODES: [(f32, f32, f32); 8] = [
    // (frequency_hz, q_factor, relative_gain)
    (98.0,  20.0, 0.6),   // A0 - Helmholtz 空氣共振
    (103.0, 20.0, 0.8),   // T(1,1)1 - 面板-空氣耦合
    (200.0, 25.0, 1.0),   // T(1,1)2 - 主面板壟斷 (最強)
    (220.0, 20.0, 0.5),   // B(1,1) - 背板壟斷
    (240.0, 20.0, 0.6),   // T(2,1) - 交叉偶極
    (286.0, 15.0, 0.4),   // T(1,2) - 縱向偶極
    (436.0, 12.0, 0.25),  // T(2,2) - 四極模態
    (600.0, 10.0, 0.15),  // 高階模態群
];
```

---

### 3.3 小提琴共鳴體（未來參考）

#### 3.3.1 Schleske — 模態分析大師

Martin Schleske（慕尼黑製琴師）進行了極詳盡的小提琴模態分析。

**方法：** 在約 600 個座標點使用脈衝激發器和微型感測器，量測約 600 組傳遞函數。

**Stradivari 1712 量測數據：**

| 模態 | 頻率 (Hz) | 說明 |
|------|-----------|------|
| Mode 1 | 268-276 | 基本琴身彎曲 |
| Mode 3 | 448 | 高階模態 |
| B1 | 512-544 | 視個體而異 |
| Mode 12 | 1840 | 高頻模態 |

2000 Hz 以下共有超過 65 個共振。

**來源：** [schleske.de/en/research/modal-analysis](https://www.schleske.de/en/research/introduction-violin-acoustics/modal-analysis.html)

#### 3.3.2 小提琴簽名模態 (Signature Modes)

所有小提琴共有的五個低頻模態（低於 600 Hz）：

| 模態 | 典型頻率 (Hz) | 範圍 (Hz) | 說明 |
|------|-------------|-----------|------|
| A0 | ~280 | 270-290 | Helmholtz 空氣共振 |
| CBR | ~407 | 380-440 | 琴身共振 |
| B1- | ~462 | 430-480 | 第一琴身彎曲模態 |
| B1+ | ~551 | 530-570 | 第二琴身彎曲模態 |
| A1 | ~480 | 460-500 | 第一空氣腔模態 |

**來源：**
- [Euphonics (Woodhouse)](https://euphonics.org/5-3-signature-modes-and-formants/)
- [Maestronet 論壇討論](https://maestronet.com/forum/index.php?/topic/332941-the-importance-of-signature-modes-a0-b1-b1/)

#### 3.3.3 Woodhouse — 琴身模態合成

Jim Woodhouse (Cambridge) 的方法：

- 萃取最低頻的琴身模態，以數位濾波器參數化實作
- 混合模型：低頻用二階濾波器（精確控制），高頻用波導網格（計算效率）
- 每個模態以頻率、振幅、Q 因子三參數描述
- 可即時調整模態參數探索音色變化

**關鍵發現：** 典型小提琴在可聽頻率範圍內有 100-200 個模態，但低於 1000 Hz
的模態具有低至中等的模態重疊度 (modal overlap factor)，可以獨立參數化。

**來源：**
- Woodhouse & Galluzzo (2004). 弓弦運動的粘滑振動分析
- [Acoustics Today (2016)](https://acousticstoday.org/wp-content/uploads/2016/06/Gough.pdf)

---

## 4. 3D 模型來源

### 4.1 免費 3D 樂器模型

若未來需要使用 mesh2faust 或其他 FEM 工具，可從以下來源取得 3D 模型：

| 平台 | 內容 | 格式 | 授權 |
|------|------|------|------|
| [GrabCAD](https://grabcad.com/library/tag/guitar) | 吉他、鋼琴 CAD 模型 | STEP, OBJ, STL | 創用 CC / 公共域 |
| [Cults3D](https://cults3d.com/en/tags/guitar+body) | 3D 列印吉他琴體 | STL, OBJ | 混合（需確認） |
| [Free3D](https://free3d.com/3d-models/guitar) | 吉他 3D 模型 | OBJ, STL | 免費（需確認） |
| [Thingiverse](https://www.thingiverse.com/) | 3D 列印模型 | STL | Creative Commons |
| [STLFinder](https://www.stlfinder.com/3dmodels/guitar-body/) | 搜尋引擎（15 萬+ 模型） | STL | 混合 |

**注意：** 這些模型通常是實心模型（用於 3D 列印），不含厚度資訊。
用於 FEM 分析前需要：
1. 轉換為薄殼模型，或
2. 手動定義壁厚，或
3. 確認模型包含正確的體積幾何

### 4.2 簡化幾何的可行性

**問題：** 複雜的 3D 網格是否必要？還是簡化幾何（如平板加邊界條件）即可？

**答案：對共鳴板/面板，簡化幾何令人驚訝地有效。**

**理由：**
1. **矩形板解析解存在**：簡支矩形板的特徵頻率有封閉解：
   ```
   f_{m,n} = (pi/2) * sqrt(D/(rho*h)) * ((m/a)^2 + (n/b)^2)
   ```
   其中 D = E*h^3 / (12*(1-nu^2))

2. **正交各向異性修正可行**：木材的各向異性可通過修改 D 為
   D_x 和 D_y 來近似處理

3. **文獻驗證**：Lee (2016) 和 Chabassier (2012) 等人的 FEM 結果
   與簡化板模型的低階模態頻率差異 < 15%

4. **bloop-phys 的精度需求**：我們是合成器，不是聲學測量工具。
   頻率偏差 10-20% 在音色上可能無法分辨

**簡化幾何適用範圍：**
- 適合：共鳴板（近似矩形/梯形板）
- 適合：馬林巴琴鍵（矩形截面梁）
- 不適合：小提琴琴身（複雜 3D 曲面，需完整 FEM）
- 不適合：鐘（3D 對稱但非平面）

### 4.3 程序化幾何生成

另一個選擇是以程式碼定義簡化幾何：

```python
# 簡化鋼琴共鳴板幾何
# 梯形板，短邊 ~0.5m，長邊 ~1.5m，寬度 ~0.8m
import numpy as np
from scipy.sparse.linalg import eigsh

# 定義節點和元素
Lx = 1.2   # 長度 (m)
Ly = 0.7   # 寬度 (m)
h = 0.008  # 厚度 (m)
E_L = 12e9 # 縱向楊氏模量 (雲杉)
E_R = 1.5e9 # 徑向楊氏模量
rho = 420  # 密度 (kg/m^3)
```

這種方法的優勢是：
- 完全無 GPL 依賴
- 參數可調（材料、尺寸、厚度）
- 可快速迭代探索設計空間

---

## 5. bloop-phys 建議方案

### 5.1 推薦策略：已發表文獻數據優先

**Phase B-C（鋼琴核心 + 共鳴板）：使用已發表的文獻數據**

| 組件 | 數據來源 | 理由 |
|------|---------|------|
| 共鳴板低頻模態 | Wogram + Ege 2013 | 直接可用，品質高 |
| 共鳴板高頻特性 | Ege 2013 損耗因子曲線 | 用統計模態密度近似 |
| 共鳴板-弦耦合 | Chabassier 2012 | 散射矩陣參數 |
| 吉他共鳴體 | Richardson + Hill 2004 | 模態頻率和 Q 因子完整 |

**Phase D（整合至 Bloop）：可選增加 mesh2faust**

只有在以下情況才考慮 mesh2faust：
- 需要自定義樂器共鳴體（如自製吉他設計）
- 需要探索材料/幾何對音色的影響
- 需要精確的模態增益隨激發位置變化

### 5.2 理由

1. **立即可用**：文獻數據已經過實驗驗證，無需額外計算
2. **精度足夠**：Ege 的量測精度遠高於合成器所需
3. **避免 GPL 工具鏈**：完全使用 BSD/MIT/LGPL 工具
4. **省時**：不需要安裝 FEM 工具鏈、準備 3D 網格、調試材料參數
5. **可靠**：文獻數據來自世界頂級實驗室的精密量測

### 5.3 實施計畫

```
Phase 0（現在）：
    ├── 從本報告的彙整表提取參數
    ├── 存入 research/parameters/ 為 JSON 格式
    └── 驗證：與 04_soundboard_body.md 的數據交叉比對

Phase B-C：
    ├── 用文獻模態數據初始化 ModalBank
    ├── 以 SciPy (BSD) 驗證矩形板解析解
    └── 聽測調整：Q 因子和增益微調

Phase D（可選）：
    ├── 若需要：安裝 mesh2faust，生成自定義共鳴體
    ├── 或：使用 FEniCS (LGPL) + Gmsh 自建管線
    └── 僅萃取數字，不引入 GPL 代碼
```

### 5.4 參數 JSON 格式建議

```json
{
  "instrument": "piano_soundboard",
  "source": "Wogram 1980s + Ege & Boutillon 2013",
  "description": "Grand piano soundboard modal parameters",
  "modes": [
    {
      "id": "SB-1",
      "frequency_hz": 62.0,
      "q_factor": 45.0,
      "relative_gain": 1.0,
      "description": "Fundamental bending mode"
    },
    {
      "id": "SB-2",
      "frequency_hz": 90.0,
      "q_factor": 40.0,
      "relative_gain": 0.8,
      "description": "Second mode"
    }
  ],
  "high_freq_model": {
    "description": "Above 1.1 kHz: localized modes, use statistical model",
    "loss_factor_curve": "eta(f) = 0.01 + 0.02 * (f / 1200)^0.5",
    "note": "Ege 2013: inter-rib confinement above f_lim"
  }
}
```

---

## 6. GPL 合規分析

### 6.1 問題定義

mesh2faust 是 Faust 專案的一部分。Faust 編譯器本身的授權較為特殊：

> As a special exception to the LGPL license, you may create a larger FAUST program
> and distribute the compiled code generated by the FAUST compiler under your own
> copyright and license, with no obligation to be LGPL or GPL.

但 mesh2faust 位於 `tools/` 目錄下，且 Faust 的主授權為 GPL-2.0。
mesh2faust 的 FEM 引擎基於 Vega FEM（BSD 授權），但整體工具受 Faust 的 GPL-2.0 覆蓋。

**問題：** 使用 mesh2faust 生成的模態參數（頻率、Q 因子、增益），
是否構成 GPL 衍生作品？

### 6.2 FSF 官方立場

根據 [GNU GPL FAQ](https://www.gnu.org/licenses/gpl-faq.html)：

> "The output of a program is not, in general, covered by the copyright on the
> code of the program."

> "When a program translates its input into some other form, the copyright status
> of the output inherits that of the input it was generated from."

> "Some programs copy parts of themselves into the output for technical reasons—
> for example, Bison copies a standard parser program into its output file.
> In such cases, the copied text in the output is covered by the same license
> that it carries in the source code."

### 6.3 分析

mesh2faust 的輸出包含兩部分：

| 輸出內容 | GPL 狀態 | 理由 |
|---------|---------|------|
| 模態參數數字（頻率、Q、增益） | **不受 GPL 限制** | 物理事實 (physical facts)，不可受著作權保護 |
| Faust 函式模板程式碼 | 可能受 GPL 限制 | 包含 pm.lib 的函式呼叫模板 |
| 模態濾波器數學公式 | **不受 GPL 限制** | 數學公式不可受著作權保護 |

**類比分析：**

| 類比 | 工具 | 輸出 | 輸出受 GPL 限制？ |
|------|------|------|-----------------|
| GCC 編譯你的程式碼 | GCC (GPL) | 你的二進位檔 | 否（有明確例外） |
| Bison 生成 parser | Bison (GPL) | parser 程式碼 | **是**（包含 Bison 樣板程式碼） |
| mesh2faust 生成模態數據 | mesh2faust (GPL) | 頻率/Q/增益數字 | **否**（物理事實） |
| mesh2faust 生成 Faust 程式碼 | mesh2faust (GPL) | .lib 檔案 | 可能（含程式碼模板） |

### 6.4 關鍵論點：物理事實不可受著作權保護

模態頻率、Q 因子、增益是由 3D 物體的幾何和材料參數「客觀決定」的物理量。
無論使用何種工具計算（mesh2faust、COMSOL、FEniCS、手算），
相同的物體必定產生相同的模態參數。

這與「gcc 的輸出」類比完全一致：

> "The copyright on the editors and tools does not cover the code you write,
> and using them does not place any restrictions, legally, on the license
> you use for your code."
>
> — GNU GPL FAQ

### 6.5 安全使用建議

```
安全：
  ✓ 使用 mesh2faust 計算模態參數，只提取數字
  ✓ 數字存為 JSON/CSV，不包含任何 Faust 程式碼
  ✓ 在 Rust 中獨立實作模態濾波器（不參考 Faust 原始碼）
  ✓ 引用 mesh2faust 為「計算工具」，如同引用 MATLAB/COMSOL

不安全：
  ✗ 直接複製 mesh2faust 生成的 .lib 檔案並翻譯為 Rust
  ✗ 將 mesh2faust 的 Faust 程式碼模板嵌入 bloop-phys
  ✗ 修改 mesh2faust 原始碼並分發（必須遵守 GPL）
```

### 6.6 更安全的替代方案

如果對 GPL 有任何疑慮，以下替代方案完全避免 GPL：

1. **直接使用文獻數據**（Phase B-C 推薦）
   - 來源：已發表的學術論文
   - 數據性質：量測或計算的物理事實
   - 授權：學術引用即可

2. **SciPy + NumPy (BSD)**
   - 自行組裝 FEM 矩陣，用 `eigsh` 求解
   - 適合簡單幾何

3. **FEniCS (LGPL-3)**
   - LGPL 允許連結到閉源程式
   - 但我們只需要「輸出數據」，不連結 FEniCS

---

## 7. 參考文獻

### 7.1 mesh2faust 與 Faust

- Michon, R., Martin, S.R. & Smith, J.O. (2017). "MESH2FAUST: a Modal Physical Model Generator for the Faust Programming Language — Application to Bell Modeling." *ICMC 2017*. [PDF](https://ccrma.stanford.edu/~rmichon/publications/doc/ICMC17-mtf.pdf)
- Michon, R. et al. (2018). "The Faust Physical Modeling Library." *IFC 2018*. [PDF](http://www.ifc18.uni-mainz.de/papers/michon0.pdf)
- mesh2faust GitHub: [grame-cncm/faust/tools/physicalModeling/mesh2faust](https://github.com/grame-cncm/faust/tree/master-dev/tools/physicalModeling/mesh2faust)
- mesh2audio (改良版): [khiner/mesh2audio](https://github.com/khiner/mesh2audio)

### 7.2 鋼琴共鳴板

- Ege, K. & Boutillon, X. (2013). "Vibroacoustics of the piano soundboard: (Non)linearity and modal properties in the low- and mid-frequency ranges." *J. Sound Vib.* 332(5), pp. 1288-1305. [arXiv:1212.2323](https://arxiv.org/abs/1212.2323)
- Ege, K., Boutillon, X. & Roux, J.-L. (2013). "Vibroacoustics of the piano soundboard: Reduced models, mobility synthesis, and acoustical radiation regime." *J. Sound Vib.* 332(18). [HAL](https://hal.science/hal-00817271)
- Chabassier, J. (2012). "Modélisation et simulation numérique d'un piano par modèles physiques." PhD thesis, Ecole Polytechnique. [HAL](https://inria.hal.science/hal-00913775)
- Giordano, N. & Jiang, M. (2004). "Physical Modeling of the Piano." *EURASIP J. Adv. Signal Process.* 2004, pp. 926-933. [PDF](https://asp-eurasipjournals.springeropen.com/counter/pdf/10.1155/S111086570440105X.pdf)
- Boutillon, X. et al. (2017). "Modal analysis of a grand piano soundboard at successive manufacturing stages." *Applied Acoustics*. [ScienceDirect](https://www.sciencedirect.com/science/article/abs/pii/S0003682X17303444)
- Wogram, K. "The strings and the soundboard." *Five Lectures on the Acoustics of the Piano*, KTH. [KTH](https://www.speech.kth.se/music/5_lectures/wogram/modal.html)
- Conklin, H.A. Jr. "Piano design factors." *Five Lectures on the Acoustics of the Piano*, KTH. [KTH](https://www.speech.kth.se/music/5_lectures/conklin/howdoes.html)

### 7.3 吉他共鳴體

- Richardson, B.E. (1982). "A physical investigation into some factors affecting the musical performance of the guitar." PhD thesis, University of Wales, Cardiff.
- Hill, T.J.W., Richardson, B.E. & Richardson, S.J. (2004). "Acoustical Parameters for the Characterisation of the Classical Guitar." *Acta Acustica united with Acustica* 90, pp. 335-348.
- Wright, H. (1996). "The acoustics and psychoacoustics of the guitar." PhD thesis, University of Wales, Cardiff. [Website](http://www.hakwright.co.uk/thesis.html)
- Derveaux, G., Chaigne, A., Joly, P. & Becache, E. (2003). "Time-domain simulation of a guitar: Model and method." *JASA* 114, pp. 3368-3383.
- Lee, S. (2016). "Mathematical Modelling and Acoustical Analysis of Classical Guitars and Their Soundboards." *Adv. Acoust. Vib.* [Hindawi](https://www.hindawi.com/journals/aav/2016/6084230/)

### 7.4 小提琴

- Schleske, M. "Modal Analysis." *Master Studio for Violinmaking*. [Website](https://www.schleske.de/en/research/introduction-violin-acoustics/modal-analysis.html)
- Woodhouse, J. (2004). "On the body of the violin." 多篇論文系列, Cambridge University.
- Gough, C. (2016). "Violin Acoustics." *Acoustics Today* 12(2), pp. 22-30. [PDF](https://acousticstoday.org/wp-content/uploads/2016/06/Gough.pdf)

### 7.5 FEM 工具

- FEniCS Project: [fenicsproject.org](https://fenicsproject.org/)
- FreeFEM: [freefem.org](https://freefem.org/)
- Elmer FEM: [elmerfem.org](https://www.elmerfem.org)
- Gmsh: [gmsh.info](https://gmsh.info/)
- SciPy eigsh: [docs.scipy.org](https://docs.scipy.org/doc/scipy/reference/generated/scipy.sparse.linalg.eigsh.html)
- Vega FEM: [viterbi-web.usc.edu/~jbarbic/vega/](https://viterbi-web.usc.edu/~jbarbic/vega/)

### 7.6 GPL 合規

- GNU GPL FAQ: [gnu.org/licenses/gpl-faq.html](https://www.gnu.org/licenses/gpl-faq.html)
- GCC Runtime Library Exception FAQ: [gnu.org/licenses/gcc-exception-3.1-faq.html](https://www.gnu.org/licenses/gcc-exception-3.1-faq.html)
- Faust 授權 (LGPL + exception): [github.com/grame-cncm/faust](https://github.com/grame-cncm/faust)

---

> **下一步：** 從本報告的模態數據彙整表提取參數，存入 `research/parameters/` 為 JSON 格式，
> 並與 `04_soundboard_body.md` 的既有數據交叉驗證。
