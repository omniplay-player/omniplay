# OpenCC 字典（TD-SUB-TWTERMS）

`src/subs_twterms.rs` 用這些檔把正體中文字幕的大陸用語換成台灣用語（REQ-PLAY-057）。檔案用 `include_str!` 放進執行檔。程式不下載字典。

## 來源

- 專案：OpenCC（https://github.com/BYVoid/OpenCC）
- 版本：1.4.2（tag `ver.1.4.2`，commit `025f371dc76b598d77384fbdab90c937471844d8`）
- 授權：Apache-2.0，全文在 `LICENSE`。
- 檔案從 `data/dictionary/` 複製，內容沒有修改。

| 檔案 | SHA-256 |
|---|---|
| `TWPhrases.txt` | `bcb435b744ee3e522beb9b18fcc5486a36ed4763c6aa642ce18112fb5d604e31` |
| `TWVariantsPhrases.txt` | `36df033675a2e9152927fa8419f0732a061cb4909c5060f25a5cfc9b08ffff06` |
| `TWVariants.txt` | `e187278e119c427ca561180ac5da5b20e9f8681190458f35c327ce499e95a6a5` |
| `LICENSE` | `b534e465949558eec2597b04f5092b5e161236a68dfbfd04d547592ac3964308` |

## 用法

轉換的順序和 opencc-js 1.4.2 的 `Converter({ from: 't', to: 'twp' })` 相同：

1. `TWPhrases.txt`。
2. `TWVariantsPhrases.txt` 與 `TWVariants.txt`。2 個檔有同一個詞時，用 `TWVariantsPhrases.txt` 的值。

每一步都從左到右，用最長比對。1 個詞有多個值時，用第 1 個值。

OpenCC 1.4.2 沒有 `t2twp.json` 設定檔。opencc-js 1.4.2 的 `twp` 用上面 3 個檔。

## 更新

1. 從新版 OpenCC 的 `data/dictionary/` 複製這 3 個檔與 `LICENSE`。
2. 更新本檔的版本、commit 與 SHA-256。
3. 用同版本的 opencc-js 重新產生 `tests/fixtures/subs/twterms/opencc-js-<版本>.tsv`。
4. 執行 `cargo test --release twterms`。
