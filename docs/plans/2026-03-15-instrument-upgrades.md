# 樂器升級計畫：OK 層 + BASIC 層全面改進

> 日期：2026-03-15
> 狀態：In Progress
> 範圍：SynthLead、Wind、WaterDrop、Vegetation、Rain

## 1. 總覽

基於 2026-03-15 樂器品質盤點，以下 5 個樂器需要升級。
Violin 已獨立規劃為 Phase 3（見 `bloop-phys/docs/plans/2026-03-13-phys-violin-design.md`）。

### 優先級排序

| 優先 | 樂器 | 層級 | 現狀 | 升級方向 | 難度 |
|------|------|------|------|---------|------|
| 1 | SynthLead | OK | 雙振盪器 + 共用 LP | Per-voice filter + formant | 中 |
| 2 | WaterDrop | BASIC | 單 Minnaert 振盪器 | 多模態氣泡 + splash coupling | 中 |
| 3 | Wind | OK | 多層噪聲 + LFO | 紊流級聯 + 渦流共振 | 中 |
| 4 | Vegetation | BASIC | 純濾波噪聲 | 莖/葉共振模態 + aeolian | 中 |
| 5 | Rain | BASIC | WaterDrop + 噪聲 | 物理碰撞 + 多表面 | 中 |

## 2. 各樂器升級規格

---

### 2.1 SynthLead 升級

**檔案**：`src/synth/synth_lead.rs`

**現狀問題**：
- 全 voice 共用一個 LP filter → 所有音符音色完全一樣
- 無 filter envelope → 音色靜態、缺乏表現力
- 僅 7 個參數

**升級內容**：
1. **Per-voice resonant filter** — 每個 voice 獨立的 biquad LP，有獨立 cutoff 追蹤
2. **Filter envelope** — 獨立 ADSR 控制 cutoff 掃頻（attack 時 cutoff 上升，decay 下降）
3. **Velocity → filter** — velocity 影響 filter cutoff 開度（彈大聲 → 更亮）
4. **Portamento** — 可選的滑音（per-voice pitch interpolation）
5. **Pulse width modulation** — Square wave 加入 PWM（LFO → duty cycle）

**新增參數**：
- `filter_env_amount`: 0.0–1.0 (filter envelope depth)
- `filter_attack/decay/sustain/release`: filter ADSR
- `vel_to_filter`: 0.0–1.0 (velocity sensitivity)
- `pwm_depth`: 0.0–1.0 (PWM modulation depth)
- `portamento_time`: 0.0–1.0 (glide time)

---

### 2.2 WaterDrop 升級

**檔案**：`src/synth/water_drop.rs`

**現狀問題**：
- 單一 Minnaert 頻率振盪器 → 聽起來像電子音效
- 無多模態 → 缺乏水滴的複雜共振特性
- Chirp 曲線固定 → 每滴水聽起來一樣

**升級內容**：
1. **多模態氣泡共振** — 3-5 個 inharmonic modal frequencies（基於 Minnaert 公式的高階模態）
2. **氣泡大小隨機化** — 每滴水的 bubble radius 隨機變化 → 頻率變化
3. **Splash transient** — 撞擊瞬態用短脈衝白噪 + HP filter（模擬水花飛濺）
4. **Secondary ripple coupling** — 主氣泡消失後產生 2-3 個更小的次級氣泡
5. **表面材質** — 不同表面（水面、金屬、木頭）影響 damping 和 frequency

**新增參數**：
- `bubble_size`: 0.0–1.0 (controls base frequency)
- `splash_amount`: 0.0–1.0 (splash transient intensity)
- `surface_type`: 0.0–1.0 (0=water, 0.5=wood, 1=metal)
- `ripple_count`: 1–5 (secondary ripple count)

---

### 2.3 Wind 升級

**檔案**：`src/synth/nature/wind.rs`

**現狀問題**：
- 純噪聲 + LFO 調制 → 缺乏物理真實感
- 無渦流共振（aeolian tone）→ 風穿過物體時的嘯叫聲缺失
- 陣風模式固定 → 不夠自然

**升級內容**：
1. **Kolmogorov 紊流頻譜** — 替換 pink noise，用 -5/3 power law 紊流頻譜
2. **渦流嘯聲（Aeolian tone）** — 窄帶共振器模擬風穿過縫隙/邊緣的嘯叫
3. **陣風模型改進** — 用 Ornstein-Uhlenbeck 隨機過程替代固定 LFO（更自然的起伏）
4. **方向感** — 風速影響頻譜重心（快風 → 頻率上移）
5. **物體互動** — 風穿過不同物體（樹葉沙沙、電線嗡嗡）的共振層

