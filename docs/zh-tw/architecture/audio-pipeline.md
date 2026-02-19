# 音訊處理管線（Audio Processing Pipeline）

## 訊號流程（Signal Flow）

```
Song (tracks + events + tempo)
  |
  v
Player::new(song)
  |-- create_instrument(type, sample_rate) per track
  |-- Apply track.instrument_params via set_param()
  |-- Create GraphicEq per track
  +-- Create master GraphicEq

Player::next_sample(song)        <-- called 44,100 times/sec
  |
  |-- current_beat = sample / rate * tempo / 60
  |
  |-- For each track:
  |   |-- [AudioFile] -> read from buffer
  |   +-- [Instrument]
  |       |-- Trigger note_on/note_off by beat time
  |       |-- instrument.process() -> 1 sample
  |       |-- track EQ -> process(sample)
  |       +-- * track volume -> add to mix
  |
  |-- master EQ -> process(mix)
  +-- soft_clip(mix) -> output
```

**關鍵特性**：Player 同時支援兩種渲染模式。上方圖示為逐樣本（Sample-by-sample）路徑，透過 `next_sample()` 驅動，適用於即時播放與 TUI 模式。此外，Player 亦提供區塊處理（Block Processing）路徑 `render_block()`，以 64 個樣本為一區塊（`BLOCK_SIZE = 64`）進行離線渲染，大幅降低函式呼叫開銷並提升效能。

> **注意**：區塊處理（Block Processing）路徑同樣存在，透過 `render_block()` 實現。離線渲染（如匯出 WAV/MP3）使用此路徑以獲得更佳效能。

## 逐樣本處理 vs 區塊處理

### 逐樣本處理（Sample-by-Sample）

```
For each audio frame (44100 per second):
    For each track (N tracks):
        instrument.process() -> 1 sample     // N function calls per frame
```

每次 `process()` 呼叫：
- 從延遲線（Delay Line）讀取 1 個樣本
- 計算 1 個濾波器（Filter）輸出（更新 2-4 個狀態變數）
- 計算 1 個包絡線（Envelope）步階
- 回傳 1 個 f32

**優點**：
- 簡潔的心智模型：狀態機每次產生一個輸出
- 適合回饋系統（延遲線、波導管）
- 無需緩衝區管理

**缺點**：
- 每個樣本都有函式呼叫開銷（每秒 44,100 x N 次呼叫）
- 無法利用 SIMD（需要同時處理 4-8 個樣本才能向量化）
- 快取局部性差：每次呼叫觸及許多分散的欄位
- 當參數靜態不變時，濾波器係數仍每個樣本重新計算（浪費資源）

### 區塊處理（Block Processing）

```
For each audio block (e.g., 64 samples):
    For each track:
        instrument.process_block(&mut [f32; 64])    // 1 call per block
```

每次 `process_block()` 呼叫：
- 在緊湊迴圈中填滿整個 64 樣本的緩衝區
- 濾波器係數每個區塊計算一次（而非每個樣本）
- 內層迴圈對 SIMD 友善：`for i in 0..64 { buf[i] = ... }`

**優點**：
- 透過 trait vtable 的函式呼叫減少約 10-50 倍
- 內層迴圈可自動向量化（編譯器可使用 SSE/AVX）
- 更佳的快取局部性：處理完所有樣本後再進入下一階段
- 濾波器參數可跨區塊內插（平滑的自動化控制）
- 未來可支援平行處理（不同音軌在不同執行緒上處理）

**缺點**：
- 回饋系統需特別注意（區塊內的延遲線回饋）
- 程式碼更複雜：需管理暫存緩衝區
- 延遲 = 區塊大小（64 樣本 = 在 44.1kHz 下約 1.45ms — 可忽略不計）

### 兩者如何共存

Instrument trait 透過預設實作同時支援兩種模式：

```rust
trait Instrument {
    fn process(&mut self) -> f32;

    fn process_block(&mut self, output: &mut [f32]) {
        // Default: call process() N times (backwards compatible)
        for sample in output.iter_mut() {
            *sample = self.process();
        }
    }
}
```

當樂器需要區塊優化時，可覆寫 `process_block()`。
Player 始終呼叫 `process_block()` — 舊有樂器照常運作，
經過最佳化的新樂器則能獲得效能提升。

## 常見 DSP 架構

`Player` 同時支援逐樣本（`next_sample()` 用於 TUI／即時播放）
與區塊處理（`render_block()`，BLOCK_SIZE=64，用於離線渲染）兩種模式。
區塊處理將 vtable 呼叫開銷降低 64 倍，並在緊湊迴圈中實現 SIMD
向量化。`Player` 混合所有音軌，套用每軌等化器（EQ，10 頻段圖形等化器）
及主等化器，最後對輸出進行軟截波（soft-clip）。

對於多聲部（Polyphony）樂器，泛型包裝器 `PolyphonicInstrument<V: Voice>`
負責聲部分配、逐聲部處理、加總、效果鏈以及輸出限幅 — 消除各樂器間的
重複樣板程式碼。

參數系統允許在執行時期調整樂器內部設定。
`ParamDescriptor` 公開每個參數的 id、名稱、範圍、預設值、步階與單位。
TUI 的 InstrumentPanel 讀取這些描述子，建構可編輯的參數列表，
附帶進度條與即時預覽功能。

> 🔗 更深入的音訊管線分析，請參閱 [withers_doc/09 架構文件](../../../withers_doc/09_架構文件_zh_tw.md)
