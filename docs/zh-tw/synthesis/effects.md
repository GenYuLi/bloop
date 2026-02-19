<!-- 翻譯自 ../../synthesis/effects.md -->

# 效果器鏈（Effects Chain）

所有新樂器都包含一個可選的內建效果器鏈：失真（Distortion）-> 合唱（Chorus）-> 延遲（Delay）-> 混響（Reverb）。

## 失真（波形整形）

透過雙曲正切函數進行軟削波（Soft Clipping）：

```
output = tanh(input * drive)
```

`drive=1` 為乾淨音色；`drive=20` 為重度失真。失真後的單極點濾波器（One-pole Filter）可控制亮度（音色）。`tanh` 函數將訊號平滑地限制在 +/-1 之間，產生偶次與奇次諧波。

## 合唱（調變延遲）

一條短延遲線（Delay Line，約 7 ms），其讀取位置由正弦低頻振盪器（LFO）進行調變：

```
read_pos = base_delay + depth * sin(2*pi * rate * t)
```

變化的延遲時間會產生一個失諧的副本，與乾訊號混合後產生加厚的合唱效果。典型設定：速率 0.5-3 Hz，深度 1-5 ms。

## 延遲（回授迴音）

簡單的回授延遲線：

```
delayed = delay_line.read()
delay_line.write(input + feedback * delayed)
output = dry + wet * delayed
```

回授值（Feedback）小於 1.0 可確保迴音衰減；較高的值會產生更長的迴音尾。典型設定：200-500 ms，回授值 0.2-0.5。

## 混響（Schroeder 架構）

經典的 Schroeder 混響架構：4 個並聯梳形濾波器（Comb Filter）饋入 2 個串聯全通濾波器（Allpass Filter）。

```
input --+---> Comb 1 (1116) ---+
        +---> Comb 2 (1188) ---+
        +---> Comb 3 (1277) ---+---> sum ---> Allpass 1 (225) ---> Allpass 2 (556) ---> output
        +---> Comb 4 (1356) ---+
```

- **梳形濾波器**：產生迴音密度。使用質數長度的延遲可避免金屬般的音染。每個梳形濾波器都包含一個單極點阻尼濾波器。
- **全通濾波器**：增加擴散效果（將瞬態模糊化），同時不改變頻譜平衡。
- 回授值由衰減時間推導而得：`fb = exp(-3 * delay_time / decay)`
