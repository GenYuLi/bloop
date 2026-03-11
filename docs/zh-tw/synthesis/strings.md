<!-- 翻譯自 ../../synthesis/strings.md -->

# 弦樂器

## 木吉他（Acoustic Guitar） — 延伸 Karplus-Strong + 物理琴體建模

> DSL 名稱：`guitar`、`acoustic_guitar`（兩者皆對應 `AcousticGuitar`）

**物理基礎**：撥弦以其基頻振動，基頻由弦的長度、張力和質量決定。能量逐漸消散，高頻的衰減速度快於低頻。

**演算法**：Karplus 與 Strong（1983）發現，以噪音填充的延遲線（Delay Line）加上回授路徑中的簡單平均濾波器，能自然地產生撥弦聲。

```
                    +----------------------+
  noise burst  -->  |     Delay Line       | --> output
                    |  (period = sr/freq)   |
                    +----------+-----------+
                               |
                         +-----v-----+
                         |  y = 0.5  |  <-- two-point average
                         | (x+x[-1]) |
                         +-----+-----+
                               |
                         +-----v-----+
                         | Dispersion|  <-- allpass 串聯（鋼弦非諧性）
                         |  Allpass  |
                         +-----+-----+
                               |
                         +-----v-----+
                         |  OnePole  |  <-- 頻率相關阻尼
                         |  LP filter|
                         +-----+-----+
                               |
                          feedback x 0.9997
                               |
                          +----v----+
                          |ModalBank|  <-- 琴體共鳴（100/250/450 Hz）
                          +---------+
```

**Bloop 的延伸功能**：

- **分數延遲內插（Fractional Delay Interpolation）** — 在所有頻率下都能精確調音
- **塑形激勵（Shaped Excitation）** — 撥弦位置透過 `sin(π·pos/pluck_pos)` 塑造噪音脈衝的振幅包絡，控制泛音結構
- **ModalBank 琴體共鳴** — 平行帶通共振器（100 Hz、250 Hz、450 Hz）模擬木吉他的共鳴腔體。預設：`classical_guitar`（3 模態）和 `dreadnought`（4 模態，額外 900 Hz 亮度）
- **色散全通濾波器（Dispersion Allpass）** — 串聯的一階全通濾波器，使高次泛音相位偏移，模擬鋼弦的非諧性（高泛音略微偏高）
- **6 聲部複音（Polyphony）**，支援聲部竊取（Voice Stealing）
- **可調 KS 混合** — 非對稱的兩點平均（預設 0.55/0.45），比標準的 0.5/0.5 音色略為明亮
- **即時音高彎曲與顫音** — 每個取樣動態調整延遲緩衝區的讀取位置，實現無雜音的滑音與顫音

**主要參數**（皆可透過參數系統編輯）：

| 參數 | 預設值 | 範圍 | 說明 |
|------|--------|------|------|
| `output_gain` | 0.5 | 0.1-1.0 | 輸出音量縮放 |
| `feedback` | 0.9997 | 0.990-0.9999 | 每個取樣的弦能量保持率 |
| `brightness` | 0.5 | 0.0-1.0 | 激勵的頻譜亮度（0=暗沉溫暖，1=明亮） |
| `body_mix` | 1.0 | 0.0-1.0 | 1.0=木吉他琴體、0.0=乾弦聲（電吉他） |
| `pluck_pos` | 0.14 | 0.01-0.99 | 撥弦位置（0.14=1/7 處，明亮；0.5=中點，溫暖空洞） |
| `dispersion_stages` | 0 | 0-16 | 全通濾波器級數（0=尼龍弦，2-4=鋼弦） |
| `dispersion_coeff` | 0.5 | -0.99-0.99 | 全通係數，控制非諧性強度 |
| `body_type` | 0 | 0-1 | 0=古典吉他琴體、1=民謠吉他（Dreadnought） |
| `pitch_bend` | 0.0 | -12 到 +12 | 即時音高偏移（半音） |
| `vibrato_rate` | 0.0 | 0.0-10.0 | 顫音 LFO 頻率（Hz） |
| `vibrato_depth` | 0.0 | 0.0-100.0 | 顫音深度（音分；100 音分 = 1 半音） |

