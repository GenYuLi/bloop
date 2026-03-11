# 07 弦樂器物理參數彙整

本報告彙整鋼琴與吉他弦的物理參數，用於 bloop-phys 物理建模合成器的參數校準。

## 1. 資料來源與可信度

| 來源 | 類型 | 可信度 | 涵蓋範圍 |
|------|------|--------|----------|
| Fletcher & Rossing 1998 | 教科書 (2nd ed.) | 高 | 鋼琴全音域物理參數、弦設計原理 |
| Chaigne & Askenfelt 1994 (JASA 95) | 期刊論文 | 高 | 琴槌非線性模型、阻尼係數 b1/b2、C2/C4 弦參數 |
| Conklin 1996 (JASA 100) | 期刊論文 | 高 | 鋼琴弦設計、非調和性 B 實測值 |
| Bank 2000 | 博士論文 | 高 | 鋼琴物理模型綜合參數表 |
| Hall & Askenfelt | 期刊論文 | 高 | 琴槌非線性指數 p 實測 (1.5-3.5) |
| D'Addario 張力表 | 製造商規格 | 極高 | 吉他弦直徑、張力、unit weight |
| Wolfenden 1916 | 鋼琴製造手冊 | 中 | Middle C: L=0.665m, d=1.0mm, T=746N |
| Euphonics.org (Jim Woodhouse) | 學術網站 | 高 | 琴槌剛度 K 與指數 p 表格 |
| Steinway B 實測 | 量測數據 | 高 | A0 B=0.000312, A4 B=0.000751 |

**可信度說明**：
- 「高」= 經同行審查或業界標準數據
- 「中」= 歷史文獻，部分數值已被現代量測修正
- 吉他弦參數來自 D'Addario 官方，可信度最高
- 鋼琴弦參數橫跨多個來源交叉驗證，個別音符的精確值仍需以特定琴型量測為準

## 2. 非調和性係數 B 的計算

### 2.1 理論公式

對於無纏繞（plain）弦：

```
B = pi^2 * E * d^4 / (64 * T * L^2)
```

其中：
- E = 楊氏模量 (鋼 = 200 GPa, 尼龍 = 2-5 GPa)
- d = 弦芯直徑 (m)
- T = 張力 (N)
- L = 發聲長度 (m)

### 2.2 纏繞弦的處理

纏繞弦（wound string）的關鍵特性：**只有芯線（core）貢獻彎曲剛度**，纏繞層只增加線密度。因此計算 B 時使用芯線直徑：

```
B_wound = pi^2 * E_steel * d_core^4 / (64 * T * L^2)
```

### 2.3 各音域 B 值範圍

| 音域 | B 範圍 | 來源 |
|------|--------|------|
| 低音 A0-B2 | 0.00012 - 0.0006 | Conklin 1996: 低音弦 B~0.0001-0.0005 |
| 中音 C3-B3 | 0.0006 - 0.0012 | 過渡區，纏繞弦→裸弦 |
| 中音 C4-B5 | 0.0012 - 0.003 | Steinway B A4 B=0.000751 (實測) |
| 高音 C6-C8 | 0.01 - 0.10 | Conklin 1999: 高音可達 0.015-0.04 |

**觀察**：B 值跨越約 3 個數量級（低音 ~10^-4, 高音 ~10^-1）。這意味著高音弦的泛音序列嚴重偏離整數倍關係，是鋼琴音色「亮而刺」的物理原因之一。

### 2.4 吉他 B 值

| 樂器 | B 範圍 | 說明 |
|------|--------|------|
| 古典吉他（尼龍） | ~10^-6 | 尼龍 E 模量僅鋼的 1/100，幾乎無非調和性 |
| 鋼弦木吉他（EJ16 light） | 1.5e-5 ~ 7.2e-5 | 中等非調和性 |
| 電吉他（EXL110） | 8.5e-6 ~ 6.5e-5 | 略低於木吉他（弦更細） |

## 3. 阻尼係數估算

### 3.1 Chaigne 阻尼模型

Chaigne & Askenfelt 1994 使用頻率相關阻尼：

```
decay_rate(f) = b1 + b2 * (2*pi*f)^2
```

- **b1**（s^-1）：頻率無關項，控制整體衰減速度
- **b2**（s）：頻率相關項，控制高頻衰減加速程度

### 3.2 參數值範圍

| 音域 | b1 (s^-1) | b2 (s) | 衰減特性 |
|------|-----------|--------|----------|
| 低音 | 0.5 | 6.25e-9 | 慢衰減，高頻損失較小 |
| 中音 C4 | 1.0 | 1.3e-8 | Chaigne 標準參考值 |
| 高音 C6 | 2.0 | 3e-8 | 快衰減，高頻損失大 |
| 最高音 C8 | 4.0 | 8e-8 | 極快自然衰減 |

### 3.3 估算方法

1. C4 的 b1=1.0, b2=1.3e-8 作為錨點（Chaigne 文獻值）
2. 低音弦：b1 降低（纏繞弦質量大，單位長度損失低），b2 也較低
3. 高音弦：b1 和 b2 都增加（短弦端點反射頻繁，能量快速消散）
4. 最高音 C7-C8 沒有制音器（damper），但自然衰減極快（<2秒），不需要制音

## 4. 與 Bloop 現有 piano.rs 的比較

### 4.1 現有實作參數

目前 `piano.rs` 使用以下簡化模型：

