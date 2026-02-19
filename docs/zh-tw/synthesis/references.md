<!-- 翻譯自 ../../synthesis/references.md -->

# 參考文獻

## Bloop 實作的學術分析

### 實作良好的部分

- **Karplus-Strong 吉他**：經典演算法，搭配分數延遲（Fractional Delay）與琴體共振。與 Valimaki et al. (2006) 的方法以及原始的 Karplus & Strong (1983) 論文一致。我們的整形激勵（撥弦點位置在 1/7 處）遵循 Jaffe & Smith (1983) 的方法。

- **交換式鋼琴合成（Commuted Piano）**：忠實遵循 Smith & Van Duyne (1995)。關鍵的取捨（將響板脈衝響應融入激勵訊號中）已正確實作。我們根據音域調整的色散（Dispersion）遵循 Bank & Valimaki (2003)。

- **Schroeder 混響（Reverb）**：4 梳形濾波器加 2 全通濾波器的拓撲結構為 Schroeder (1962) 的原始設計。我們加入了 Moorer (1979) 所提出的逐梳形濾波器阻尼濾波器。

### 已知限制與未來改進

- **弦激勵**：我們的噪音脈衝激勵比 Chaigne & Askenfelt (1994) 的物理琴槌—琴弦交互作用模型更為簡化。適當的毛氈琴槌模型將改善鋼琴起音的真實感。

- **弓弦樂器**：我們使用 Friedlander (1953) 的摩擦近似法，而非 McIntyre, Schumacher & Woodhouse (1983) 更精確的雙曲線模型。MSW 模型能在不同接觸點更好地捕捉弓弦起奏時的「咬合感」。

- **失真（Distortion）**：我們的 `tanh` 波形整形是無記憶非線性處理。真實的真空管擴大機呈現非對稱削波，並具有與偏壓相關的偶次諧波（Yeh et al., 2008）。加入非對稱軟削波和簡單的音色調節電路將顯著提升真實感。

- **區塊處理（Block Processing）**：已透過 `process_block()` 實作，BLOCK_SIZE=64。預設實作仍然逐樣本呼叫 `process()`；樂器可覆寫此方法以使用 SIMD 最佳化路徑。遵循 Pirkle (2019) 的建議。

- **雨聲模型**：我們的泊松過程（Poisson Process）遵循 Ntalampiras (2014) 的環境聲音合成方法。加入依表面材質變化的撞擊頻譜（例如瀝青、樹葉、水面），參照 Van den Doel et al. (2001)，將可提升真實感。

---

## 參考書目

### 基礎演算法

1. Karplus, K. & Strong, A. (1983). "Digital Synthesis of Plucked-String
   and Drum Timbres." *Computer Music Journal*, 7(2), 43-55.

2. Jaffe, D. & Smith, J.O. (1983). "Extensions of the Karplus-Strong
   Plucked String Algorithm." *Computer Music Journal*, 7(2), 56-69.

3. Smith, J.O. (1986). "Efficient Simulation of the Reed-Bore and
   Bow-String Mechanisms." *Proc. International Computer Music
   Conference*, pp. 275-280.

4. Smith, J.O. (1992). "Physical Modeling Using Digital Waveguides."
   *Computer Music Journal*, 16(4), 74-91.

5. Smith, J.O. & Van Duyne, S.A. (1995). "Commuted Piano Synthesis."
   *Proc. International Computer Music Conference*, pp. 335-342.

### 物理聲學

6. Minnaert, M. (1933). "On musical air-bubbles and the sounds of running
   water." *Philosophical Magazine*, 16(104), 235-248.

7. Friedlander, F.G. (1953). "On the oscillations of a bowed string."
   *Mathematical Proceedings of the Cambridge Philosophical Society*,
   49(3), 516-530.

8. Kolmogorov, A.N. (1941). "The Local Structure of Turbulence in
   Incompressible Viscous Fluid for Very Large Reynolds Numbers."
   *Doklady Akademii Nauk SSSR*, 30(4), 301-305.

9. Fletcher, N.H. & Rossing, T.D. (1998). *The Physics of Musical
   Instruments.* 2nd ed. Springer.

### 效果器與訊號處理

10. Schroeder, M.R. (1962). "Natural Sounding Artificial Reverberation."
    *Journal of the Audio Engineering Society*, 10(3), 219-223.

11. Moorer, J.A. (1979). "About This Reverberation Business."
    *Computer Music Journal*, 3(2), 13-28.

12. Yeh, D.T., Abel, J.S. & Smith, J.O. (2008). "Simulation of the
    Diode Limiter in Guitar Distortion Circuits by Numerical Solution
    of Ordinary Differential Equations." *Proc. DAFx*, pp. 197-204.

### 進階弦模型

13. McIntyre, M.E., Schumacher, R.T. & Woodhouse, J. (1983). "On the
    oscillations of musical instruments." *Journal of the Acoustical
    Society of America*, 74(5), 1325-1345.

14. Chaigne, A. & Askenfelt, A. (1994). "Numerical Simulations of Piano
    Strings." *Journal of the Acoustical Society of America*, 95(2),
    1112-1118.

15. Bank, B. & Valimaki, V. (2003). "Robust Loss Filter Design for
    Digital Waveguide Synthesis of String Tones." *IEEE Signal Processing
    Letters*, 10(1), 18-20.

### 撥弦合成

16. Valimaki, V. et al. (2006). "Physical Modeling of Plucked String
    Instruments with Application to Real-Time Sound Synthesis."
    *Journal of the Audio Engineering Society*, 54(6), 477-497.

### 環境聲音合成

17. Van den Doel, K., Kry, P.G. & Bhatt, D. (2001). "FoleyAutomatic:
    Physically-Based Sound Effects for Interactive Simulation and
    Animation." *Proc. ACM SIGGRAPH*, pp. 537-544.

18. Ntalampiras, S. (2014). "Universal Background Model for Environmental
    Sound Classification." *Proc. IEEE ICASSP*, pp. 6324-6328.

### 教科書

19. Cook, P.R. (2002). *Real Sound Synthesis for Interactive Applications.*
    A K Peters/CRC Press.

20. Pirkle, W.C. (2019). *Designing Audio Effect Plugins in C++.*
    2nd ed. Focal Press.

21. Smith, J.O. (2010). *Physical Audio Signal Processing.* W3K
    Publishing. Online: https://ccrma.stanford.edu/~jos/pasp/
