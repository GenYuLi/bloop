# bloop-phys — 物理建模研究引擎

## 概述

獨立 Rust workspace，專注樂器物理建模研究。
鋼琴是第一個目標樂器，驗證通過後將核心演算法帶回 Bloop 主線。

設計文件：`docs/plans/2026-03-07-bloop-phys-design.md`

## Build & Run (workspace 建立後)

```bash
cd bloop-phys
cargo build --release
cargo test
cargo bench                    # 效能基準
```

## Workspace 結構

```
crates/
  phys-core/      # 通用物理原語 (waveguide, modal, junction, exciter)
  phys-measure/   # 音色量測 (LSD, MFCC, Zimtohrli, DTW)
  phys-piano/     # 鋼琴模型 (hammer ODE, coupled strings, soundboard)
  phys-export/    # Bloop 整合 (Instrument trait bridge)
tools/
  ddsp-trainer/   # Python DDSP (獨立工具)
research/
  algorithms/     # 從論文萃取的演算法偽碼（無 GPL 污染）
  parameters/     # 物理參數表 (JSON)
```

## 核心計算方法

| 物理現象 | 演算法 |
|---------|--------|
| 弦振動 | Digital Waveguide (delay + allpass dispersion + biquad loss) |
| 板/響板 | Modal decomposition (~50 modes)，備案 FDTD 2D mesh |
| 耦合 | Bridge junction + scattering matrix |
| 激發 | Per-sample ODE (Hammer: Hertzian contact) |

## Coding Conventions

繼承 Bloop 主線慣例（見根目錄 `CLAUDE.md` + `memory/rust-conventions.md`），另加：

### 物理建模特殊規則

- **GPL 剝離**：所有演算法必須從原始論文實作，不參考 GPL 代碼細節
- **物理參數**：來自論文/量測數據，存為 JSON 在 `research/parameters/`
- **可驗證性**：每個模組都要有對比真實錄音的量測測試
- **文獻引用**：每個物理公式標註來源論文（作者 + 年份）
- **浮點精度**：物理模擬可用 f64 以避免累積誤差；最終輸出轉 f32

### 效能要求

- 單音 < 5% CPU @ 44.1kHz（可即時合成）
- 避免 per-sample allocation（同 Bloop hot path 規則）
- 量測模組不在 hot path，可用 heap 分配

## 量測系統

每次 `cargo test` 自動對比真實錄音：
- **LSD** (Log-Spectral Distance)：頻譜能量差異
- **MFCC** cosine distance：音色特徵差異
- **Zimtohrli**：心理聲學感知距離（移植 Google Apache-2.0）
- **DTW**：時間軸自動對齊

參考錄音放在 `crates/phys-piano/reference/`。

## 開發階段

| Phase | 內容 |
|-------|------|
| 0 | 基礎研究：論文閱讀 + 開源演算法萃取 + 工具鏈驗證 |
| A | 量測系統 + workspace 骨架 |
| B | 鋼琴核心物理 (waveguide + hammer + coupled strings) |
| C | 響板 + 調參 |
| D | 帶回 Bloop (Instrument trait 包裝) |

## 與 Bloop 主線的關係

- bloop-phys 是獨立 workspace，不共用 Cargo.toml
- 成果通過 `phys-export` crate 包裝成 `Instrument` trait 帶回
- Python 原型已在 Bloop `prototypes/` 完成驗證
- Bloop 主線可同時進行 Pad 改進等工作
