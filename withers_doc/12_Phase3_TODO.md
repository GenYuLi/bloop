# Phase 3 TODO — 鋼琴 & 吉他待辦事項

> 更新時間：2026-03-05

---

## 🎹 鋼琴：需要使用者研究後回來微調

### 現狀
- Phase 3b 已完成電吉他遷移（✅）和鋼琴重構（⚠️ 音色未通過聽覺測試）
- 目前用 commuted waveguide + 純泛音填充 delay line
- **核心問題**：KS (Karplus-Strong) 適合撥弦樂器（吉他），不太適合擊弦樂器（鋼琴）。用預計算的泛音序列填充 delay line 雖然消除了噪音敲擊問題，但音色仍不夠自然

### 待研究：鋼琴物理運動的偏微分方程組

#### PDE 1: 剛性弦振動方程（Stiff String Equation）
```
∂²y/∂t² = c²·∂²y/∂x² - κ²·∂⁴y/∂x⁴ - 2b₁·∂y/∂t - 2b₂·∂³y/(∂t·∂x²)
```
- `y(x,t)` = 弦在位置 x、時間 t 的位移
- `c` = 橫波速度 = √(T/ρ)（張力/線密度）
- `κ` = 剛性係數 = √(EI/ρ)（楊氏模量 × 截面慣性矩 / 線密度）
- `b₁` = 頻率無關的阻尼（空氣阻力等）
- `b₂` = 頻率相關的阻尼（弦內部摩擦 — **這就是為什麼高頻衰減更快**）
- **第四階偏導 ∂⁴y/∂x⁴ 是鋼琴和吉他的關鍵差別** — 造成非諧波性（inharmonicity），讓泛音頻率微微偏高

#### PDE 2: 琴槌-弦交互作用（Hammer-String Interaction）
```
F(t) = K · max(0, η_H(t) - y(x₀, t))^p
m_H · d²η_H/dt² = -F(t)
```
- `η_H(t)` = 琴槌位置
- `y(x₀, t)` = 弦在打擊點 x₀ 的位移
- `K` = 毛氈剛性係數（取決於音域：低音軟 → 高音硬）
- `p` = 非線性指數（2.0-3.5）— **核心**：pp 時毛氈軟 → 長接觸 → 暗音；ff 時壓到底 → 短接觸 → 亮音
- `m_H` = 琴槌質量（低音 ~12g → 高音 ~5g）
- **力 F 是 time-varying 的** — 不是一個固定的脈衝形狀，而是隨弦的反饋動態變化的

#### PDE 3: 音板振動（Soundboard）
```
D·∇⁴w + ρ_p·h·∂²w/∂t² = f(x,y,t)
```
- `w(x,y,t)` = 音板在 (x,y) 位置的位移
- `D` = 板剛度
- `ρ_p·h` = 板面密度
- `f` = 從琴碼傳來的力（弦→琴碼→板）

### 研究方向

1. **FDTD（有限差分時域法）**
   - 直接數值求解 PDE — 最精確但計算量大
   - Pianoteq 的基礎技術
   - 參考：Bensa et al. 2003, Chabassier 2012
   - **優點**：物理上最正確，琴槌-弦互動自然產生
   - **缺點**：每根弦需要數百個空間離散點，CPU 密集

2. **Modal synthesis（模態合成）**
   - 將弦振動分解為模態（振動模式）
   - 每個模態 = 一個二階 ODE（阻尼振盪器）
   - 琴槌力分配到各模態（根據打擊位置的模態振幅）
   - **優點**：物理正確，計算量可控（選擇模態數量）
   - **缺點**：需要預計算模態參數
   - **適合 bloop**：可以和現有 ModalBank 架構整合

3. **Digital waveguide with proper hammer model（改進的波導）**
   - 保留 delay line 但改用 PDE 2 的琴槌模型
   - Delay line 從空開始，琴槌在接觸期間逐 sample 注入力
   - **這是原計劃 Step 5 的做法**（HammerState），但之前嘗試時遇到穩定性問題
   - 需要仔細校準 K, p, m_H 參數

4. **混合方法：Commuted + better excitation signal**
   - 不用 PDE 即時計算，而是離線（或預計算）用 PDE 生成 excitation table
   - 類似取樣但只取樣 excitation signal，不是完整音色
   - Pianoteq 的一些版本也用這種混合方法

