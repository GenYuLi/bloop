# bloop-phys: 物理建模研究引擎設計文件

> 日期：2026-03-07
> 狀態：Draft

## 1. 目標

建立獨立的 Rust workspace，專注**樂器物理建模**研究。鋼琴是第一個目標樂器，
驗證通過後將核心演算法帶回 Bloop 主線。

### 不在範圍內（Phase 1 以後再考慮）
- 自然環境音（雨、風、火）
- 人聲合成
- Pad 改進（屬於 Bloop 主線工作）

## 2. 架構

### 2.1 Workspace 結構

```
bloop-phys/
  Cargo.toml                    # workspace root
  crates/
    phys-core/                  # 通用物理原語
      src/
        waveguide.rs            # Stiff string: delay + allpass dispersion + biquad loss
        fdtd_mesh.rs            # 2D FDTD mesh (響板/鼓面/板)
        modal.rs                # Modal decomposition (N-mode 共振器)
        junction.rs             # Coupling junction (bridge/nut scattering)
        exciter.rs              # Hammer ODE, pluck, bow, mallet
    phys-measure/               # 音色量測系統
      src/
        spectral_distance.rs    # Log-Spectral Distance (LSD)
        mfcc.rs                 # Mel-frequency cepstral coefficients
        zimtohrli.rs            # Port Zimtohrli core (Apache-2.0)
        dtw.rs                  # Dynamic Time Warping
        report.rs               # 自動產生對比報告
    phys-piano/                 # 鋼琴專用模型
      src/
        hammer.rs               # Hertzian contact ODE (Stoermer-Verlet)
        string_model.rs         # Stiff string + frequency-dependent loss
        coupled_strings.rs      # Scattering matrix + dual-decay
        soundboard.rs           # Modal (~50 modes) 或 FDTD 2D mesh
        piano.rs                # 組裝完整鋼琴
      reference/                # 真實鋼琴錄音 (用於量測對比)
    phys-export/                # 與 Bloop 整合
      src/
        bloop_bridge.rs         # 包裝成 Instrument trait
        param_table.rs          # 讀取 JSON 參數表
  tools/
    ddsp-trainer/               # Python 獨立工具 (可微分參數估計)
  research/                     # Phase 0 研究筆記 + 萃取的知識
    algorithms/                 # 從參考資料萃取的演算法 (去 GPL 化)
    parameters/                 # 從文獻/工具提取的物理參數
  benches/                      # 效能基準測試
```

### 2.2 核心計算方法

混合架構：
- **弦振動**：Digital Waveguide（delay line + allpass dispersion + biquad loss）
- **響板/板振動**：Modal decomposition 為主，FDTD 2D mesh 為備案
- **耦合**：Bridge junction + scattering matrix
- **激發**：Per-sample ODE（hammer、bow 等）

### 2.3 音色量測

內建在引擎核心，每次 `cargo test` 自動對比真實錄音：
- Log-Spectral Distance (LSD)：頻譜能量差異
- MFCC cosine distance：音色特徵差異
- Zimtohrli：心理聲學感知距離（移植 Google 的 Apache-2.0 實作）
- DTW：時間軸自動對齊

## 3. 開源資源盤點

### 可直接使用 (Apache-2.0 / MIT)

| 資源 | 用途 | 授權 |
|------|------|------|
| Zimtohrli (Google) | 心理聲學音色距離 | Apache-2.0 |
| STK (Perry Cook) | 30+ 樂器演算法參考 | MIT |
| FunDSP | Rust DSP pattern 參考 | Apache-2.0/MIT |
| dasp | Rust PCM 底層原語 | Apache-2.0/MIT |
| spectrum-analyzer | no_std FFT 分析 | MIT |

### 只能看演算法，不能抄代碼 (GPL)

| 資源 | 值得研究的部分 | 授權 |
|------|---------------|------|
| FigBug/Piano | Hammer ODE + longitudinal modes + soundboard | GPL-3 |
| Qiano | Waveguide piano 完整架構 | GPL-2 |
| RipplerX | 9 種共振器偏微分泛音公式 | GPL-3 |
| Faust pm.lib | 物理建模原語設計模式 | GPL-2 |
| Resonarium | Waveguide + modal 統一架構 | GPL-3 |

