# qa 報告：TD-MULTISRC

- **Issue／PR：** issue #122，PR #125（合併 commit `28d2f09`）
- **版本：** 改前 `c99dbd2`（`28d2f09` 的父 commit），改後 `28d2f09`。2 版都用 `git archive` 取出，在 scratchpad 各自 build（06:58、07:00）。不是 rc。
- **日期：** 2026-12-15 06:56～08:04
- **執行環境：** 每次都用暫時的 `HOME`、`XDG_CONFIG_HOME`、`XDG_DATA_HOME`、`XDG_CACHE_HOME`，經主 tree 的 `tools/headless.sh`。regress 經 `tools/lowload.sh --max 4`。只用 `--fake` 與 Sintel。
- **結論：** PASS（驗收條件 1～5）。

## 結果

| 條件 | 結果 | 證據 |
|---|---|---|
| 1 `cargo test` | PASS | 改後：`289 passed; 0 failed; 1 ignored`。改前 284（platform 的合併前數字）。`service.rs` 的 4 個測試都 ok：`title_key_eq_and_hash`、`netflix_id_round_trip`、`netflix_id_rejects_other_forms`、`service_name` |
| 2 regress | PASS | 改前與改後在同一時段各跑 1 次。改後 `--base <改前的結果>`：`summary pass=16 diff=0`，`load_max=1.02 lowload=1`。改前 `load_max=1.40 lowload=1` |
| 3 `browse --fake` 的 log | PASS | 改前與改後各 1 次，結束碼都是 0，各 199 行。腳本和 swe-75 相同：首頁、詳細頁、換季、播放、`q`、`Esc`、電影播放、搜尋 `river`、詳細頁、返回、結束。比對方法見下面 |
| 4 clippy | PASS | 依 platform 的結果（`docs/test-reports/TD-MULTISRC.md`）：exit 0 |
| 5 不改 log 字串 | PASS | 條件 3 的比對沒有新增、刪除或改變任何 log 行 |

### 條件 3 的比對方法

1. 去掉時間：`t=`、`epoch=`、毫秒數字、`latency`、`idle`、`[events]` 的 `position=`。
2. `[poster]` 行在背景執行緒下載，順序每次不同。這些行排序後比較：2 版完全相同。
3. 其他行照原順序比較：差異 8 行，是 2 組相鄰的行互換位置。
   - `[engine] output latency` 和前 1 行互換。
   - `[browse] page=details ready ... id=81037` 和 `page=episodes ready` 互換。
   2 組都是不同執行緒的 log 先後不同，內容相同。
4. 全部行排序後比較：2 版完全相同（`diff` 結束碼 0）。

## 說明

- 第 1 次實測無效，不採用。原因 1：當作改前的執行檔已經含 `28d2f09`。原因 2：改後的 build 在主 tree 合併 D1-HLS 時執行，混進了 D1-HLS 的程式。之後改用 `git archive` 取出固定的 commit 再 build。
- 第 2 次的 `cargo test` 與 `browse --fake` 因為 `/tmp` 空間不足（98%）失敗，刪掉暫存 build 後重跑。上表是重跑的結果。

## 原始資料

- 記錄：scratchpad 的 `ms2.log`、`ms3.log`、`ms2/browse-*.log`、`ms2/browse-*.norm`、`ms2/regress-*.txt`、`ms2/test-ms.log`。
- 腳本：scratchpad 的 `ms2.sh`、`ms3.sh`。