**即時音高調變**：`pitch_bend` 與 `vibrato_rate`/`vibrato_depth` 透過每個取樣改變 KS 延遲緩衝區的有效讀取位置來實現。緩衝區預先預留 2.5 個半音的向下空間，使上下方向的音高變化都能正確運作。分數取樣內插（`read_at_fractional`）確保調變平滑無雜音。顫音 LFO 在 `process()` 中逐步推進，與 `pitch_bend` 相加後作用於所有活躍弦。

典型木吉他（古典）參數設定：
```
@param brightness 0.25            # 較暗、木質感更強的音色
@param feedback  0.9998           # 略長的空弦延音
@param body_mix  1.0              # 完整的木吉他琴體共鳴（預設值）
@param pluck_pos 0.17             # 音孔上方（古典吉他感）
@param dispersion_stages 0        # 尼龍弦（無非諧性）
```

鋼弦吉他預設：
```
@param brightness 0.6             # 較明亮的撥弦
@param pluck_pos 0.14             # 標準撥片位置
@param dispersion_stages 4        # 鋼弦非諧性
@param dispersion_coeff 0.3       # 中等非諧性
@param body_type 1                # 民謠吉他琴體（Dreadnought）
```

- 阻尼係數：0.02-0.08（隨音高縮放 — 越低延音越長）
- 停用條件：sample_count > 4000 且振幅 < 0.00001

---

## 鋼琴（Piano） — 交換波導合成（Commuted Waveguide Synthesis）

**物理基礎**：鋼琴琴槌敲擊每個琴鍵對應的 1-3 根鋼弦。弦的振動透過琴橋傳遞到大型木質響板。鋼弦具有有限的剛性，導致較高的泛音略微偏高（非諧性）。

**演算法**：Smith 與 Van Duyne（1995） — 交換波導合成。

核心洞見：在線性系統中，卷積（Convolution）的順序可以交換。

```
Traditional:  excitation -> string -> soundboard -> output
                                      (expensive)

Commuted:     (excitation * soundboard_IR) -> string -> output
              +---- pre-baked ---------------+   (cheap)
```

昂貴的響板共鳴在觸鍵時被「預先烘焙」到激勵訊號中。這樣每根弦只需要一條延遲線加上簡單的濾波器，使複音演奏變得可行。

### 每根弦的訊號流程

```
noise burst --> hammer LP --> soundboard BPx3 --> delay line
                (velocity     (80/200/500 Hz)        |
                 x brightness)                       | read
                                                     v
                                          dispersion allpass
                                                     |
                                              loss filter (OnePole)
                                                     |
                                              feedback x 0.99985
```

### 多弦齊奏與拍頻

每個鋼琴鍵有 1-3 根弦，微調偏差 +/-1.5 音分（Cent）：

| 音域 | MIDI 範圍 | 弦數 | 微調 |
|------|-----------|------|------|
| 低音（A0-B2） | 21-47 | 1 根纏弦 | 0 音分 |
| 次中音（C3-B3） | 48-59 | 2 根（雙弦） | +/-1.5 音分 |
| 中音（C4-B5） | 60-83 | 3 根（三弦） | -1.5、0、+1.5 音分 |
| 高音（C6-C8） | 84-108 | 3 根（三弦） | -1.5、0、+1.5 音分 |

微小的調音偏差產生特有的慢速拍頻（合唱效果），賦予鋼琴其歌唱般的音質。

### 依音域變化的參數

| 參數 | 低音 | 次中音 | 中音 | 高音 |
|------|------|--------|------|------|
| 色散（全通 a 值） | -0.70 | -0.50 | -0.30 | -0.10 |
| 損耗係數 | 0.005 | 0.012 | 0.020 | 0.045 |
| 琴槌截止頻率（pp-ff） | 500-1500 Hz | 1000-2500 Hz | 1500-3500 Hz | 2000-5000 Hz |
| 激勵持續時間 | 5 ms | 4 ms | 3 ms | 2 ms |
| 響板權重 | 0.35/0.30/0.20/0.55 direct | （同上） | （同上） | （同上） |

- **色散（Dispersion）**：粗厚的低音弦剛性高 -> 非諧性大。纖細的高音弦接近理想 -> 非諧性低。
- **損耗（Loss）**：降低係數以獲得更長的延音；低音弦可延音超過 20 秒。
- **琴槌硬度（Hammer Hardness）**：強奏（高力度）提高截止頻率 -> 更明亮、泛音更豐富的音色。弱奏降低截止頻率 -> 柔和、泛音較少。
- **亮度（Brightness）**：全域亮度控制（0=柔和、1=明亮），以 0.5x 至 1.5x 縮放琴槌截止頻率，獨立於力度影響音色。

