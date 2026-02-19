# Bloop 文件（繁體中文）

本目錄包含 Bloop 音訊合成器的繁體中文使用者指南，翻譯自英文 [docs/](../README.md)。

## 入門

- [快速入門](zh-tw/getting-started.md) — 安裝、第一首歌、疑難排解

## 使用者指南

- [CLI 參考](zh-tw/cli-reference.md) — 所有命令與旗標
- [DSL 語法](zh-tw/dsl-syntax.md) — `.bloop` 檔案格式規格
- [TOML 設定](zh-tw/toml-config.md) — TOML 歌曲格式與 Preset 檔案
- [TUI 指南](zh-tw/tui-guide.md) — 終端編輯器操作與快捷鍵
- [Windows 指南](zh-tw/windows-guide.md) — Windows 專用設定與疑難排解

## 架構

- [概覽](zh-tw/architecture/overview.md) — 模組地圖、核心 Trait、DSP 元件
- [音訊管線](zh-tw/architecture/audio-pipeline.md) — 訊號流、逐樣本 vs 區塊處理
- [多聲部](zh-tw/architecture/polyphony.md) — Voice 分配模式、噪音激勵
- [外部依賴](zh-tw/architecture/dependencies.md) — 外部套件與平台說明

## 合成原理

- [概覽](zh-tw/synthesis/overview.md) — 物理建模 vs 取樣、DSP 基礎
- [弦樂器](zh-tw/synthesis/strings.md) — 吉他（Karplus-Strong）、鋼琴（Commuted Waveguide）、弓弦
- [打擊樂器](zh-tw/synthesis/percussion.md) — 鼓組（模態合成）
- [自然音效](zh-tw/synthesis/nature.md) — 水滴、雨聲、風聲、植被
- [電子音色](zh-tw/synthesis/electronic.md) — 合成器 Lead、電吉他
- [效果器](zh-tw/synthesis/effects.md) — 失真、合唱、延遲、混響
- [參考文獻](zh-tw/synthesis/references.md) — 學術引用與書目

---

## 相關文件

- **[withers_doc/](../../withers_doc/00_目錄.md)** — 繁體中文深度技術分析（程式碼結構、效能分析、程式碼審查、調音教學）
- **[docs/](../README.md)** — 英文原版文件