### 工具使用（產生數據不受 GPL）

| 工具 | 用途 |
|------|------|
| mesh2faust | 3D mesh → FEM → modal 參數 (頻率, Q, 振幅) |
| Faust compiler | 驗證演算法正確性（不嵌入輸出代碼） |

## 4. GPL 剝離策略

1. **演算法層面**：從原始論文（Chaigne 1994, Weinreich 1977, Bank 2000 等）
   獨立實作，不參考 GPL 代碼的具體實作細節
2. **參數層面**：物理常數（弦張力、槌質量等）來自論文和量測數據，不受著作權保護
3. **工具層面**：mesh2faust 產生的 modal 數據（頻率/Q/振幅）是物理事實，
   不是衍生作品
4. **驗證層面**：可以用 GPL 軟體的輸出音訊做 A/B 對比，這是合理使用

## 5. 開發階段

### Phase 0: 基礎研究（先做）

深入研究以下參考資料，萃取可用知識：

1. **論文閱讀 + 筆記**
   - Chaigne & Askenfelt 1994: 琴槌力脈衝模型
   - Weinreich 1977: 耦合弦雙重衰減
   - Bank & Sujbert 2005: Biquad loss filter 設計
   - Bensa et al. 2003: 響板 modal 分析
   - Fletcher & Rossing 1998: 弦樂器物理學總覽

2. **開源演算法研究**（看但不抄）
   - FigBug/Piano: hammer-string 交互作用的架構設計
   - Faust pm.lib: waveguide chain/bridge/nut 抽象模式
   - RipplerX: membrane/plate/tube 偏微分泛音公式
   - STK (MIT): BowedString, Brass, Clarinet 實作方式

3. **工具鏈驗證**
   - mesh2faust: 能否從吉他/鋼琴 3D model 提取 modal data
   - Zimtohrli: 編譯測試，確認可移植到 Rust

4. **產出**
   - `research/algorithms/`: 從論文萃取的演算法偽碼（乾淨版，無 GPL 污染）
   - `research/parameters/`: 物理參數表（JSON 格式）
   - `research/notes/`: 研究筆記

### Phase A: 基礎設施 + 量測

1. 建立 workspace 骨架
2. 實作 `phys-measure`（LSD + MFCC + DTW + Zimtohrli port）
3. 收集真實鋼琴錄音 (A0, C4 pp/mf/ff, C7)
4. 建立 benchmark：現有 Bloop piano vs reference 的距離分數

### Phase B: 鋼琴核心物理

5. `phys-core::waveguide` — stiff string (delay + allpass + biquad loss)
6. `phys-piano::hammer` — Hertzian contact ODE
7. `phys-piano::coupled_strings` — scattering matrix + dual-decay
8. 每步跑量測，量化改進

### Phase C: 響板 + 調參

9. `phys-piano::soundboard` — modal ~50 modes (先試) 或 FDTD mesh
10. 手動調參
11. 可選：DDSP 自動調參（Python 工具）

### Phase D: 帶回 Bloop

12. `phys-export` 包裝成 Instrument trait
13. 替換 Bloop 的 `piano.rs`

## 6. 與 Bloop 主線的關係

兩條平行工作流：

```
Bloop 主線                    bloop-phys 子專案
──────────                    ────────────────
Pad 改進                      Phase 0: 研究
吉他微調                      Phase A: 量測系統
新樂器/DSL 功能               Phase B-C: 鋼琴物理
                              Phase D: 成果帶回 Bloop ←──┐
                                                         │
                              整合 ─────────────────────→┘
```

## 7. 成功指標

- **量化**：phys-piano 對真實鋼琴的 LSD ≤ 現有 Bloop piano 的 50%
- **主觀**：使用者聽測認為「這是鋼琴」而不是「電子琴」
- **效能**：單音 < 5% CPU @ 44.1kHz（可即時合成）
- **通用性**：phys-core 的原語可被用於至少 2 種不同樂器

---

## 8. 實作進度（更新至 2026-03-11）