**可編輯參數**：

| 參數 | 預設值 | 範圍 | 說明 |
|------|--------|------|------|
| `output_gain` | 1.0 | 0.1-1.5 | 輸出音量縮放 |
| `brightness` | 0.5 | 0.0-1.0 | 琴槌截止頻率乘數（0=柔和、1=明亮） |
| `hammer_hardness` | 0.5 | 0.0-1.0 | 琴槌氈硬度（軟=圓潤起音、硬=尖銳瞬態） |
| `soundboard_mix` | 0.15 | 0.0-1.0 | 響板共鳴持續耦合（琴橋振動傳遞） |

典型設定：
```
# 溫暖柔和（Steinway 風格）
@param brightness 0.3
@param hammer_hardness 0.4
@param soundboard_mix 0.2

# 明亮華麗（Yamaha 風格）
@param brightness 0.8
@param hammer_hardness 0.7
@param soundboard_mix 0.1
```

- 弦歸一化：`/ sqrt(count)` 比線性除法保留更多能量
- 每取樣回授：0.99985（弦能量保持率）
- 停用條件：sample_count > 8000 且振幅 < 0.000005

### 制音器與延音

- `note_off` -> 制音器落下 -> 損耗係數跳至 0.7 -> 快速衰減
- 延音踏板 -> `note_off` 被延遲 -> 弦自由振動

### 複音

16 聲部，支援聲部竊取（最早的聲部優先回收）。

---

## PhysPiano — 全物理模型鋼琴

**物理基礎**：平台鋼琴的琴槌敲擊每鍵 1–3 根齊音鋼弦，弦振動傳至琴橋，再驅動木製響板向外輻射聲音。最高 60 個琴鍵配有延音踏板，踩下時制音器抬起使弦自由振盪；柔音踏板（una corda）則使琴槌偏移，敲擊較少的弦。

**演算法**：多層物理模型（bloop-phys `phys-piano` crate）。

### 訊號鏈

```
MIDI 力度
      |
      v
 琴槌 ODE（Hertz 接觸，Velocity Verlet 積分）
      | 力（注入前置強調 +10dB 高架 @ 2×f0）
      v
 CoupledStrings — 1/2/3 根齊音弦
  ├─ StiffString × N（DWGS + Thiran 全通色散 + 分數延遲）
  └─ 橋接散射矩陣（Weinreich 1977）
      | bridge_sum
      v
 SympatheticStrings（12 個音名共振體，KS 風格）
  └─ 延音踏板踩下時啟動
      | 橋接 + 共振輸出
      v
 ModalSoundboard（12 個模態，偶極修正增益，頻率相依 Q 值）
      |
      v
 ActionNoise（琴槌點擊聲：Salamander rel*.flac 或 LCG 備選）
      |
      v
 Presence EQ（+5dB 峰值 @ 3kHz，Q=1.0）
      |
      v
 Tanh 限幅器（0.25×/4× — 4× 餘量，在振幅 1.0 時 THD < 0.4%）
```

### 琴槌模型

Hertz 接觸 ODE，以 Velocity Verlet 積分：

```
F_contact = K × max(0, y_hammer − y_string)^p   (p ≈ 2.5–3.0)
```

接觸時間約 4ms，產生帶限力脈衝。**注入前置強調** 高架濾波器（+10dB @ 2×f₀）補償此頻寬限制——僅在起音瞬態期間（約 4ms 槌弦接觸時）提升高次諧波，琴槌離弦後力為零，濾波器不影響延音衰減。此做法有物理依據，模擬真實琴槌氈料的非均勻剛性頻率響應。

### 耦合齊音弦

| 音域 | MIDI | 弦數 | 微調 |
|------|------|------|------|
| 低音（A0–B2） | 21–47 | 1 根纏弦 | 無 |
| 次中音（C3–B3） | 48–59 | 2 根 | ±0.5 音分 |
| 中音/高音（C4–C8） | 60–108 | 3 根 | –1/0/+1 音分 |

雙衰減包絡（Weinreich 1977）：同相位弦強力驅動琴橋 → 快速初始衰減；弦相位漸漸偏離 → 緩慢餘音。

### 響板