| 參數 | 現有值 | 物理參考值 | 差距分析 |
|------|--------|-----------|----------|
| 弦回饋 | STRING_FEEDBACK = 0.99997 | 由 b1, b2 推導 | 單一常數無法表達頻率相關衰減 |
| 損耗濾波器 | OnePole, coeff 0.06-0.12 | Biquad, b1+b2*f^2 | OnePole 為 1/f 衰減，物理上需 1/f^2 |
| 非調和性 | DispersionAllpass 2-4 stages | B = 0.0001-0.1 | 級數固定，未依音符調整 |
| 琴槌激發 | 靜態諧波序列 + 噪聲 | 非線性 ODE F=Kx^p | 根本性差異：靜態 vs 動態接觸力 |
| 制音器 | 簡單 loss_coeff 切換 | 橡膠阻尼器 + 多重反射 | 目前制音過於簡化 |
| 擊弦位置 | 0.105-0.125 | 0.10-0.125 | 合理範圍 |
| 聯弦數 | 1/2/3 by register | 1/2/3 by register | 正確 |
| 離調量 | +/-1.5 cents | +/-1.0~2.0 cents | 合理範圍 |

### 4.2 關鍵改進方向

1. **琴槌 ODE**：現有靜態激發無法產生速度相關音色變化。需實作 Hertzian 接觸力 F=Kx^p 的時域 ODE。
2. **頻率相關損耗**：OnePole 產生 1/f 衰減，物理上需要 biquad 實現 b1+b2*f^2 衰減曲線。
3. **B 值依音符變化**：DispersionAllpass 的級數和係數應隨 MIDI 音符動態調整。
4. **橋接耦合**：現有 scattering matrix 方向正確，但 BRIDGE_IMPEDANCE_RATIO=800 需依據響板阻抗量測校準。

## 5. 鋼琴弦設計關鍵觀察

### 5.1 三段式弦設計

| 區域 | 音域 | 弦類型 | 聯弦數 | 特徵 |
|------|------|--------|--------|------|
| 低音 | A0-B2 | 銅纏繞鋼芯（雙層/單層） | 1-2 | 最長（2m），最粗（5mm），B 最低 |
| 中音 | C3-B5 | 裸鋼弦或薄纏繞 | 2-3 | 過渡區，C3 附近從纏繞轉裸弦 |
| 高音 | C6-C8 | 裸鋼弦 | 3 | 最短（5cm），B 最高 |

### 5.2 張力設計哲學

鋼琴弦的張力在整個音域大致恆定（~500-800N per string）。音高的變化主要透過改變：
- **弦長**（低音長、高音短）
- **線密度**（低音用纏繞增加質量）

這與吉他不同 -- 吉他所有弦等長（scale length），靠線密度和張力差異調音。

### 5.3 最高音域無制音器

大約從 C#7（MIDI 97）往上，鋼琴不安裝制音器（damper），因為：
1. 高音弦自然衰減極快（<2秒）
2. 短弦能量小，不會在混音中留下問題
3. 無制音器可產生「自然迴響」效果

## 6. 吉他弦設計觀察

### 6.1 古典吉他 vs 鋼弦吉他

| 特性 | 古典 (EJ45) | 鋼弦 (EJ16) | 電吉他 (EXL110) |
|------|------------|-------------|-----------------|
| 總張力 | 372N (83.6 lbs) | 571N (128.4 lbs) | 456N (102.5 lbs) |
| 1弦材質 | 尼龍 0.711mm | 鋼 0.305mm | 鋼 0.254mm |
| 6弦材質 | 銀纏繞尼龍 1.092mm | 磷青銅纏繞 1.346mm | 鍍鎳纏繞 1.168mm |
| 纏繞弦數 | 3 (4-6弦) | 4 (3-6弦) | 3 (4-6弦) |
| B 範圍 | ~10^-6 (可忽略) | 1.5e-5 ~ 7.2e-5 | 8.5e-6 ~ 6.5e-5 |

### 6.2 對 Bloop 的意義

- **古典吉他**：`dispersion_stages=0` 是正確的（尼龍 B 可忽略）
- **鋼弦吉他**：`dispersion_stages=4, coeff=0.3` 是合理近似
- **改進空間**：每根弦應有不同的阻尼和非調和性參數，而非六弦共用

## 7. 參數檔案索引

| 檔案 | 內容 |
|------|------|
| `parameters/piano_strings.json` | 鋼琴 11 個音符的完整物理參數 |
| `parameters/guitar_strings.json` | 古典/鋼弦/電吉他弦參數（D'Addario 規格） |

## 參考文獻

1. Fletcher, N.H. & Rossing, T.D. (1998). *The Physics of Musical Instruments*, 2nd ed. Springer.
2. Chaigne, A. & Askenfelt, A. (1994). "Numerical simulations of piano strings. I & II." *JASA*, 95(2):1112-1118, 95(3):1631-1640.
3. Conklin, H.A. (1996). "Design and tone in the mechanoacoustic piano. Part III." *JASA*, 100(2):1286-1298.
4. Conklin, H.A. (1999). "Generation of partials due to nonlinear mixing in a stringed instrument." *JASA*, 105(1):536-545.
5. Hall, D.E. & Askenfelt, A. "Piano string excitation V: Spectra for real hammers and strings." *JASA*, 83(4):1627-1638.
6. Bank, B. (2000). *Physics-based sound synthesis of the piano.* MSc thesis, Budapest University of Technology.
7. Wolfenden, S. (1916). *A Treatise on the Art of Pianoforte Construction.*
8. D'Addario. *String Tension Pro* calculator and published tension charts.
9. Woodhouse, J. *Euphonics: The Science of Musical Sound.* euphonics.org.
