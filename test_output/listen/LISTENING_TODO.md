# Bloop 聽測清單

所有需要試聽的 WAV 都在這個資料夾 (`test_output/listen/`)。

---

## 最新：吉他音色改進 v2

改了三個地方：LP 濾波激發信號、damping 跟 brightness 連動、ModalBank 擴充到 12 modes。

| 檔案 | 說明 |
|------|------|
| `fingerstyle_v2.wav` | 改良後 fingerstyle（brightness=0.4） |
| `fingerstyle_test.wav` | 改良前（對照組） |
| `guitar_ab_v2.wav` | A/B 比較：前半古典、後半鋼弦 |

**怎麼聽：**
1. 先聽 `fingerstyle_test.wav`（舊版），再聽 `fingerstyle_v2.wav`（新版）
2. v2 應該明顯比較暗、比較溫暖（spectral centroid 從 2872→954 Hz）
3. `guitar_ab_v2.wav`：古典（body_type=0）應該比鋼弦（body_type=1）更暗更圓潤

**判斷標準：**
| 結果 | 下一步 |
|------|--------|
| 溫暖但仍有吉他感 | 微調 brightness / body_mix |
| 太悶、沒有生氣 | 提高 brightness（0.4→0.5+）或減少 damping |
| 跟之前差不多 | 檢查 param 有沒有生效 |

---

## Phase 7: Bass Guitar

**檔案：** `bass_guitar_test.wav`（源：`bass_guitar_test.bloop`）

**測試結構（每種風格 2 小節）：**
1. Finger (style=0) — 圓潤溫暖的指彈
2. Pick (style=1) — 較亮較硬
3. Slap (style=2) — 拍弦，高能量短脈衝

**怎麼聽：**
- 三種風格應該有明顯差異
- E1 (41Hz) 應該有低頻能量，不要太薄
- 衰減自然（bass 弦比吉他弦衰減更慢）

---

## Phase 6: Amp/Cabinet 建模

**檔案：** `eguitar_test.wav`（源：`eguitar_test.bloop`）

**測試結構：**
1. Clean (amp_preset=0) — 1-stage, Fender cab
2. Crunch (amp_preset=1) — 2-stage, Marshall cab
3. Overdrive (amp_preset=2) — 2-stage higher gain
4. High Gain (amp_preset=3) — 3-stage

**怎麼聽：** 四種音色應明顯不同，Clean 乾淨 → High Gain 厚重飽和。

---

## Phase 5a: StringCoupler 弦共振

**檔案：** `sympathetic_test.wav`（源：`sympathetic_test.bloop`）

- 前 4 小節：sympathetic_mix=0.2（有弦共振）
- 後 4 小節：sympathetic_mix=0.0（無弦共振）
- A/B 對比注意音符衰減時有沒有「餘韻」

---

## Phase 4a: SynthPad

**檔案：** `pad_test.wav`（源：`pad_test.bloop`）

---

## Phase 3.5: Stereo Pipeline

**檔案：** `stereo_test.wav`（源：`stereo_test.bloop`）

---

## 綜合 Demo

| 檔案 | 說明 |
|------|------|
| `pad_guitar_ensemble.wav` | Pad + 吉他合奏（stereo） |

---

## bloop-phys 鋼琴（獨立子專案）

檔案在 `bloop-phys/test_output/`，不在此資料夾。
詳見 bloop-phys 的文件。