12 個模態共振體。低頻模態使用偶極輻射修正（增益 ∝ (f/190)²）；高頻模態 Q 值遞減以獲得較快的自然衰減：

| 頻率 | Q 值 | 說明 |
|------|------|------|
| 65–130 Hz | 7–8 | 偶極修正增益 |
| 190–330 Hz | 4–6 | 峰值輻射頻帶 |
| 480–1800 Hz | 1.5–3.5 | 高頻快速衰減模態 |

### 弦共振（Sympathetic Strings）

12 個 KS 風格共振體，調諧至 12 個音名（C4 八度，261–494 Hz）。延音踏板踩下時，橋接訊號弱耦合激勵所有共振體；其合計輸出在響板前回饋至橋接，產生平台鋼琴踩下踏板的特有共鳴暈光。

**DSL 用法**：

```bloop
track piano phys_piano {
  @param gain 1.0
  @param sustain_pedal 1.0
  @param una_corda 0.0

  C4:q E4:q G4:q C5:h |
}
```

**可編輯參數**：

| 參數 | 預設值 | 範圍 | 說明 |
|------|--------|------|------|
| `gain` | 1.0 | 0.1–5.0 | 輸出增益倍數 |
| `sustain_pedal` | 0.0 | 0 或 1 | 延音踏板（抬起所有制音器） |
| `una_corda` | 0.0 | 0 或 1 | 柔音踏板（減少一根齊音弦，氈料更軟） |

**複音**：最多 88 個同時聲部（每 MIDI 鍵一個）。

---

## SalamanderPiano — 多重採樣平台鋼琴

**物理基礎**：來自 Steinway B 平台鋼琴的錄音採樣（Salamander Grand Piano V3，641 個 FLAC 檔）。此樂器使用採樣播放搭配音高偏移與力度插值，非物理建模。

**演算法**：採樣播放 + 諧波弦共振。

### 樣本庫結構

| 類別 | 檔案模式 | 數量 | 用途 |
|------|---------|------|------|
| 主採樣 | `A0v1.flac`–`C8v16.flac` | ~480 | 30 音 × 16 力度層 |
| 共鳴層（強） | `harmLA0.flac`–`harmLF#7.flac` | 28 | 弦共鳴（力度≥45） |
| 琴槌放開聲 | `rel1.flac`–`rel88.flac` | 88 | 每 MIDI 鍵的點擊噪聲 |
| 踏板聲 | `pedalD1/D2/U1/U2.flac` | 4 | 踏板踩下/放開機械聲 |

### 訊號鏈

```
MIDI 音符 + 力度
      |
      v
最近採樣音（30 個音，3 半音網格）
力度層選擇（16 層，0–127）
      |
      v
以播放速率偏移音高（48→44.1kHz + 半音偏移）
      |  + 延音踏板踩下 →
      v       harmL 共鳴聲部（–20dB）
輸出
```

**採樣對應**：30 個採樣音位於 A0、C1、D#1、F#1、A1、…、C8（3 半音間距）。未採樣的音符由最近鄰音偏移音高播放。音高偏移與 48kHz→44.1kHz 重採樣合併為單一播放速率：

```
rate = (48000 / 44100) × 2^((目標 − 最近) / 12)
```

### 力度層

16 層，邊界值為 [26, 34, 36, 43, 46, 51, 55, 62, 67, 73, 81, 87, 95, 103, 112, 127]。選取最接近的層（不做交叉淡入混合）。

**DSL 用法**：

```bloop
track piano salamander_piano {
  @param gain 1.0
  @param sustain_pedal 1.0

  C4:q E4:q G4:q C5:h |
}
```

**可編輯參數**：

| 參數 | 預設值 | 範圍 | 說明 |
|------|--------|------|------|
| `gain` | 1.0 | 0.1–5.0 | 輸出增益倍數 |
| `sustain_pedal` | 0.0 | 0 或 1 | 延音踏板（觸發 harmL 弦共鳴聲部） |

**複音**：最多 16 個同時聲部。需要 Salamander 樣本庫位於 `bloop-phys/sample_piano/SalamanderGrandPiano/Samples/`。

---

## 弓弦（Bowed String） — 數位波導模型

**物理基礎**：弓拉過弦時，透過「黏滑」（Stick-Slip）機制維持振動。當弓黏住弦時，兩者一起移動；當恢復力超過摩擦力時，弦滑脫並彈回。這種交替（亥姆霍茲運動，Helmholtz Motion）在弓與弦接觸期間持續維持音調。

