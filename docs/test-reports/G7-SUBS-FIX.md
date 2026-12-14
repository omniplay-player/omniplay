# 測試報告：G7-SUBS-FIX

- **Issue／PR：** issue #33，PR #35（head `e61e6bc`）
- **Review：** PASS（PR #35 留言）。觀察 O1～O5 都接受。O1 是 1 行 log 格式改變
- **合併 commit：** `2a0a522`（`tools/issue.py merge 35`，父 commit `bed7d49`）
- **版號線：** v0.2.0 目標任務
- **工具鏈：** rustc 1.100.1，cargo 1.100.1
- **日期：** 2026-12-14

## 改動檔案（合併 commit 相對 main）

```
 src/ui.rs | 140 ++++++++++++++++++++++++++++++++++++++++++++++++++++++--------
 1 file changed, 122 insertions(+), 18 deletions(-)
```

## 檢查程序

1. 確認主 tree 暫存區是空的，而且沒有進行中的合併。
2. 執行 `tools/issue.py merge 35`。
3. 在主 tree 重新 build，用主 tree 的 `tools/headless.sh` 跑驗收條件 2、3。聲音送到 null sink `nfnull`。

## 結果

| 項目 | 指令 | 結果 |
|---|---|---|
| build | `cargo build --release --locked --bins`（platform-merge） | exit 0 |
| test | `cargo test --release --locked`（platform-merge） | exit 0。lib 138 passed，1 ignored，另 1 passed，0 failed（合併前 lib 135 個） |
| 合併與 push | `tools/issue.py merge 35` | `MERGED PR #35 (G7-SUBS-FIX) as 2a0a522; pushed main` |
| 驗收條件 2 | `--subs zh-Hant.vtt --subs <scratchpad>/xx.vtt`，啟動 1.5 s 後刪掉 `xx.vtt`，腳本在 5.5 s 選 `xx` | exit 0。出現失敗提示，字幕恢復成 `zh-Hant` |
| 驗收條件 3（G7-SUBS 驗收 2） | 12 個 `--subs`（`aa`～`ll`），依序選 10 種 | exit 0。10 次都顯示，`evict aa`、`evict bb`。和 G7-SUBS 合併時相同 |
| 驗收條件 3（回歸） | `tools/headless.sh ./target/release/nfview test-play 30` | exit 0。`dropped=0 (0.00%)`，`p95|err|=4.6ms`，`frames=8/8`，`nonmono=0` |
| core dump | `coredumpctl list --since -10min` | 沒有新項目 |

驗收條件 2 的 log：

```
[ui] subtitles: prefetch vi,zh-Hant,xx
[ui] t=3.058 subtitles xx: load failed via=prefetch (<scratchpad>/xx.vtt: No such file or directory (os error 2)); keeping the previous track
[ui] t=5.501 subtitles=xx via=script
[ui] t=5.514 subtitles xx: load failed via=request (<scratchpad>/xx.vtt: No such file or directory (os error 2)); keeping the previous track
[ui] t=5.514 subtitles=zh-Hant via=load-failed (menu restored; notice shown)
```

### 注意：驗收條件 2 的模擬方法

issue 建議用不存在的本機路徑，或 `http://127.0.0.1:9/x.vtt` 這種網址。兩者都會在啟動時失敗：

- `--subs` 只接受本機檔案。
- G5-FIX 的 `check_sub_file` 在啟動時檢查檔案是否存在。

實測 `--subs http://127.0.0.1:9/bad.vtt` 的結果是 exit 1，錯誤訊息是 `No such file or directory`，程式根本沒進入播放。

所以這次改用 G5-FIX 的做法：先放一個存在的檔案，讓啟動檢查通過，再把它刪掉。qa 驗收時也要用這個方法。

## 交給 qa

- 依 issue #33 的驗收條件 2、3 實測，加主 tree 的 `tools/headless.sh`。驗收條件 2 的模擬方法見上一節。
- O1：有 1 行 log 的格式改了，沒有工具依賴它。
