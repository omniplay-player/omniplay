# qa 報告：G7-SUBS-FIX

- **Issue：** issue #33（合併 `021fe69`）
- **版本：** main `e4dfafc`（條件 2）、`d0d2a46`（條件 1、3、4），都含 G7-SUBS-FIX
- **日期：** 2026-12-14
- **執行環境：** 主 tree 的 `tools/headless.sh`，聲音送 `nfnull`。
- **結論：** PASS（驗收條件 1～4 全部通過）。

## 結果

| 條件 | 結果 | 證據 |
|---|---|---|
| 1 單元測試 | PASS | N2：`ui::tests::failed_prefetch_of_the_pick_restores`。N1：`loading_notice_lasts_until_the_cap`。N4：`loading_notice_matches_the_track_index`。都 ok |
| 2 載入失敗 | PASS | 見「條件 2」。出現 `notice: 字幕 xx 載入失敗`，字幕恢復成 `zh-Hant` |
| 3 G7-SUBS 驗收 2 回歸 | PASS | 12 條本機字幕，選 10 種，都 `shown`。第 9、10 種時 `evict ka`、`evict kb`（`docs/qa/G7-SUBS.md`，同一個執行檔） |
| 3 `test-play 30` | PASS | 結束碼 0，`dropped=0 (0.00%)`，`p95|err|=3.6ms`，`nonmono=0` |
| 4 `cargo test`、clippy | PASS | `230 passed; 0 failed; 1 ignored`。`src/ui.rs` 的 clippy 警告 0 行 |

## 條件 2

issue 建議的「不存在的路徑」在啟動檢查就會失敗，程式不會開始播放。所以用 platform 的方法：啟動 1.5 s 後刪掉 `xx.vtt`，5.5 s 時選 `xx`。

```
[ui] subtitles: prefetch vi,zh-Hant,xx
[ui] t=3.258 subtitles xx: load failed via=prefetch (...xx.vtt: No such file or directory ...)
[ui] t=5.501 subtitles=xx via=script
[ui] t=5.501 notice: 字幕 xx 載入中…
[ui] t=5.510 subtitles xx: load failed via=request (...)
[ui] t=5.510 notice hidden
[ui] t=5.510 subtitles=zh-Hant via=load-failed (menu restored; notice shown)
[ui] t=5.510 notice: 字幕 xx 載入失敗
[ui] t=8.525 notice hidden
```

另外 2 種情況：

- 預設語言 `yy` 的檔案在啟動後刪掉：`subtitles=關閉 via=load-failed`，`notice: 字幕 yy 載入失敗`，3 s 後消失。結束碼 0。
- 2 條同名字幕 `zz`（不同目錄）：選單顯示 `zz zz`，沒有錯誤。提示對到正確 index 的部分由單元測試 `loading_notice_matches_the_track_index` 確認。

## 限制

- N2 的時序是：使用者選取時預先下載還沒結束，之後才失敗。本機檔的下載只要幾 ms，實測做不出這個時序。這部分只用單元測試確認。

## 原始資料

`/tmp/claude-1000/-home-foxdie-Projects-netflix-linux-poc-netflix-linux-poc/3ddc8284-e2f1-4c86-bc7c-2ad6a7a5b40f/scratchpad/subsfix.log` 與同目錄的 `subsfix/`、`subs7/`（本機，沒有 commit）。

## v0.2.0-rc.2 重測

- **版本：** v0.2.0-rc.3（`0eea37a`）。沿用 v0.2.0-rc.2 的結果，rc.3 的差異只有 nfplay。下表的結果是 v0.2.0-rc.2（`e66788a`）的執行檔測得（pm 決定，`handoff/KICKOFF-pm.md`）
- **執行檔：** `~/.local/bin/nfview-rc`（`/home/foxdie/.local/opt/nfplay/v0.2.0-rc.2/nfview`）
- **日期：** 2026-12-14 18:14、18:20
- **執行環境：** 主 tree 的 `tools/headless.sh`，聲音送 `nfnull`。
- **結論：** PASS（條件 2、3）。

| 項目 | 結果 | 證據 |
|---|---|---|
| 2 選取時檔案消失 | PASS | `notice: 字幕 xx 載入失敗`，字幕恢復成 `zh-Hant` |
| 2 預設軌 prefetch 失敗（N2） | PASS | 檔案在啟動後 0.3、0.5、0.7 s 刪除：3 次都 `load failed`、`subtitles=關閉 via=load-failed`、`notice: 字幕 yy 載入失敗` |
| 3 G7-SUBS 回歸 | PASS | 見 `docs/qa/G7-SUBS.md` 的 rc.2 段 |

- N2 第 1 次在 1.0 s 刪除檔案。rc.2 啟動較快，字幕在刪除前已載入（`subtitles=yy shown cues=14`），沒有測到失敗。改成較早刪除後重跑 3 次。這是測試時序，不是缺陷。

原始資料：`/tmp/claude-1000/-home-foxdie-Projects-netflix-linux-poc-netflix-linux-poc/3ddc8284-e2f1-4c86-bc7c-2ad6a7a5b40f/scratchpad/rc022/`（本機，沒有 commit）。
