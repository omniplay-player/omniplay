# 測試報告：DEF-TRAILER-MANIFEST

- **Issue／PR：** issue #387（UX-TRAILER-BTN 重開），PR #428（分支 `UX-TRAILER-BTN-MANIFEST`，head `56951db8`）
- **Review：** PASS（PR #428 的 review，head `56951db8`）
- **合併 commit：** `8dc9cf7b`（`tools/issue.py merge 428`）
- **版號線：** v0.7.0（`docs/releases/next.md` 的 0.7.0 目標任務）
- **日期：** 2026-12-21

## 改動檔案（合併 commit 相對 main）

```
 docs/catalog/api.md |  37 ++++++--
 src/trailer.rs      | 239 +++++++++++++++++++++++++++++++++++++++++++++++-----
```

- `trailer::v4_to_v2`：預告 manifest 的 v4 回應（camelCase）轉成 v2 格式，再交給 `nfsource::from_manifest`。已經是 v2 時原樣回傳。
- `manifest_body` 的 `params.drmVersion` 改成 `0`。正片的 `Msl::base_params` 維持 `25`。
- `manifest_drm` 的 v4 規則照 lead 決定 142。v2 的規則不變。
- license 與 CDM 路徑沒有改。

## 檢查程序

1. 合併前確認 PR head 是 `56951db8`，最新 review 的 head 也是它。分支的基底是新歷史（`c895a66` 是它的祖先）。`git merge-tree` 對 main 沒有衝突。
2. 確認任務在 `docs/releases/next.md` 的 0.7.0 目標任務。
3. 確認 PR 的 Actions（`linux`、`windows`）都通過。
4. 合併前確認 `git log origin/main..main` 的作者都是 `wusung`。
5. 合併經 `tools/lowload.sh --max 20 --hold 30` 執行 `tools/issue.py merge 428`。沒有用 `--force`。
6. 從 `../wt/platform-merge` 複製執行檔。它的 `src`、`tests`、`Cargo.*` 和合併 commit 相同。
7. 用新執行檔執行 `browse --fake tests/fixtures/browse`。
   - 指令加主 tree 的 `tools/headless.sh`，設 `NFVIEW_UI_LAYOUT=1` 與 `OMNIPLAY_NO_AUDIO=1`。
   - 視窗 1280×720。
   - 用暫時的 `HOME` 與 4 個 XDG 變數。
   - 搜尋完整片名，開詳細頁，再選預告鍵播放，之後按 `Esc`。
   - x1：89401（不加密的預告）。
   - x2：89402（加密的預告）。
   - x3：89403（沒有預告）。
8. 比較第 7 步的 log 與 DEF-TRAILER-NOID 報告中 n1～n3 的 log（前次執行檔）。
9. 用 `tools/regress.sh` 比較新執行檔與前次結果（UX-TRAILER-LIST 合併後）。

只用假資料與公開測試內容。platform 沒有送服務的請求。

## 結果

第 7 步：

| 測試 | log |
|---|---|
| x1（89401） | `detail trailer=yes`。`trailer start`、`[trailer] clear`、`[video] path=libav scheme=clear`。`Esc` 後依序是 `play end id=trailer via=Esc`（沒有 license）、`trailer end reason=back`、`back from trailer id=89401 focus=trailer` |
| x2（89402） | `[trailer] encrypted`、`license request id=trailer`、`[video] path=cdm scheme=cenc`。`Esc` 後 `play end` 有 `license released`，接著是 `trailer end reason=back`，焦點在預告鍵 |
| x3（89403） | `detail trailer=no` |

- 每次開詳細頁 `[fake] detailmodal` 都只有 1 次。
- 第 8 步：3 部片的 log 事件和 n1～n3 相同。

| 驗收條件 | 指令或步驟 | 結果 |
|---|---|---|
| 1. 單元測試 | `tools/issue.py merge 428`（platform-merge） | `trailer::tests::v4_reply_parses`、`v2_reply_unchanged`、`v4_signals`、`drm_version`、`manifest_body_keys` 都 ok |
| 2. build、test、clippy | 同上 | 都通過。lib passed 1010，failed 0，ignored 4，其他 24 passed，合計 1034（前次 1030）。clippy 用 `-D warnings` 通過。log `docs/test-reports/.merge-PR-428.log` |
| 2. PR 的 Actions | `gh pr checks 428` | `linux` pass（3m37s），`windows` pass（2m13s） |
| 2. regress | 第 9 步 | `summary pass=16 diff=0`，`load_max` 是 26.09，`lowload=1`（`--max 99 --hold 1`，決定 79） |
| 3. 假資料的預告播放 | 第 7、8 步 | 和前次相同 |
| 4. Netflix 實測 | 交 qa | 見「其他」 |
| 合併與 push | 同條件 2 | `MERGED PR #428` 為 `8dc9cf7b`，已 push main。作者都是 `wusung` |
| 執行檔大小 | `stat` | 前次 31826016 bytes，改後 31848720 bytes |

## 其他

- 條件 4 由 qa 用 Netflix 租約實測：
  - 83162991 播預告：log 有 `[nfsource] video streams` 與 `[trailer] clear`，license 0 次。
  - review 的 N1。
  - `bitrate` 的單位與編碼名稱。
  - 接著播 1 集正片，確認沒有 E123。
- 假資料的預告 manifest 不經 `v4_to_v2`。這條路徑只由單元測試與 qa 的實測檢查。
