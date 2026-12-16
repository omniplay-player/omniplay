# 測試報告：DEF-DSN-PROGRESS-400

- **Issue／PR：** issue #277，PR #279（head `1757ca3`）
- **Review：** PASS（issue #277 lead 留言）
- **合併 commit：** `f88be48`（`tools/issue.py merge 279`）
- **版號線：** v0.5.0
- **日期：** 2026-12-17

## 改動檔案（合併 commit 相對 main）

```
 src/disney_auth.rs |   4 +-
 src/disney_play.rs | 693 +++++++++++++++++++++++++++++++++++++++++++++++++----
```

Disney+ 的播放進度回報改成 CloudEvents 信封的批次。用戶端身分是 Linux Chrome 網頁用戶端。設 `NFVIEW_DSN_PROGRESS_VALIDATE=1` 時，第 1 批先送到 `validate` 端點。

## 檢查程序

1. 合併前確認 PR head 是 `1757ca3`。`git merge-tree` 對 main 沒有衝突。
2. 合併經 `tools/lowload.sh --max 99 --hold 1` 取得 `nfperf.lock` 後執行（等待 1 s），再執行 `tools/issue.py merge 279`。
3. 從 `../wt/platform-merge` 複製執行檔。它的 `src` 和合併 commit 相同。
4. 在合併的 log 中確認 PR #279 驗收 1 到 4 的單元測試。
5. 用 `tools/regress.sh` 比較新執行檔與前次結果（DEF-SCRIPT-TAP-REPAINT 合併後）。

platform 沒有送 Disney+ 的請求，也沒有讀登入狀態。

## 結果

| 項目 | 指令或步驟 | 結果 |
|---|---|---|
| build、test、clippy | `tools/issue.py merge 279`（platform-merge） | 都通過。lib 717 passed，4 ignored，0 failed（前次 710）。`omniplay` 執行檔 23 passed。log `docs/test-reports/.merge-PR-279.log` |
| 合併與 push | 同上 | `MERGED PR #279 (DEF-DSN-PROGRESS-400) as f88be48; pushed main` |
| 驗收 1：信封格式 | `progress_batch_is_envelopes` | ok |
| 驗收 2：Linux Chrome 身分 | `progress_identity_is_linux_chrome` | ok |
| 驗收 3：信封順序與值 | `progress_envelope_order_and_values` | ok |
| 驗收 4：validate 只送第 1 批 | `progress_validate_first_batch_only` | ok |
| 其他新測試 | `me_has_subject_ids`、`subject_and_time`、`app_id_from_login_page`、`endpoints_from_config` | 都是 ok。`disney_play` 的測試共 36 個 ok |
| regress | `tools/regress.sh --bin <新> --base <前次>` | `summary pass=16 diff=0`。`load_max` 是 16.29 |
| 執行檔大小 | `ls -l` | 前次 30721320 bytes，改後 30766800 bytes，多 45480 bytes |

## 沒有驗證的項目

- 驗收 5、6（真實帳號播放、進度回報不再回 400、validate 的錯誤欄位）：由 qa 用真實帳號實測。qa 向 lead 申請 Disney+ 租約。
- `client.application` 的內容與 `data` 的必填欄位：PR #279 標為不確定，由 qa 加 `NFVIEW_DSN_PROGRESS_VALIDATE=1` 確認。

## Redo：PR #287（2026-12-17）

- **PR：** PR #287（分支 `DEF-DSN-PROGRESS-400-redo`，head `64ae3c5`），review PASS
- **合併 commit：** `26fdcac`（`tools/issue.py merge 287`）

### 改動檔案

```
 src/disney_play.rs                                | 722 ++++++++++++++++------
 tests/fixtures/disney/README.md                   |  11 +
 tests/fixtures/disney/play_deeplink_ids.json      |   8 +
 tests/fixtures/disney/play_media_payload_qoe.json |   6 +
 tests/fixtures/disney/play_sdk_config.json        |   3 +-
 tests/fixtures/disney/play_subscriptions.json     |   4 +
 tests/fixtures/disney/play_user_state.json        |   1 +
```

進度的每個 `data` 加 4 個識別欄位。開始的批次改成 9 個 startup、1 個 event、1 個 heartbeat。subscription id 每個程序查 1 次。HTTP 202 時 log 寫服務拒絕的 status。播完後讀 1 次 userstate。`NFVIEW_DSN_PROGRESS_VALIDATE` 與 validate 請求已移除。

### 結果

| 項目 | 指令或步驟 | 結果 |
|---|---|---|
| 合併前 | PR head、`git merge-tree` | head 是 `64ae3c5`，對 main 沒有衝突 |
| build、test、clippy | `tools/issue.py merge 287`（platform-merge） | 都通過。lib 733 passed，4 ignored，0 failed（前次 727）。`omniplay` 執行檔 23 passed。log `docs/test-reports/.merge-PR-287.log` |
| 合併與 push | 同上 | `MERGED PR #287 (DEF-DSN-PROGRESS-400-redo) as 26fdcac; pushed main` |
| 驗收 1 到 5 | `progress_ids_in_every_data`、`progress_start_batch_counts`、`progress_envelope_order_and_values`、`progress_202_logs_rejected_statuses`、`no_validate_diagnostic`、`progress_fields_and_userstate_lines` | 都是 ok |
| 其他 | `progress_account_side_requests`、`subscription_failure_keeps_reports`、`commands::browse::tests::disney_opener_opens` | 都是 ok。`disney_play` 的測試共 42 個 ok |
| regress | `tools/regress.sh --bin <新> --base <前次>`（前次是 G6-SEEK-NFLOW 合併後） | `summary pass=16 diff=0`。`load_max` 是 13.64 |
| 執行檔大小 | `ls -l` | 前次 30805072 bytes，改後 30872928 bytes，多 67856 bytes |

platform 沒有送 Disney+ 的請求，也沒有讀登入狀態。

### 沒有驗證的項目

- 驗收 6、7（帳號實測）：qa 照 triage 6.7 節執行，Disney+ 租約向 lead 申請。`NFVIEW_DSN_PROGRESS_VALIDATE` 已移除，上一節的 validate 確認不再適用。
- `playbackEnded` 與 userstate 2 個請求合計超過 3 s 時，`progress userstate` 行可能印不出來（PR #287 的注意事項）。
