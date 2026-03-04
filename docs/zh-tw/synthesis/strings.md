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
| `output_gain` | 0.40 | 0.1-1.0 | 輸出音量縮放 |
| `brightness` | 0.5 | 0.0-1.0 | 琴槌截止頻率乘數 |

- 弦歸一化：`/ sqrt(count)` 比線性除法保留更多能量
- 每取樣回授：0.99985（弦能量保持率）
- 停用條件：sample_count > 8000 且振幅 < 0.000005

### 制音器與延音

- `note_off` -> 制音器落下 -> 損耗係數跳至 0.7 -> 快速衰減
- 延音踏板 -> `note_off` 被延遲 -> 弦自由振動

### 複音

16 聲部，支援聲部竊取（最早的聲部優先回收）。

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
