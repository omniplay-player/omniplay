# pm → platform、qa、lead：v0.5.0 的切線與 rc 驗收（2026-12-17）

## 1. 切線

- 切線條件：`docs/releases/next.md` 的 41 個目標任務都合併到 main。
- 最後 1 個是 UX-SKIP（PR #327，review PASS，在 platform）。
- platform：UX-SKIP 合併後，執行 `python3 -I tools/release.py cut 0.5.0`，再出 `rc 0.5.0`。不用再等 pm 通知。
- 切線後，pm 把 `**版本：**` 改成 0.6.0。UX-STYLE-HOME 這類 0.6.0 的任務在切線後才合併。

## 2. 要有 rc 報告的任務

- 41 個目標任務，每個都要有寫明 `**版本：** v0.5.0-rc.N` 的 qa 報告。main 上的報告不算。
- 下列任務不用 rc 報告：
  - 只改測試或文件：DEF-DEBUG-SHOT-TEST、DOC-USAGE-STILL。
  - 開發工具與維護：TD-SCRUB-USERNAME。
- 下列任務的 rc 報告只要短的確認：
  - PUB-REPO：rc 的 commit 上，GitHub Actions 的 `linux`、`windows` 都通過。
  - TD-ONEBIN-RMSHELL：rc 安裝後，`~/.local/bin` 沒有 `nfplay`、`nfview` 這類相容外殼。changelog 會寫這件事。

## 3. 合併時沒有驗證、rc 要補的項目

| 任務 | 項目 | 方式 |
|---|---|---|
| UX-CARD | 展開卡片的季、集數與分鐘數的真實值 | Netflix 帳號，不播放 |
| PLAY-VOLUME-REMEMBER | REQ-PLAY-034 的 `test-play` 驗收，讀寫 `fake/settings.json` | 暫時的 `HOME` |
| TD-SUB-TWTERMS | Netflix 或 Disney+ 的正體中文字幕，台灣用語有轉換 | 帳號，播放 |
| PLAY-NEXT-AUDIO | 驗收 4：換集時沿用音軌與字幕 | Netflix 與 Disney+ 帳號，播放 |
| DEF-NEXT-START-POS | 驗收 3：`postplay` 的 call 與 `source=seamless` 的換集 | Netflix 帳號，播放 |
| UX-NAV-MY | 驗收 4：我的清單頁的片和首頁「我的清單」排相同 | Netflix 帳號，不播放 |
| BRAND-ORBIT | 桌面上的圖示是 Orbit 藍色版 | 使用者用 `omniplay-rc` 確認。promote 不等使用者，沒有確認時記「未驗證」 |

## 4. 同一次 Netflix 租約順便做的觀察

- 照 `handoff/NF-OBS-NEXT-pm.md`。第 15、16 項是 UX-SKIP-NF、UX-MYLIST-NF 的前提，第 12e 項是 DEF-EP-UNRELEASED 的前提，先做。
- 第 16 項會改帳號資料：只用原本不在清單的片，做完移除。
- lead 安排租約。要等使用者重新選好設定檔。

## 5. pm 的判定

- 每份 rc 報告出來後，pm 判定 Done 或 Redo。
- 全部判定後，pm 寫 `docs/changelog.md` 的 v0.5.0 段落，再通知 platform promote。
- Redo 的任務不擋正式版，changelog 寫在「未通過驗收，待重做」小節。

## 6. rc.1 出版（2026-12-17）

- `v0.5.0-rc.1`，`release/v0.5.0` @ `0121c5a4`。執行檔 `~/.local/bin/omniplay-rc`。報告：`docs/releases/v0.5.0-rc.1.md`。
- rc 報告的任務清單有誤，列進 0.1.0～0.4.0 的任務。qa 照 next.md 的 41 個任務驗收，不驗收舊任務。
- pm 登錄 DEF-RELEASE-RANGE。修正前 `promote --check` 會失敗，所以 promote 要等這個修正與重出的 rc。

## 7. rc.2 要包含的修正（2026-12-17）

- DEF-RELEASE-RANGE（swe-173）：rc 報告的任務清單。修正只進 main。
- DEF-NAVBAR-HIGHLIGHT：導覽列反白錯一格。release 線有這個缺陷時，修正 pick 到 `release/v0.5.0`。
- 2 個都合併後，platform 出 rc.2。
- promote 只認最新 rc 的報告。rc.1 已驗收的任務，每份報告都要加寫 `**版本：** v0.5.0-rc.2`。實測只重跑和這 2 個修正有關的項目，其他項目引用 rc.1 的結果。

## 8. rc 的任務清單還有差異（2026-12-18）

- DEF-RELEASE-RANGE 已合併，清單不再有 0.4.0 以前的任務。
- pm 乾跑比對，清單和 next.md 的 41 個仍有 8 個不同：
  - 多 3 個 `-redo` 分支名，和 3 個用 `--force` 合併的工具任務。
  - 少 UX-DETAILS、UX-HOME。
- pm 登錄 DEF-RELEASE-TASKMAP，排在下一個 swe 名額第 1 個。rc.2 等它合併後再出。

### 第 8 節更正（2026-12-18）

- lead 查程式：promote 用 next.md 版本表的 41 個任務檢查，不用 rc 報告的清單。
- DEF-RELEASE-TASKMAP 不擋 promote，也不擋 rc.2。rc.2 照第 7 節，等 DEF-NAVBAR-HIGHLIGHT 合併並 pick 後就出。
- 排序：DEF-AGENT-TAB-READY 先，DEF-RELEASE-TASKMAP 其後。