**演算法**：Smith（1986）數位波導弓弦模型。

```
         bow velocity
              |
              v
         +--------+
    +-->|Friction|<---+
    |    | curve  |    |
    |    +---+----+    |
    |        | force   |
    |        v         |
  upper   inject    lower
  delay   into      delay
  line    both      line
  (nut)   lines    (bridge) --> body resonance --> output
    |                  |
    +-- reflect <------+
```

### 非線性摩擦模型（Friedlander 近似）

```
dv = bow_velocity - string_velocity
friction(dv) = bow_force * dv * exp(-a * dv^2)
```

其中 `a` 約為 50，控制摩擦曲線的形狀。`x * exp(-a*x^2)` 的峰值出現在 `x = 1/sqrt(2a)` — 這是滑動發生前的最大靜摩擦力。

### 小提琴琴體共鳴

3 個帶通濾波器模擬主要共振峰：

| 頻率 | Q 值 | 增益 | 物理來源 |
|------|------|------|----------|
| 280 Hz | 3.0 | 0.35 | 空氣共鳴（f 孔） |
| 580 Hz | 2.5 | 0.35 | 琴板模態 |
| 1000 Hz | 2.0 | 0.20 | 琴橋共鳴 |

### 合奏

8 聲部複音，搭配合唱效果（Chorus，頻率 0.8 Hz，深度 2 ms）與混響（Reverb，衰減 2.0 秒），呈現豐潤的弦樂組音色。

---

## 電吉他（Electric Guitar）— RLC 拾音器 + 真空管擴大機模型

> DSL 名稱：`electric_guitar`、`eguitar`、`distortion_guitar`

**物理基礎**：電吉他的實心琴體幾乎不產生聲學共振。磁性拾音器透過電磁感應將弦振動速度（dΦ/dt）轉換為電氣訊號。線圈電感 L、導線電容 C 和電阻 R 構成 RLC 共振電路，產生定義拾音器音色特徵的共振峰值。

**演算法**：AcousticGuitar 核心（body_mix=0）→ PickupModel（RLC 共振 + 速度感測）→ MultiStageDistortion（3 級非對稱真空管模型）→ ToneStack（被動式 Bass/Mid/Treble）→ CabinetModel → 立體聲 Delay + Reverb。

```
Guitar Strings (KS, body_mix=0)
         |
   +-----v------+
   | PickupModel |  RLC 共振峰 + 速度感測高通
   | (SingleCoil |  SingleCoil: 4.5kHz, Humbucker: 3.2kHz, P90: 3.8kHz
   |  / HB / P90)|
   +-----+------+
         |
   +-----v---------+
   | MultiStage     |  3 級非對稱真空管失真
   | Distortion     |  正偏壓 + 每級軟截波
   +-----+----------+
         |
   +-----v------+
   | ToneStack   |  Bass / Mid / Treble（Fender 風格被動式 EQ）
   +-----+------+
         |
   +-----v------+
   | CabinetModel|  LP @ 4.5kHz + 臨場感峰值 2.5kHz
   +-----+------+
         |
   +-----v------+     +--------+
   |   Delay    |---->| Reverb | --> output（立體聲）
   +------------+     +--------+
```

### PickupModel RLC

物理建模磁性拾音器，包含兩個組件：
1. **速度感測傾斜**：拾音器感測 dΦ/dt（弦速度），不是位移 → +6dB/oct 上升斜率（一階高通）
2. **RLC 共振峰值**：線圈電感 + 導線電容構成共振電路，`f_res = 1/(2π√(LC))`

| 拾音器類型 | L (H) | R (Ω) | C (pF) | f_res | Q | 特色 |
|-----------|-------|--------|--------|-------|---|------|
| SingleCoil（單線圈） | 2.5 | 6000 | 500 | ~4.5 kHz | ~2.2 | 明亮、玻璃般 |
| Humbucker（雙線圈） | 5.0 | 10000 | 500 | ~3.2 kHz | ~1.6 | 溫暖、厚實 |
| P90 | 3.5 | 8000 | 500 | ~3.8 kHz | ~1.7 | 中頻咬合感 |

### 擴大機預設