### Phase B–D：已完成

| 模組 | 狀態 | 說明 |
|------|------|------|
| `phys-core::delay_line` | ✅ | DelayLine::for_frequency + 線性插值分數延遲 |
| `phys-core::biquad` | ✅ | Biquad + Thiran allpass 全通濾波器 |
| `phys-piano::hammer` | ✅ | Hertz 接觸 ODE，Velocity Verlet 積分 |
| `phys-piano::string_model` | ✅ | StiffString：DWGS + 色散全通 + 分數延遲 + biquad 損耗 |
| `phys-piano::coupled_strings` | ✅ | 散射矩陣耦合齊音弦，雙衰減包絡 |
| `phys-piano::soundboard` | ✅ | 12 模態，偶極修正增益，頻率相依 Q |
| `phys-piano::sympathetic` | ✅ | 12 個音名 KS 共振體，延音踏板啟動 |
| `phys-piano::piano` | ✅ | 完整 PianoModel：sustain_pedal、una_corda、Voice 管理 |
| Bloop 整合 | ✅ | `PhysPianoInstrument` wrapper，DSL 關鍵字 `phys_piano` |

### Phase E：音色改進（已完成）

| 改進 | 參數 | 效果 |
|------|------|------|
| 注入前置強調 | +10dB 高架 @ 2×f₀ | 補償 Hertz 接觸時間頻寬限制；僅在起音 ~4ms 有效 |
| 偶極修正響板 | gain ∝ (f/190)²（低頻模態） | 修正低頻輻射效率高估 |
| 高頻模態 Q 值 | Q: 5→1.5（1800Hz 模態） | 高頻自然衰減加快，減少混濁 |
| 弦共振耦合調整 | COUPLING_IN=0.0008, COUPLING_OUT=0.0003 | 踏板共鳴適量（原來過強） |
| Una corda 踏板 | 減少一根齊音弦，stiffness×0.85 | 柔音踏板效果 |
| Salamander 琴槌樣本 | rel1–rel88.flac | 替換 LCG 噪聲點擊聲（若樣本存在） |
| Presence EQ | +5dB 峰值 @ 3kHz Q=1.0 | 針對鋼琴清晰度頻帶，避免寬頻尖銳感 |
| Tanh 限幅調整 | 0.25×/4×（4× 餘量） | THD <0.4% @ 振幅 1.0（原 8%） |

### 關鍵調參教訓

- **注入前置強調不穩定閾值**：`PREEMPH_GAIN_DB` > ~11.3dB 時弦模型進入不穩定/爆炸狀態。安全最大值：+11.2dB。最終選擇 +10.0dB（保留安全餘量）。
- **IIR 濾波器狀態累積**：若在 force==0 時跳過 biquad 處理，下一音符觸發時舊狀態殘留導致爆炸性瞬態。修正：始終處理 + note_on 時 reset。
- **Tanh 失真測量干擾**：`(x×0.5).tanh()×2` 在振幅 1.0 時 THD=8%，人為拉高頻譜重心。改為 4× 餘量後測量可靠。

---

## 9. 未來計畫

### Phase 3: 物理建模小提琴（計畫中）

> 詳細設計：`docs/plans/2026-03-13-phys-violin-design.md`

**動機**：現有 `BowedStringVoice` 僅 3 個 body resonance + 簡化摩擦曲線，聽起來不像真的小提琴。

**核心思路**：複用 phys-core 已有原語（waveguide、modal、junction），新增 bow exciter（帶磁滯摩擦模型），加入 20+ body modes 和 4 弦 sympathetic coupling。

| Sub-phase | 內容 | 複用 phys-core |
|-----------|------|---------------|
| 3A | Bow exciter + 單弦自激振盪 | waveguide, biquad |
| 3B | Body resonator (20+ modes) + 完整音色 | modal, junction |
| 3C | Vibrato + 4 弦耦合 + pizzicato | — |
| 3D | 帶回 Bloop，替換 `bowed_string.rs` | phys-export |

**成功指標**：主觀聽測「像小提琴」、單音 < 5% CPU、bow exciter 可複用於 cello/viola。
