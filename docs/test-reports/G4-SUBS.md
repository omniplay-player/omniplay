# 測試報告：G4-SUBS

- **分支：** `G4-SUBS`（`37bc91f`，swe-3）
- **Review：** PASS，見 `handoff/G4-SUBS-review.md`
- **合併 commit：** `6952653`（`git merge --no-ff G4-SUBS`，父 commit `0e7f5b8`）
- **工具鏈：** rustc 1.100.1，cargo 1.100.1
- **日期：** 2026-12-14

## 改動檔案

```
 src/bin/nfview/commands/test_subs.rs |  52 +++++++-
 src/subs.rs                          | 239 +++++++++++++++++++++++++++++++++++
 src/subs/tests.rs                    | 218 ++++++++++++++++++++++++++++++++
 3 files changed, 507 insertions(+), 2 deletions(-)
```

合併沒有衝突。

## 檢查程序

1. 執行 `git merge --no-ff --no-commit G4-SUBS`。
2. 執行 `cargo build --release` 與 `cargo test`。
3. 兩項都通過後，commit 合併。

## 結果

| 項目 | 指令 | 結果 |
|---|---|---|
| build | `cargo build --release` | exit 0。有 2 個既有警告，在 `src/player.rs`（unused_mut、unused_unsafe），與本分支無關 |
| test | `cargo test` | exit 0。lib 25 passed，0 failed。nfplay、nfview bin 與 doc-tests 各 0 個測試 |
| 冒煙測試 | `./target/release/nfview test-subs en` | exit 0，輸出如下 |

```
url: https://storage.googleapis.com/shaka-demo-assets/sintel-widevine/s-eng.webvtt
cues: 26
00:01:47.250 --> 00:01:49.220  This blade has a dark past.
00:01:51.800 --> 00:01:55.800  It has shed much innocent blood.
00:01:58.000 --> 00:02:01.450  You're a fool for traveling alone, / so completely unprepared.
00:02:01.750 --> 00:02:04.800  You're lucky your blood's still flowing.
00:02:05.250 --> 00:02:06.300  Thank you.
```

`cargo test` 摘要：

```
running 25 tests
test result: ok. 25 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
```

## 交給 qa

- 依 `handoff/G4-SUBS.md` 的驗收條件 3 實測：`./target/release/nfview test-subs` 與 `./target/release/nfview test-subs <lang>`。
- review 的建議項目不擋合併。`X-TIMESTAMP-MAP` 偏移是否要套用，要等 Netflix 實測確認。
