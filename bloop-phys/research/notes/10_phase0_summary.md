# Phase 0 研究總結

> 日期：2026-03-07
> 狀態：研究完成，待 review

---

## 1. 研究清單完成狀態

| # | 主題 | 檔案 | 狀態 |
|---|------|------|------|
| 01 | 琴槌物理 | `01_hammer_physics.md` | ✅ 完成 |
| 02 | 耦合弦與雙重衰減 | `02_coupled_strings.md` | ✅ 完成 |
| 03 | 剛性弦 Waveguide + Loss Filter | `03_stiff_string_waveguide.md` | ✅ 完成 |
| 04 | 響板與共鳴體建模 | `04_soundboard_body.md` | ✅ 完成 |
| 05 | 開源鋼琴實作架構調查 | `05_open_source_survey.md` | ✅ 完成 |
| 06 | 音色量測方法 | `06_audio_metrics.md` | ✅ 完成 |
| 07 | 弦物理參數表 | `parameters/piano_strings.json`, `guitar_strings.json` | ✅ 完成 |
| 08 | Rust DSP 生態系 | `08_rust_ecosystem.md` | ✅ 完成 |
| 09 | mesh2faust 工具鏈 | `09_modal_extraction_tools.md` | ⏳ 待補 |

---

## 2. 關鍵架構決策（從研究中萃取）

### 2.1 鋼琴信號流

```
NoteOn(velocity)
  │
  ▼
HammerODE (Hertzian contact: F = K × max(0, η-y)^p)
  │ F(t) per-sample injection
  ▼
StiffString × 3 (DWGS: delay + allpass dispersion + biquad loss)
  │ string outputs at bridge
  ▼
CoupledStrings (scattering matrix OR secondary resonator bank)
  │ dual-decay envelope: prompt + aftersound
  ▼
Soundboard (modal synthesis ~50 modes)
  │
  ▼
Output
```

### 2.2 核心技術選擇

| 元件 | 方法 | 理由 | 來源 |
|------|------|------|------|
| 琴槌 | Hertzian ODE (Störmer-Verlet) | 非線性力脈衝是力度相依音色的根源 | 01, 05 |
| 弦 | DWGS (delay + allpass + biquad) | 高效 + 精確色散/損耗 | 03, 05 |
| 耦合 | 散射矩陣（優先）或次要共振器 | 兩種都可，散射矩陣物理更正確 | 02, 05 |
| 響板 | Modal synthesis (~50 modes) | 比 FDTD 便宜 10-100x，品質足夠 | 04 |
| 損耗 | Biquad filter（非 OnePole） | OnePole 只能 1/f 衰減，物理是 1/f² | 03 |
| 量測 | LSD + MFCC + Multi-res STFT | 簡單、可 Rust 實作、自動化 | 06 |

### 2.3 從開源調查學到的教訓（05）

1. **不用交換合成模擬琴槌**：力度連續性太重要
2. **高音鍵需特殊處理**：C7+ 的 delay line 只有 ~10-20 samples，考慮改用共振器
3. **橋接阻抗是弦→板的關鍵介面**：必須明確建模
4. **Bank 的次要共振器方法比散射矩陣簡單**：但我們已有散射矩陣原型
5. **縱向模態 = 橫向模態的和/差**：可在模態域計算，不需額外 waveguide
6. **耦合模式應是一級抽象**：設計 CouplingMode enum（學自 Resonarium）
7. **SIMD 友好的資料佈局**：從一開始就考慮

### 2.4 Rust 依賴決策（08）

| Crate | phys-core | phys-measure | phys-piano | phys-export |
|-------|-----------|-------------|------------|-------------|
| rustfft | - | ✅ | - | - |
| realfft | - | ✅ | - | - |
| hound | - | ✅ | - | - |
| serde + serde_json | - | ✅ | ✅ | ✅ |
| criterion | dev | - | dev | - |
| approx | dev | dev | dev | - |

**關鍵：phys-core 運行時零外部依賴。** 小矩陣（2x2 ~ 6x6 散射矩陣）手寫，不用 nalgebra。

---

## 3. 物理參數摘要