| 預設 | 值 | Drive | 特色 |
|------|-----|-------|------|
| Clean（清音） | 0 | 1.5 | 透明，無失真 |
| Crunch（碎音） | 1 | 5.0 | 失真邊緣，觸感敏感 |
| Overdrive（過載） | 2 | 10.0 | 持續失真，歌唱般的主奏 |
| HighGain（高增益） | 3 | 16.0 | 重度飽和，金屬/搖滾 |

**可編輯參數**（繼承全部 12 個 AcousticGuitar 參數，加上）：

| 參數 | 預設值 | 範圍 | 說明 |
|------|--------|------|------|
| `amp_preset` | 1（Crunch） | 0-3 | 擴大機預設（0=Clean, 1=Crunch, 2=Overdrive, 3=HighGain） |
| `drive` | 5.0 | 1.0-20.0 | 前級增益 / 失真量 |
| `bass` | 0.5 | 0.0-1.0 | ToneStack 低頻 EQ |
| `mid` | 0.5 | 0.0-1.0 | ToneStack 中頻 EQ |
| `treble` | 0.5 | 0.0-1.0 | ToneStack 高頻 EQ |
| `delay_time` | 0.35 | 0.05-1.0 s | 後級延遲時間 |
| `delay_feedback` | 0.25 | 0.0-0.9 | 延遲回授 |
| `reverb_decay` | 1.2 | 0.1-5.0 s | 混響衰減時間 |
| `reverb_mix` | 0.15 | 0.0-1.0 | 混響乾/濕比 |

典型設定：
```
# 清音爵士
@param amp_preset 0
@param drive 1.5
@param treble 0.4
@param reverb_mix 0.3

# 碎音藍調
@param amp_preset 1
@param drive 6.0
@param bass 0.6
@param mid 0.7

# 高增益金屬
@param amp_preset 3
@param drive 16.0
@param bass 0.7
@param mid 0.4
@param treble 0.6
```

---

## 貝斯吉他（Bass Guitar）— 4 弦物理模型

> DSL 名稱：`bass_guitar`、`bass_gtr`

**物理基礎**：貝斯吉他使用更粗、更長的弦，調音比標準吉他低一個八度（E1-G3 音域）。較長的延遲線產生 41 Hz（E1）至 196 Hz（G3）的基頻。貝斯弦由於質量和剛性大，具有顯著的非諧性。

**演算法**：Karplus-Strong + 風格相關激勵 + DispersionAllpass 非諧性 + OnePole 頻率相關阻尼 + ModalBank 低頻琴體共鳴。

### 撥弦風格

| 風格 | 值 | 阻尼 | 激勵 | 特色 |
|------|-----|------|------|------|
| Finger（手指） | 0 | 0.04 | 圓潤、較長起音 | 溫暖、渾厚（Motown 風格） |
| Pick（撥片） | 1 | 0.025 | 尖銳瞬態、明亮 | 具攻擊性、清晰（龐克/搖滾） |
| Slap（拍弦） | 2 | 0.08 | 極短、打擊感 | 放克、啪嗒聲（slap bass） |
| Pop（勾弦） | 3 | 0.06 | 短促明亮的彈響 | 明亮、弦釋放感 |

**可編輯參數**（8 個）：

| 參數 | 預設值 | 範圍 | 說明 |
|------|--------|------|------|
| `output_gain` | 0.6 | 0.1-1.0 | 輸出音量 |
| `feedback` | 0.99985 | 0.990-0.9999 | 弦延音 |
| `brightness` | 0.4 | 0.0-1.0 | 激勵頻譜亮度 |
| `body_mix` | 0.8 | 0.0-1.0 | 琴體共鳴混合 |
| `style` | 0（Finger） | 0-3 | 撥弦風格（0=手指, 1=撥片, 2=拍弦, 3=勾弦） |
| `pitch_bend` | 0.0 | -12 到 +12 st | 即時音高偏移（半音） |
| `vibrato_rate` | 0.0 | 0.0-10.0 Hz | 顫音 LFO 頻率 |
| `vibrato_depth` | 0.0 | 0.0-100.0 ct | 顫音深度（音分） |

4 聲部複音（每弦一個）。

典型設定：
```
# 手指貝斯（預設溫暖音色）
@param style 0
@param brightness 0.3
@param body_mix 0.9

# 拍弦貝斯（放克、打擊感）
@param style 2
@param brightness 0.6
@param body_mix 0.7

# 撥片貝斯（攻擊性搖滾）
@param style 1
@param brightness 0.5
@param feedback 0.9997
```