### TODO 清單

- [ ] **研究** — 閱讀 Bensa 2003 + JOS PASP Chapter 9 的琴槌模型部分
- [ ] **研究** — 理解 FDTD vs modal synthesis 的 tradeoff（精度 vs CPU）
- [ ] **實驗** — 嘗試用 Python/NumPy 快速原型驗證 PDE 2 的琴槌模型
  - 用 Euler 法數值積分 hammer-string interaction
  - 觀察不同 K, p, m_H 組合產生的力脈衝形狀
  - 確認 pp/ff 力脈衝的頻譜差異
- [ ] **決定** — 選擇實作方案：
  - (a) 在現有 KS 迴路中加入 per-sample 琴槌力注入（原計劃 Step 5）
  - (b) 改用 modal synthesis（每根弦 = N 個阻尼振盪器）
  - (c) 預計算 excitation table（離線 PDE → lookup table）
- [ ] **實作** — 根據研究結果重寫 `PianoString::strike()` 和 `process()`
- [ ] **調參** — K, p, m_H 針對每個 Register 校準
- [ ] **聽覺測試** — 通過使用者測試才能標記完成

### 目前程式碼中已完成但需要保留的部分
- ✅ `Register` enum + 音域劃分
- ✅ `PianoKey` 多弦齊奏 + 偏調
- ✅ `DispersionAllpass` 非諧波性（但級數可能需要調整）
- ✅ `ModalBank::piano_soundboard()` 音板模態（參數可能需要微調）
- ✅ Piano struct 的 voice allocation、sustain pedal、參數系統
- ✅ Soft saturation on output（不在迴路內）
- ⚠️ `compute_excitation()` — 等研究結果決定是否保留或重寫
- ⚠️ OnePole loss filter — 可能改用 biquad 或其他衰減模型

---

## 🎸 吉他：Phase 3b 已完成遷移，後續待辦

### 已完成（Phase 3b Part 1）
- ✅ ElectricGuitar 改為包裝 AcousticGuitar（body_mix=0）
- ✅ 刪除舊 guitar.rs
- ✅ Factory 註冊 DispersionAllpass + ModalBank
- ✅ cargo test 通過

### 待辦（Phase 3c+）

- [ ] **弦共振 — Phase 3c**
  - 吉他 6×6 sympathetic string resonance
  - 當一根弦振動時，其他弦的共振頻率附近會微微振動
  - 需要新的 `StringCoupler` DSP node
  - 設計在 `docs/plans/2026-03-03-dsp-graph-design.md §14`

- [ ] **AcousticGuitar 音色微調**
  - 目前 body resonance 用 broadband noise burst at note_on → 可能也需要研究吉他的更精確激勵模型
  - pluck position 對音色的影響可能需要更精細的建模
  - starlight_coffee.bloop 的吉他部分需要重新錄製（目前全是單音，需要和弦）

- [ ] **ElectricGuitar 拾音器模型 — Phase 3f**
  - 目前用簡單的 EQ 模擬
  - 需要 `PickupModel` node（magnetic pickup frequency response）
  - 需要 `CabinetIR` node（音箱模擬）
  - 需要 `TubeDistortion` node（真空管過載）

- [ ] **低音吉他 — Phase 3d**
  - 四弦，更長的 delay line
  - 特殊的 pluck/slap/pop 技巧
  - 可能需要 `DualDelay` node（bass string 的雙段振動）

---

## 📋 Phase 3 總覽

| Phase | 內容 | 狀態 | 備註 |
|-------|------|------|------|
| 3a | 核心 node + AcousticGuitar | ✅ 完成 | commit 7f9561a |
| 3b | 電吉他遷移 | ✅ 完成 | guitar.rs 已刪除 |
| 3b | 鋼琴非線性琴槌 | ⏸️ 暫停 | 等使用者研究 PDE 後回來 |
| 3c | 弦共振 | 待定 | StringCoupler node |
| 3d | 低音吉他 | 待定 | |
| 3e | Pad/keys 精修 | 待定 | |
| 3f | Amp/cab modeling | 待定 | PickupModel, CabinetIR, TubeDistortion |
