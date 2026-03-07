# 視聽測試清單 — 2026-03-09 (Mon) 10:00

## Phase 3.5 Stereo Pipeline 驗收

### 1. Stereo 分離測試
```bash
./target/release/bloop export test_output/stereo_test.bloop -o test_output/stereo_test.wav
```
- 戴耳機聽
- 吉他應該在左邊、鋼琴在右邊、鼓在中間
- 確認 L/R 分離清晰

### 2. 極端 Pan 測試
```bash
./target/release/bloop export test_output/pan_left_only.bloop -o test_output/pan_left_only.wav
```
- 應該只有左耳有聲音，右耳完全靜音

### 3. Demo 整體聽感
```bash
./target/release/bloop demo
```
- 跟之前 mono 版比較，stereo 有沒有讓空間感變好
- 注意有沒有奇怪的相位問題或失真

### 4. 各樂器快速檢查（確認 stereo 沒搞壞音色）
```bash
./target/release/bloop play piano C4
./target/release/bloop play guitar C4
./target/release/bloop play eguitar C4
./target/release/bloop play synth C4
./target/release/bloop play drums
```
- 這些還是 mono 輸出（instrument test 模式）
- 確認音色跟之前一樣，沒有 regression

### 5.（選做）自己寫一個多 track + @pan 的 .bloop
```bloop
@tempo 100
track left guitar {
    @pan -0.7
    @volume 0.6
    C4:q E4:q G4:q C5:h
}
track right piano {
    @pan 0.7
    @volume 0.6
    E4:q G4:q B4:q E5:h
}
track center pad {
    @pan 0.0
    @volume 0.4
    Cmaj:w Gmaj:w
}
```

---

### 6. SynthPad 新樂器測試（Phase 4）
```bash
./target/release/bloop export test_output/pad_test.bloop -o test_output/pad_test.wav
# 用耳機聽 pad_test.wav
```
- 確認 filter sweep 效果（聲音從暗到亮慢慢展開）
- 確認 unison 的厚度（跟之前 SynthLead::pad() 比較）
- 確認 stereo width（戴耳機應該有寬度感）
- 確認 sub-oscillator 低頻（有沒有底部厚度）

```bash
./target/release/bloop play pad C4
# 單音測試（mono 模式，instrument test）
```

### 7. SynthPad @param 調參測試
```bloop
@tempo 80
track bright pad {
    @param filter_cutoff 2000
    @param filter_env_amount 5000
    @param filt_a 0.3
    @param stereo_width 1.0
    @param unison_voices 7
    Cmaj:w Gmaj:w
}
track dark pad {
    @param filter_cutoff 300
    @param filter_env_amount 500
    @param sub_level 0.5
    @param stereo_width 0.3
    Am:w Fmaj:w
}
```

---

## 通過後
- 微調 SynthPad 參數（如果需要）
- 繼續 Phase 5+
