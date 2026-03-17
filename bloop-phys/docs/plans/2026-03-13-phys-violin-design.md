# phys-violin: 物理建模小提琴設計文件

> 日期：2026-03-13
> 狀態：Draft
> 前置：bloop-phys Phase B–E（鋼琴）已完成

## 1. 目標

基於 phys-core 已有的物理原語，建立真實感的小提琴物理模型。
取代 Bloop 主線現有的簡化 waveguide bowed string（`src/synth/bowed_string.rs`）。

### 現有問題

現有 `BowedStringVoice` 的局限：
- 僅 3 個 body resonance（280/580/1000 Hz）— 真實小提琴有 20+ 共振峰
- 簡化 Friedlander 摩擦曲線 — 缺少 hysteresis（磁滯）特性
- 無弓壓/弓速獨立控制 — 真實演奏中弓壓和弓速是獨立維度
- 無弓位連續變化 — 固定 0.12（近橋位）
- 無 wolf note 建模 — 大提琴/中提琴的重要特徵
- 無 string coupling — 真實小提琴相鄰弦會共振

### 成功指標

- **主觀**：使用者聽測認為「像小提琴」而不是「電子音效」
- **效能**：單音 < 5% CPU @ 44.1kHz
- **通用性**：phys-core bow exciter 可複用於 cello、viola

## 2. 物理模型架構

### 2.1 信號流

```
Bow Exciter (摩擦力)
    ↓
┌─────────────────────────┐
│  Bowed String           │
│  ┌─────┐    ┌─────┐    │
│  │Upper│←──→│Lower│    │  Digital Waveguide
│  │Delay│    │Delay│    │  (nut ←→ bow ←→ bridge)
│  └──┬──┘    └──┬──┘    │
│     │nut       │bridge  │
│     │refl.     │        │
└─────┼──────────┼────────┘
      │          ↓
      │    Bridge Coupling
      │          ↓
      │    ┌───────────┐
      │    │  Body      │
      │    │  Modal     │  20-30 modes
      │    │  Resonator │  (from literature/measurement)
      │    └─────┬─────┘
      │          ↓
      │    Soundpost Correction
      │          ↓
      │       Output
      │
  ┌───┴───────────┐
  │  Sympathetic   │  3 other strings
  │  Coupling      │  (through bridge)
  └───────────────┘
```

### 2.2 核心組件

#### A. Bow Exciter — 弓弦摩擦模型

**論文依據**：McIntyre, Schumacher & Woodhouse 1983; Smith 2000

- **摩擦曲線**：帶磁滯的 hyperbolic 模型（非簡化 Friedlander）
  - 正常弓奏區：stick-slip 振盪
  - Sul ponticello（近橋）：更多高次泛音
  - Sul tasto（近指板）：基音突出，柔和
- **獨立參數**：
  - `bow_velocity`（弓速）：0.05–0.5 m/s，影響音量
  - `bow_force`（弓壓）：0.5–3.0 N，影響音色（壓力大 → 更多諧波 → 更亮）
  - `bow_position`（弓位）：0.05–0.20（橋-指板比例），影響泛音結構
- **動態弓奏**：attack 期間弓壓漸增（模擬真實起弓動態）

#### B. Bowed String — 弦振動

**論文依據**：Smith 1986; Välimäki 1995

- 複用 `phys-core::waveguide`（delay + allpass dispersion + biquad loss）
- 弓接觸點將弦分為 upper/lower 兩段 delay line
- Nut 反射：`-1` 反射 + one-pole LP（模擬真實琴枕的 HF 吸收）
- Bridge 反射：frequency-dependent loss（能量傳到琴身）
- **弦參數**（4 弦 GDAE）：

| 弦 | 頻率 | 張力 (N) | 線密度 (g/m) | 色散 |
|----|------|----------|-------------|------|
| G3 | 196 | 42 | 3.1 | 高（wound string） |
| D4 | 294 | 38 | 1.7 | 中 |
| A4 | 440 | 52 | 0.9 | 低 |
| E5 | 659 | 72 | 0.5 | 很低 |

#### C. Body Resonator — 琴身共振

**論文依據**：Bissinger 2008; Dünnwald 1991

- Modal decomposition：20–30 個模態（從文獻/量測數據）
- 關鍵共振峰（Dünnwald 分類）：
  - **A0**（~280 Hz）：Helmholtz 空氣共振（f 孔）
  - **CBR**（~420 Hz）：琴身主共振
  - **B1-** / **B1+**（~460 / ~530 Hz）：板模態對
  - **Bridge hill**（2000–4000 Hz）：琴橋共振 → 投射力
  - **Formant peak**（~3000 Hz）：名琴的「歌唱性」特質