### 鋼琴弦（從 07 / parameters/piano_strings.json）

| Register | 代表音 | B 係數 | 琴槌質量 | K | p | 弦數 |
|----------|--------|--------|---------|---|---|------|
| Bass | A0 | 0.00012 | 11g | 1×10⁸ | 2.5 | 1 |
| Tenor | C3 | 0.0006 | 9g | 2×10⁸ | 2.8 | 3 |
| Mid | C4 | 0.0012 | 7g | 4×10⁸ | 3.0 | 3 |
| Treble | C7 | 0.04 | 4.5g | 1×10⁹ | 3.3 | 3 |

**關鍵觀察**：
- B 係數跨 3 個數量級（bass 10⁻⁴ → treble 10⁻¹）
- 琴槌剛度 K 跨 1.5 個數量級
- C7+ 無制音器
- Bass 弦為繞線弦（copper on steel），中高音為裸鋼弦

### 量測系統管線（從 06）

```
Reference WAV ──┐
                ├──→ DTW 對齊 ──→ LSD (頻譜) + MFCC (音色) + STFT Loss
Synthesized WAV ┘                   │
                                    ▼
                              Score Report (pass/fail + 距離值)
```

門檻：LSD < 2.0 dB + MFCC cosine > 0.85 = 通過

---

## 4. Phase A 實作建議

基於研究結果，Phase A 的優先順序：

### Phase A1：量測系統（phys-measure）
1. `stft.rs`：FFT + 窗函數 + hop size
2. `lsd.rs`：Log-Spectral Distance
3. `mfcc.rs`：Mel filterbank + DCT + cosine distance
4. `dtw.rs`：FastDTW
5. `report.rs`：自動產生比較報告
6. 收集真實鋼琴錄音（A0, C4 pp/mf/ff, C7）
7. 建立 baseline：現有 Bloop piano vs reference

### Phase A2：phys-core 基礎原語
1. `delay_line.rs`：高品質 delay line（分數延遲插值）
2. `allpass.rs`：一階 allpass（用於色散）
3. `biquad.rs`：biquad filter（用於損耗）
4. `waveguide.rs`：組裝成 DWGS string

---

## 5. 風險與待解決問題

| 風險 | 影響 | 緩解 |
|------|------|------|
| 高音鍵 delay line 太短 | C8 只有 ~10 samples | 考慮切換到 modal synthesis |
| 散射矩陣穩定性 | 耦合可能導致數值爆炸 | 能量守恆的數值格式（Chabassier 2013） |
| Zimtohrli Rust port 複雜度 | 可能太大 | 先用 LSD + MFCC，Phase C 再考慮 |
| 響板模態參數來源 | 缺乏公開數據 | 使用文獻值 + mesh2faust 補充 |
| f64 vs f32 | 琴槌 ODE 需要精度 | ODE 用 f64，最終輸出轉 f32 |

---

## 6. 檔案清單

```
bloop-phys/
  CLAUDE.md                                    # 子專案指引
  Cargo.toml                                   # workspace root
  crates/
    phys-core/   (Cargo.toml + src/lib.rs + 4 modules)
    phys-measure/ (Cargo.toml + src/lib.rs + 5 modules)
    phys-piano/  (Cargo.toml + src/lib.rs + 5 modules)
    phys-export/ (Cargo.toml + src/lib.rs)
  docs/
    plans/2026-03-07-bloop-phys-design.md      # 設計文件
    research/                                   # 研究筆記
  research/
    notes/
      01_hammer_physics.md                      # 28KB
      02_coupled_strings.md                     # 35KB
      03_stiff_string_waveguide.md              # 35KB
      04_soundboard_body.md                     # 40KB
      05_open_source_survey.md                  # 42KB
      06_audio_metrics.md                       # 40KB
      08_rust_ecosystem.md                      # 待確認
      10_phase0_summary.md                      # 本文件
    parameters/
      piano_strings.json                        # 11 音參數
      guitar_strings.json                       # 3 類吉他 × 6 弦
```

---

*Phase 0 研究完成。下一步：Phase A 量測系統 + phys-core 基礎原語。*