**新增參數**：
- `turbulence`: 0.0–1.0 (紊流強度)
- `whistle_freq`: 100–2000 Hz (aeolian tone 中心頻率)
- `whistle_amount`: 0.0–1.0 (嘯叫量)
- `gust_rate`: 0.1–2.0 Hz (陣風頻率)

---

### 2.4 Vegetation 升級

**檔案**：`src/synth/nature/vegetation.rs`

**現狀問題**：
- 純濾波噪聲 → 所有植物聽起來像白噪音
- Banyan 的 aeolian tone 是唯一有共振的，但很基礎
- 缺乏枝幹/葉片的物理共振特性

**升級內容**：
1. **葉片 flutter 模態** — 2-4 個 modal 共振器模擬葉片振動（薄板模態）
2. **枝幹共振** — 低頻 modal（50-200 Hz）模擬樹幹/枝條的搖擺
3. **風速響應** — 風速（intensity）影響激發強度和頻率分布
4. **碰撞沙沙聲** — 葉片間碰撞用短脈衝 + bandpass（模擬 rustle）
5. **各植物類型差異化**：
   - Grass：高頻 flutter 主導，無枝幹共振
   - Leaves/Bush：中頻 flutter + 碰撞 rustle
   - BigTree：強低頻枝幹 + 廣譜葉片
   - Banyan：氣根低頻共振 + aeolian tone（已有，增強）

**新增參數**：
- `leaf_density`: 0.0–1.0 (葉片密度 → rustle 量)
- `trunk_resonance`: 0.0–1.0 (枝幹共振量)
- `flutter_rate`: 0.0–1.0 (葉片 flutter 速率)

---

### 2.5 Rain 升級

**檔案**：`src/synth/rain.rs`

**現狀問題**：
- 基於舊版 WaterDrop + 噪聲混合 → 升級 WaterDrop 後 Rain 也需同步
- 缺乏不同表面的打擊音色（屋頂 vs 水面 vs 泥土）
- 雨滴大小分布固定

**升級內容**：
1. **同步使用升級後的 WaterDrop** — 複用多模態氣泡模型
2. **Marshall-Palmer 雨滴大小分布** — 指數分布的雨滴半徑（物理正確）
3. **多表面層** — 同時模擬：水面（splash）、硬表面（tap）、植物（rustle）
4. **Intensity 動態** — 雨量從小到大的漸進變化（drizzle → downpour）
5. **雷聲層（可選）** — 低頻隆隆聲（filtered noise burst + long reverb tail）

**新增參數**：
- `surface_mix`: 0.0–1.0 (0=water, 0.5=roof, 1=foliage)
- `drop_size`: 0.0–1.0 (平均雨滴大小)
- `thunder`: 0.0–1.0 (雷聲機率/強度)
- `spatial_spread`: 0.0–1.0 (空間散佈感)

## 3. 實作原則

- **Hot path 禁忌**：process/process_block 內禁止 heap alloc、I/O、locks
- **Named constants**：所有 DSP magic number 用 `SCREAMING_SNAKE` 常數 + 註解
- **向後相容**：升級不改變現有 DSL 語法，新參數有合理預設值
- **測試**：每個升級需 WAV export + 聽測驗證

## 4. 完成檢查清單

- [x] SynthLead: per-voice filter + filter envelope + velocity sensitivity + PWM (2026-03-16)
- [x] WaterDrop: 4-modal bubble + splash transient + surface type + fixed-array voices (2026-03-16)
- [x] Wind: Kolmogorov turbulence + aeolian tone Q=15 + OU gusts + 64-sample throttle (2026-03-16)
- [x] Vegetation: 4 leaf flutter modes + trunk resonance + rustle transients (2026-03-16)
- [x] Rain: Marshall-Palmer + 3 surface layers + thunder + params infrastructure (2026-03-16)
- [x] Code review fixes: rain magic number, wind note_off smooth_intensity reset (2026-03-16)

### 追加實作（2026-03-17）
- [x] SynthLead: portamento_time — per-voice exponential pitch interpolation, 0.0=instant, 1.0=~500ms glide
- [x] Rain: spatial_spread — native stereo (is_stereo=true), constant-power pan law, decorrelated ambient wash