- 偶極校正：低頻模態增益 ∝ (f/f_ref)²（同 phys-piano）
- 複用 `phys-core::modal` 框架

#### D. Sympathetic Coupling — 弦共振

- 4 弦通過 bridge 耦合
- 當一根弦振動時，其他弦的泛音若接近會產生共振
- 耦合係數 ~0.001–0.005（比鋼琴弱，因為小提琴橋較輕）

### 2.3 可調參數（DSL `@param`）

| 參數 | 範圍 | 預設 | 說明 |
|------|------|------|------|
| `bow_pressure` | 0.0–1.0 | 0.5 | 弓壓（影響音色亮度） |
| `bow_position` | 0.0–1.0 | 0.15 | 弓位（0=橋, 1=指板） |
| `vibrato_rate` | 0.0–8.0 | 5.5 | 揉弦速率 Hz |
| `vibrato_depth` | 0.0–1.0 | 0.3 | 揉弦深度（半音比例） |
| `brightness` | 0.0–1.0 | 0.5 | 高頻含量控制 |
| `body_mix` | 0.0–1.0 | 0.6 | 琴身共振混合量 |
| `sympathetic_mix` | 0.0–1.0 | 0.3 | 弦共振量 |

## 3. 與 phys-core 的複用

| phys-core 模組 | 小提琴用途 | 鋼琴已驗證 |
|---------------|-----------|-----------|
| `waveguide` (delay + allpass + loss) | 弦振動 | ✅ |
| `modal` | 琴身共振 | ✅（soundboard） |
| `junction` (scattering) | bridge 耦合 | ✅（coupled_strings） |
| `exciter` | **新增 bow exciter** | hammer ✅ |
| `biquad` | 各種濾波 | ✅ |

**新增需求**：`phys-core::exciter::bow` — 帶磁滯的弓弦摩擦模型

## 4. 開發階段

### Phase 3A: Bow Exciter + 單弦

1. 實作 `phys-core::exciter::bow`（McIntyre-Schumacher-Woodhouse 摩擦模型）
2. 建立 `phys-violin::bowed_string`（利用 phys-core waveguide）
3. 單弦測試：能產生穩定自激振盪，stick-slip 音色
4. 弓位/弓壓/弓速參數測試：sul ponticello vs sul tasto 音色差異
5. 收集參考錄音（開放弦 G3/D4/A4/E5）

### Phase 3B: Body Resonator + 完整音色

6. 從文獻收集小提琴 body modal 參數（20+ modes）
7. 實作 `phys-violin::body`（複用 phys-core modal 框架）
8. 整合 bowed_string → bridge → body
9. A/B 對比參考錄音，調參

### Phase 3C: 表現力 + 4 弦耦合

10. 自動 vibrato（LFO → pitch modulation）
11. 4 弦 sympathetic coupling（通過 bridge）
12. 動態弓奏：attack 弓壓漸增、release 弓壓漸減
13. 可選：portamento（滑音）、pizzicato（撥弦）模式

### Phase 3D: 帶回 Bloop

14. `phys-export` 包裝成 `Instrument` trait
15. 替換 Bloop 的 `bowed_string.rs`
16. DSL 關鍵字：`phys_violin` / `violin`（覆蓋舊的）
17. TUI GraphView 信號鏈圖

## 5. 開源資源

### 論文（演算法來源）

| 論文 | 用途 |
|------|------|
| McIntyre, Schumacher, Woodhouse 1983 | 弓弦交互作用基礎理論 |
| Smith 1986 | Digital waveguide bowed string |
| Välimäki 1995 | 改進的弓弦 waveguide |
| Bissinger 2008 | 小提琴 body modal 數據（600+ 把琴量測） |
| Dünnwald 1991 | 小提琴音色分類（A0/CBR/B1/Bridge hill） |
| Woodhouse 2004 | Bowed string 瞬態建模 |

### 可複用代碼（MIT/Apache-2.0）

| 資源 | 用途 |
|------|------|
| STK BowedString (MIT) | 演算法架構參考 |
| phys-core (自有) | waveguide、modal、junction 原語 |

### 參考但不抄（GPL）

| 資源 | 研究重點 |
|------|---------|
| Faust pm.lib `violinModel` | 弓弦耦合的信號流設計 |
| RipplerX | 弦色散公式 |

## 6. 風險與備案

| 風險 | 影響 | 備案 |
|------|------|------|
| 摩擦模型不穩定（wolf note） | 低音弦出現嘯叫 | 限制弓壓上限 + 阻尼 |
| Body modal 數據不足 | 音色不夠真實 | 用 mesh2faust 從 3D 模型提取 |
| CPU 超標 | 無法即時合成 | 減少 body modes 數量 (30→15) |
| 弓弦起音不自然 | 攻擊瞬態太硬或太軟 | 弓壓動態曲線微調 |
