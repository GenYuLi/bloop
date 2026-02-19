# 多聲部（Polyphony）模式

Bloop 中存在四種不同的多聲部（Polyphony）方法。

## 模式 A：手動聲部列表（Guitar、Piano）

```rust
struct Piano {
    voices: Vec<PianoKey>,
    // Manual find_free_voice() + allocate_voice() + voice stealing
}
```

每個樂器各自重新實作聲部搜尋、聲部分配（Voice Allocation）與聲部竊取邏輯。

## 模式 B：VoiceAllocator（SynthLead）

```rust
struct SynthLead {
    voice_alloc: VoiceAllocator,     // Shared allocator
    oscillators: Vec<[Oscillator; 2]>,
    envelopes: Vec<Adsr>,
}
```

使用共享的 `VoiceAllocator` 進行聲部分配（Voice Allocation），但將聲部資料（振盪器（Oscillator）、包絡線（Envelope）等）以平行的 `Vec` 分別管理。

## 模式 C：固定路由（DrumKit）

```rust
struct DrumKit {
    kick: Kick, snare: Snare, hihat: HiHat, cymbal: Cymbal,
}
```

不需要聲部管理——每種鼓聲類型是一個由 MIDI 音符觸發的單例。

## 模式 D：PolyphonicInstrument 泛型包裝器（LeafDrop、BowedString）

```rust
struct PolyphonicInstrument<V: Voice> {
    voices: Vec<V>,
    voice_alloc: VoiceAllocator,
    effects: Option<EffectChain>,
}
```

使用泛型 `Voice` trait 統一管理聲部分配、逐聲部處理、加總與效果鏈。
消除了各樂器重複實作聲部管理的樣板程式碼。

## 噪音激勵（Noise Excitation）模式

### 脈衝填充（Guitar、Piano）
在 note-on 時以塑形白噪音填充延遲線（Delay Line）。
- Guitar：空間塑形（在撥弦位置以正弦波形成峰值）
- Piano：漢寧窗噪音 -> 低通濾波器 -> 音板帶通共振

### 逐樣本連續生成（Drums、Wind、Rain）
每個取樣點皆生成噪音，再以濾波器進行塑形。
- Snare：白噪音 -> 帶通 3.5kHz + 高通 1.5kHz
- Wind：2x 粉紅噪音 + 1x 白噪音 -> 低通 + 帶通 + 高通（截止頻率隨強度變化）
- Rain：2x 粉紅噪音環境音 + 個別水滴聲

### 無噪音激勵（SynthLead、WaterDrop、BowedString）
- SynthLead：基於振盪器（Oscillator）（不使用噪音）
- WaterDrop：正弦振盪器搭配頻率掃頻
- BowedString：自激振盪摩擦模型（無外部激勵），透過 PolyphonicInstrument 泛型包裝器管理多聲部

> 🔗 更深入的多聲部分析，請參閱 [withers_doc/09 架構文件](../../../withers_doc/09_架構文件_zh_tw.md)
