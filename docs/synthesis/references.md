# References

## Academic Analysis of Bloop's Implementation

### What we implement well

- **Karplus-Strong guitar**: Classic algorithm with fractional delay and
  body resonance. Matches the approach of Valimaki et al. (2006) and the
  original Karplus & Strong (1983). Our shaped excitation (pluck-point
  position at 1/7) follows Jaffe & Smith (1983).

- **Commuted piano**: Faithfully follows Smith & Van Duyne (1995). The key
  trade-off (baking soundboard IR into excitation) is correctly implemented.
  Our register-dependent dispersion follows Bank & Valimaki (2003).

- **Schroeder reverb**: The 4-comb + 2-allpass topology is the original
  Schroeder (1962) design. We add per-comb damping filters as proposed
  by Moorer (1979).

### Known limitations and future improvements

- **String excitation**: Our noise-burst excitation is simpler than the
  physical hammer-string interaction model of Chaigne & Askenfelt (1994).
  A proper felt-hammer model would improve piano attack realism.

- **Bowed string**: We use the Friedlander (1953) friction approximation
  rather than the more accurate hyperbolic model of McIntyre, Schumacher
  & Woodhouse (1983). The MSW model better captures the "bite" of
  bow attack at various contact points.

- **Distortion**: Our `tanh` waveshaping is a zero-memory nonlinearity.
  Real tube amplifiers exhibit asymmetric clipping and bias-dependent
  even harmonics (Yeh et al., 2008). Adding asymmetric soft-clipping
  and a simple tone stack would improve realism significantly.

- **Block processing**: Now implemented via `process_block()` with
  BLOCK_SIZE=64. The default implementation still calls `process()`
  per-sample; instruments can override for SIMD-optimized paths.
  Follows Pirkle (2019) recommendations.

- **Rain model**: Our Poisson process follows Ntalampiras (2014) for
  environmental sound synthesis. Adding surface-dependent impact spectra
  (e.g., asphalt vs. leaf vs. water) per Van den Doel et al. (2001)
  would improve realism.

---

## Bibliography

### Foundational algorithms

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

### Physical acoustics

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

### Effects and signal processing

10. Schroeder, M.R. (1962). "Natural Sounding Artificial Reverberation."
    *Journal of the Audio Engineering Society*, 10(3), 219-223.

11. Moorer, J.A. (1979). "About This Reverberation Business."
    *Computer Music Journal*, 3(2), 13-28.

12. Yeh, D.T., Abel, J.S. & Smith, J.O. (2008). "Simulation of the
    Diode Limiter in Guitar Distortion Circuits by Numerical Solution
    of Ordinary Differential Equations." *Proc. DAFx*, pp. 197-204.

### Advanced string models

13. McIntyre, M.E., Schumacher, R.T. & Woodhouse, J. (1983). "On the
    oscillations of musical instruments." *Journal of the Acoustical
    Society of America*, 74(5), 1325-1345.

14. Chaigne, A. & Askenfelt, A. (1994). "Numerical Simulations of Piano
    Strings." *Journal of the Acoustical Society of America*, 95(2),
    1112-1118.

15. Bank, B. & Valimaki, V. (2003). "Robust Loss Filter Design for
    Digital Waveguide Synthesis of String Tones." *IEEE Signal Processing
    Letters*, 10(1), 18-20.

### Plucked string synthesis

16. Valimaki, V. et al. (2006). "Physical Modeling of Plucked String
    Instruments with Application to Real-Time Sound Synthesis."
    *Journal of the Audio Engineering Society*, 54(6), 477-497.

### Environmental sound synthesis

17. Van den Doel, K., Kry, P.G. & Bhatt, D. (2001). "FoleyAutomatic:
    Physically-Based Sound Effects for Interactive Simulation and
    Animation." *Proc. ACM SIGGRAPH*, pp. 537-544.

18. Ntalampiras, S. (2014). "Universal Background Model for Environmental
    Sound Classification." *Proc. IEEE ICASSP*, pp. 6324-6328.

### Textbooks

19. Cook, P.R. (2002). *Real Sound Synthesis for Interactive Applications.*
    A K Peters/CRC Press.

20. Pirkle, W.C. (2019). *Designing Audio Effect Plugins in C++.*
    2nd ed. Focal Press.

21. Smith, J.O. (2010). *Physical Audio Signal Processing.* W3K
    Publishing. Online: https://ccrma.stanford.edu/~jos/pasp/
