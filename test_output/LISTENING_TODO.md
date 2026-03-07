# bloop-phys Phase B 聽測清單 — 2026-03-09 (Mon) 10:00

## 目標

聽 Phase B 物理建模鋼琴的 6 個 WAV，判斷：
1. 琴槌 ODE 有沒有產生力度相依的音色變化
2. 弦共振的衰減自不自然
3. 整體聽起來像不像鋼琴（vs 電子琴）

## WAV 檔案位置

```
bloop-phys/test_output/
├── phys_C4_pp.wav    # C4 pp (velocity 20) — 應該暗、柔
├── phys_C4_mf.wav    # C4 mf (velocity 80) — 中等
├── phys_C4_ff.wav    # C4 ff (velocity 120) — 應該亮、硬
├── phys_A0_mf.wav    # A0 mf — 最低音，長衰減
├── phys_A4_mf.wav    # A4 mf — 440Hz 標準音
└── phys_C7_mf.wav    # C7 mf — 高音區，短衰減
```

## 怎麼聽

### 1. 力度對比（最重要）
```bash
# 依序播放 pp → mf → ff
play bloop-phys/test_output/phys_C4_pp.wav
play bloop-phys/test_output/phys_C4_mf.wav
play bloop-phys/test_output/phys_C4_ff.wav
```
- pp 應該比較暗、悶（高頻少）
- ff 應該比較亮、尖（高頻多）
- 如果三個聽起來一樣只是音量不同 → 琴槌模型沒生效，需要調

### 2. 音域對比
```bash
play bloop-phys/test_output/phys_A0_mf.wav   # 低音
play bloop-phys/test_output/phys_A4_mf.wav   # 中音
play bloop-phys/test_output/phys_C7_mf.wav   # 高音
```
- A0：應該有低沉共鳴，衰減慢（好幾秒）
- A4：標準音高，衰減適中
- C7：高音清脆，衰減快（1-2 秒就消）
- 注意有沒有金屬感或不自然的泛音

### 3. 整體質感
- 聽起來像鋼琴嗎？還是像電子琴/合成器？
- 有沒有聽到「先大後小」的雙重衰減？（耦合弦效果）
- 音高對不對？（A4 應該是 440Hz）

## 判斷標準

| 結果 | 下一步 |
|------|--------|
| 音色差異明顯、衰減自然 | → Phase C 響板 + 調參 |
| 音色差異有但不夠 | → 調琴槌參數（K, p, m_H） |
| 聽起來像噪音/金屬 | → 檢查弦模型 delay 長度 + loss filter |
| 完全不像鋼琴 | → 重新檢視 DWGS 架構 |

## 備註

- 這是純弦振動 + 琴槌，**還沒有響板**（Phase C）
- 沒有響板所以會比較乾、缺少木頭的溫暖感，這是預期中的
- 重點是判斷「弦 + 琴槌」的基礎音色能不能用

---

## Phase 6: Amp/Cabinet 建模聽測

**檔案：** `test_output/eguitar_test.wav`

**測試結構（依序播放）：**
1. Clean (amp_preset=0) — 1-stage, Fender 1x12 cab
2. Crunch (amp_preset=1) — 2-stage, Marshall 4x12 cab
3. Overdrive (amp_preset=2) — 2-stage higher gain, Marshall 4x12
4. High Gain (amp_preset=3) — 3-stage, Marshall 4x12

**怎麼聽：**
1. 四種音色應該明顯不同：Clean 乾淨明亮，High Gain 厚重飽和
2. Cabinet 差異：Fender 應該溫暖圓潤，Marshall 應該緊實有 presence
3. Multi-stage 差異：更多 stage = 更多壓縮 + 泛音

**判斷標準：**
| 結果 | 下一步 |
|------|--------|
| 四種音色區別明顯 | 提交，進入 Phase 7 |
| 差異太小 | 調 drive 分配或 cabinet 參數 |
| 有 fizz/噪音 | 檢查 interstage coupling 或 cabinet LP |

---

## Phase 5a: StringCoupler 弦共振聽測

**檔案：** `test_output/sympathetic_test.wav`

**測試結構：**
- 前 4 小節：sympathetic_mix=0.2（有弦共振）
- 後 4 小節：sympathetic_mix=0.0（無弦共振）
- 音符：A2, D3, E2 — 都對應吉他開弦頻率，應激發共振

**怎麼聽：**
1. A/B 對比前後 4 小節，注意音符衰減時有沒有「餘韻」
2. 弦共振 ON 時，音符結束後應該還有微弱的開弦共鳴
3. 不應該有明顯的噪音或 feedback 堆疊

**判斷標準：**
| 結果 | 下一步 |
|------|--------|
| 聽得出差異，共鳴自然 | 提交，進入 Phase 6 |
| 差異太小 | 調高 coupling (0.003 -> 0.005+) 或 mix |
| 有噪音/feedback | 降低 RESONATOR_FEEDBACK 或 coupling |

---

## 之前的測試（Bloop 主線）

以下是之前 Stereo / SynthPad 的測試，留著備查。

### Stereo Pipeline
```bash
./target/release/bloop export test_output/stereo_test.bloop -o test_output/stereo_test.wav
./target/release/bloop export test_output/pan_left_only.bloop -o test_output/pan_left_only.wav
./target/release/bloop demo
```

### SynthPad
```bash
./target/release/bloop export test_output/pad_test.bloop -o test_output/pad_test.wav
./target/release/bloop play pad C4
```
