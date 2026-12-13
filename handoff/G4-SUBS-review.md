**Task ID:** G4-SUBS-review
**Assignee:** review
**Background:** swe-3 完成 G4-SUBS（WebVTT 解析）。你只讀、只審，不改程式碼，不合併。這個 tab 沒有 Bash。
**輸入:**
- 交接單與 swe 的 Reply：/home/foxdie/Projects/netflix-linux-poc/netflix-linux-poc/handoff/G4-SUBS.md
- 完整 diff（main...G4-SUBS）：/home/foxdie/Projects/netflix-linux-poc/netflix-linux-poc/handoff/.review/G4-SUBS.diff
- 規則：/home/foxdie/Projects/netflix-linux-poc/netflix-linux-poc/AGENTS.md
- 設計：/home/foxdie/Projects/netflix-linux-poc/netflix-linux-poc/docs/gui/spec.md 的「字幕」一節
- 分支原始碼：/home/foxdie/Projects/netflix-linux-poc/wt/G4-SUBS-swe-3/netflix-linux-poc/src/subs.rs、src/subs/tests.rs、src/bin/nfview/commands/test_subs.rs
**審查重點:**
1. 正確性：時間解析、cue 設定、巢狀標記、entity、`at()` 的二分搜尋與 `max_dur` 下界是否有邊界錯誤（例如 end == t、空 track、全部重疊、NaN）。
2. 會不會 panic：索引越界、UTF-8 切片切在多位元組字元中間、`unwrap`。
3. 測試是否真的覆蓋交接單驗收條件 1、2。Reply 宣稱的測試名稱和 diff 是否一致。
4. 是否只改 Scope 內的檔案，是否違反 AGENTS.md。
**Steps:**
1. Read 上面每個輸入檔。
2. 在本檔 Reply 區寫判定，格式如下。只寫事實，每個問題附檔案與行號。
   `**Review：** PASS` 或 `**Review：** FAIL`
   FAIL 時逐條：`- <檔案>:<行>｜實作缺陷|需求待釐清｜<理由>`
   PASS 時也可列出不擋合併的建議，標「建議」。
3. 用 Edit 寫完 Reply 後結束。不要改其他檔案。

## Reply

**Review：** PASS

審查依據：`G4-SUBS.diff`、分支原始碼（`src/subs.rs` 第 100–139 行與 diff 內容一致）、`commands/mod.rs`、`testcontent.rs`。行號是分支檔案的行號。本 tab 沒有 Bash，沒有重跑 `cargo test`，測試結果只依 Reply 的輸出。

**檢查結果**
- 範圍：commit 只改 3 個 Scope 內的檔案。`mod.rs` 的 `test-subs` 項目和 `testcontent::BASE`、`DASH_MPD` 原本就在。沒有新增相依套件。commit 訊息格式符合 AGENTS.md。沒有觸及硬界線。
- `at()`（`src/subs.rs:43-48`）：
  - 空 track：`hi=0`，`cues[..0]` 合法，回傳空。
  - `t` 是 NaN：`c.start <= NaN` 全部是 false，`hi=0`，回傳空，不 panic。
  - `end == t`：`filter(t < c.end)` 排除。有測試 `at_boundaries`。
  - 重疊、長 cue 跨過多個短 cue：`max_dur` 下界正確。有測試 `at_overlap`、`at_long_cue_spanning_many`。
  - `end <= start` 的 cue：不影響 `max_dur`（fold 起始值 0），也永遠不會回傳。
  - 兩次 `partition_point` 的條件都對已排序的 start 單調。
- UTF-8 切片：`parse_text`、`decode_entities` 只在 `<`、`>`、`&`、`;` 的位置切。這些字元都是 1 位元組 ASCII。`&rest[1..j]` 中，`rest` 以 `&` 開頭，所以 `j >= 1`。沒有切在多位元組字元中間的情況。
- `unwrap`：程式庫內沒有會 panic 的 `unwrap`（只有 `unwrap_or`）。`test_subs.rs` 的 `Regex::new(...).unwrap()` 用常數 pattern，可以接受。
- 測試對照：Reply 列出 25 個測試名稱，diff 也是這 25 個，名稱一致。驗收條件 1 的每一項都有測試。entity 測試涵蓋 `&amp; &lt; &gt; &lrm; &rlm; &nbsp;`。`at()` 的區間前、區間內、邊界、重疊、區間後都有測試。

**建議（不擋合併）**
- `src/subs.rs:139`｜`h * 3600` 用 u64 計算，沒有檢查溢位。小時欄位 ≥ 5124095576030432 時，debug build（含 `cargo test`）會 panic，release build 會 wrap。輸入來源可信，影響很低。可改用 `checked_mul`，或先轉 f64 再算。
- `src/subs.rs:57-61`｜標頭區塊收集到第一個空行為止。檔案如果在 `WEBVTT` 下一行直接寫 cue（中間沒有空行），這則 cue 會被當成標頭略過。WHATWG 解析規則遇到含 `-->` 的行就結束標頭。Sintel 與 Netflix 檔案目前沒有這種格式，G5 實測時注意即可。
- `src/subs.rs:74`｜只有空白字元的行也當成區塊分隔。規格只把空行當分隔。實務影響很小。
- `src/subs.rs:167-171`｜`<ruby>` 的 `<rt>` 注音文字會接在本文後面（例如「漢かん」）。日文字幕如果用 ruby，G5 要決定是否丟掉 `<rt>` 內文字。
- `src/subs.rs:167-171`｜未轉義的 `<` 後面如果還有 `>`（例如 `a < b > c`），中間文字會當成標記丟掉。依規格，cue 文字的 `<` 要寫成 `&lt;`，所以屬於不合規輸入。
- `src/subs.rs:231`｜`u32::from_str_radix` 與 `parse` 接受前置 `+`，所以 `&#x+41;` 會解成 `A`。不影響正常輸入。
- `X-TIMESTAMP-MAP` 不套用偏移（Reply 已說明）。這點要 lead 用 Netflix 實測確認，不屬於本分支的缺陷。