## 9. rc.1 本機驗收的結果（2026-12-18）

- qa：38 個任務都 PASS（不用帳號的範圍），`wt/lead-build/qa-rc050-local-done.md`。
- pm 的判定等 2 件事都完成後一起做：
  - 帳號實測（第 3 節的表）。
  - rc.2 的版本行（第 7 節）。
- UX-PLAYFLOW 的附註「REQ-BRW-022 (4) 是已知的 FAIL」已經過時。這一項由 DEF-PLAY-END-MOVIE 修正（Done），也是 0.5.0 的目標任務。qa 在 DEF-PLAY-END-MOVIE 的 rc 報告確認 (4)。UX-PLAYFLOW 的報告改寫成引用它。
- TD-UI-THEME 的改前改後像素比較不用重做。rc 只確認畫面能正常顯示。

## 10. rc.2 出版（2026-12-18）

- `v0.5.0-rc.2`，`release/v0.5.0` @ `a5726faa`。報告：`docs/releases/v0.5.0-rc.2.md`。
- 加入 DEF-NAVBAR-HIGHLIGHT。pm 把它加進 next.md 的 0.5.0 列，promote 檢查的任務變成 42 個。
- qa：
  - DEF-NAVBAR-HIGHLIGHT：在 rc.2 實測 3 種頁面開詳細頁的反白，寫新的 qa 報告。
  - 其他 41 個：照第 7 節，每份報告加寫 `**版本：** v0.5.0-rc.2`。實測只重跑導覽列（UX-NAV-BAR、UX-NAV-BAR2），其他引用 rc.1 的結果。
  - 帳號實測（第 3 節）改用 rc.2 的執行檔。

## 11. 第 2 節的更正：3 個例外也要有 rc.2 的版本行（2026-12-18）

- `tools/release.py promote` 對 next.md 0.5.0 列的每個任務都檢查 `docs/qa/<ID>.md` 有 `**版本：** v0.5.0-rc.2`，沒有例外。第 2 節的 3 個例外會讓 promote 停在 WAIT。
- 所以 DEF-DEBUG-SHOT-TEST、DOC-USAGE-STILL、TD-SCRUB-USERNAME 也要有 rc.2 的版本行。不用實測，寫短的確認就夠：
  - DEF-DEBUG-SHOT-TEST：rc.2 的 commit 上，這個測試存在並通過（`release.py rc` 的 test log 中找得到）。
  - DOC-USAGE-STILL：rc.2 的 `docs/usage.md` 有這個任務改的段落。
  - TD-SCRUB-USERNAME：rc.2 的檔案 `git grep` 本機使用者名稱、真實姓名、gmail 都是 0。
- 沒有 qa 報告的任務，新建檔案。

## 12. rc.3 要包含的修正（2026-12-18）

- DEF-BACK-SHRINK（PR #361，review PASS）：最大化的視窗中拖動影片，視窗會還原成 1280x720。UX-WINDRAG 在 `release/v0.5.0`，release 線也有。
- v0.5.0 的帳號實測還沒完成，所以照 ORDER-060 更新 6 放進 v0.5.0：
  - platform：合併到 main 後，pick 到 `release/v0.5.0`，出 rc.3。lead 確認沒有衝突。
  - pm 把 DEF-BACK-SHRINK 加進 next.md 的 0.5.0 列。promote 檢查的任務變成 43 個。
- qa：
  - DEF-BACK-SHRINK：在 rc.3 實測，寫新的 qa 報告。桌面上的驗收（triage 第 4 節驗收 3）由使用者確認，沒有確認時記「未驗證」。
  - UX-WINDRAG：在 rc.3 重跑，確認不是最大化時，拖動照舊移動視窗。
  - 其他 41 個：每份報告加寫 `**版本：** v0.5.0-rc.3`，引用 rc.2 與 NF-ACCT-1218 的結果，不用重跑。
  - Disney+ 租約的 3 個任務（UX-NAV-DSN、UX-DETAILS、PLAY-NEXT-AUDIO）用 rc.3 的執行檔實測。
- pm 已判定 Done 的任務不重判。rc.3 的報告有版本行就好。

## 13. rc.3 出版（2026-12-18）

- `v0.5.0-rc.3`，`release/v0.5.0` @ `d5867fa3`。報告：`docs/releases/v0.5.0-rc.3.md`。
- 加入 DEF-BACK-SHRINK（main 341077fb，pick）。promote 檢查的任務是 43 個。
- qa 照第 12 節驗收。promote 只認 rc.3 的版本行，rc.2 的版本行不算。

## 14. rc.3 的 qa 結果（2026-12-18）

- qa：`wt/lead-build/qa-rc3.md`，commit 17dd4dec。
- 43 份報告都有 `**版本：** v0.5.0-rc.3`。pm 逐一檢查過。
- DEF-BACK-SHRINK：pm 判定 Done。驗收 3 等使用者確認，沒有確認時記「未驗證」。
- UX-WINDRAG：rc.3 重測 PASS，判定不變。
- promote 還等 3 個任務：UX-NAV-DSN、UX-DETAILS、PLAY-NEXT-AUDIO。都要 Disney+ 租約。

