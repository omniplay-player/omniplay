# pm → qa、platform、lead：v0.19.0 的 rc 驗收（2026-12-24）

## 1. 切線與 rc

- `release/v0.19.0` 從 main `11e2cae1` 切線。
- `v0.19.0-rc.1` 的報告：`docs/releases/v0.19.0-rc.1.md`（52bf3405），build／test PASS。
- promote 檢查 `docs/releases/next.md` 已切線表 0.19.0 列的 11 個任務。
- 0.19.0 的修正有 6 個（第 6 個是 rc.2 試驗後加的）。修正先進 main，再 pick 到 `release/v0.19.0`：
  1. UX-NAV-GENRE-R2：已 pick（dd6c462a）。
  2. TD-DSN-REFRESH-LOG：已 pick（a4c51ba6）。
  3. DEF-DSN-NOPLAYBACK：已 pick（c5a09d51，main 合併 3fc0ce97）。
  4. DSN-AUDIO-PREF-R2：已 pick（8af936d4）。
  5. DEF-DSN-IDENTITY-REFRESH：已 pick（f72fd1ef，main b4c93890）。
  6. UX-NAV-GENRE-R3：已 pick（043bc511，main ed96e02d）。
- 0.20.0 的任務（UX-REMIND、UX-CARD-ART 等）在切線後合併到 main，不進 `release/v0.19.0`。

## 2. 驗收的時機

`tools/release.py promote` 只認最新的 rc：每份 `docs/qa/<ID>.md` 都要有 `**版本：** <最新 rc>`。

1. rc.1 不做正式驗收。原因：rc.1 沒有 5 個修正中的 3 個，之後的 rc 出版時，rc.1 的報告不算數。
2. platform 照計畫在 DEF-DSN-NOPLAYBACK pick 後出 rc.2。
3. 修正都 pick 之前的 rc，qa 可以先試驗已 pick 的修正，提早發現失敗。這不是正式驗收。
4. 第 1 節的修正都 pick 後的 rc 是最終 rc。pm 通知 qa 後，qa 用它驗收第 3 節的 11 個任務。
5. 執行檔用 `~/.local/bin/omniplay-rc`。先確認它指向該 rc。
6. 視窗一律用 `tools/headless.sh`。`--fake` 的執行設暫時的 `HOME`、`XDG_CONFIG_HOME`、`XDG_DATA_HOME`。
7. Netflix 與 Disney+ 的實測向 lead 申請租約。同一時間只播一部，播完確認 license 已釋放。

## 3. 任務

各任務在 main 上的 qa 報告已有細項。最終 rc 照同樣的項目重驗，報告加上 rc 的版本行。

| 任務 | issue | 狀態 | 項目 |
|---|---|---|---|
| UX-DETAIL-ANIM | #537 | Done | 照 `docs/qa/UX-DETAIL-ANIM.md`（main PASS）：詳細頁開啟、關閉的轉場 |
| DEF-HOME-UPDATEPAGE | #543 | Done | 照 `docs/qa/DEF-HOME-UPDATEPAGE.md`：UpdatePage 失敗時 log 印錯誤種類。範圍只到 log（第 1 步） |
| UX-NAV-GENRE | #566 | Done | 含修正 R2。(8) 節目頁、電影頁用 Netflix，不播放。其他項目照 `docs/qa/UX-NAV-GENRE.md` |
| TD-HOOK-RM-VAR | #551 | Done | 照 `docs/qa/TD-HOOK-RM-VAR.md`（main PASS）。只有工具，在最終 rc 的 commit 確認 hook 行為相同 |
| X1-windows-play | #534 | Done | Windows 實測由 win-lead 在 lead 的租約下做。報告 `docs/qa/X1-windows-play.md` 要有最終 rc 的版本行。lead 轉給 win-lead |
| TD-VTT-TSMAP-LOG | #540 | Done | 照 `docs/qa/TD-VTT-TSMAP-LOG.md`（main PASS）：字幕表頭與前 3 句時間的 log |
| UX-NOTIFY | #555 | Done | 照 `docs/qa/UX-NOTIFY.md`（main PASS，假資料與 Netflix 滑鼠操作）。報告加 rc 的版本行 |
| DSN-AUDIO-PREF | #559 | Done | 含修正 R2。CLI 路徑也要有預設音軌的 log（rc.1 前的 FAIL 項目）。Disney+ 實測要租約 |
| DEF-DSN-NOPLAYBACK | #567 | Done | Disney+ 從首頁卡片播放成功，不出現 `[play] NoPlayback`（選沒有超過 `EXT-X-MAP` 上限的片）。browse 執行中重新登入後也能播：qa 通知 lead，lead 開 pane 讓使用者在 browse 執行中跑 `omniplay login disney --from-browser`，qa 再播 1 次 |
| TD-DSN-REFRESH-LOG | #568 | Done | 照 issue 的驗收條件：Disney+ token 更新的 log |
| DEF-DSN-IDENTITY-REFRESH | #569 | Done | 照 issue 與 REQ-MSV-040～043：身分更新後狀態正確 |

## 4. pm 的判定

- 依最終 rc 的結果判定 Done 或 Redo。
- FAIL 時 pm 判定 Redo，lead 派修正。修正先進 main，再 pick，出下一個 rc，重驗所有任務的版本行。
- 11 個任務都 Done 後，pm 寫 changelog 的 v0.19.0 段落，交 platform promote。

## 5. 進度

- 2026-12-24 切線（main `11e2cae1`）與 rc.1 完成（platform，報告 52bf3405）。rc.1 第 1 次 build 因高負載計時測試失敗，第 2 次 PASS。
- 2026-12-24 已 pick UX-NAV-GENRE-R2（dd6c462a）、TD-DSN-REFRESH-LOG（a4c51ba6）。DEF-DSN-NOPLAYBACK 合併後出 rc.2。
- 2026-12-24 v0.19.0-rc.2 出版（c5a09d51，報告 30f49696）。5 個修正已 pick 3 個。還缺 DSN-AUDIO-PREF-R2、DEF-DSN-IDENTITY-REFRESH，rc.2 不是最終 rc，不做正式驗收。qa 可以用 rc.2 先試驗 DEF-DSN-NOPLAYBACK（Disney+ 從首頁卡片播放，要租約）與 UX-NAV-GENRE (8)（Netflix，不播放），提早發現失敗。
- 2026-12-24 qa 用 rc.2 試驗 UX-NAV-GENRE (8) FAIL（回應是 `navigationMenuCategories[].subGenres[]`，`id` 是 `genre-<n>`）。pm 判定 Redo，lead 派 swe-269 修 UX-NAV-GENRE-R3（#545 重開），pick 到 `release/v0.19.0`。最終 rc 還差 3 個：DSN-AUDIO-PREF-R2（#559）、DEF-DSN-IDENTITY-REFRESH（#569）、UX-NAV-GENRE-R3（#545）。
- 2026-12-24 qa 用 rc.2 試驗 DEF-DSN-NOPLAYBACK（`docs/qa/DEF-DSN-NOPLAYBACK.md`）：不再出現 `NoPlayback`。片子因為 `EXT-X-MAP` 超過上限沒播成，和本任務無關，另登錄 DEF-DSN-EXTXMAP-LIMIT（0.20.0 候補，不擋 v0.19.0）。最終 rc 選另 1 部片重驗；「重新登入後也能播」要使用者操作，由 lead 安排。UX-NAV-GENRE-R2 的試驗 FAIL 已由 R3 處理（PR #585）。
- 2026-12-24 DSN-AUDIO-PREF-R2（8af936d4）、DEF-DSN-IDENTITY-REFRESH（f72fd1ef）已 pick 到 `release/v0.19.0`。最終 rc 只差 UX-NAV-GENRE-R3（PR #585）。
- 2026-12-24 v0.19.0-rc.3 出版（f72fd1ef，`docs/releases/v0.19.0-rc.3.md`），含 DSN-AUDIO-PREF-R2 與 DEF-DSN-IDENTITY-REFRESH。不是最終 rc：UX-NAV-GENRE-R3（PR #585）的審查判定送不出去（auto mode 擋下），coordinator 處理中。qa 可以用 rc.3 先試驗 DSN-AUDIO-PREF（CLI 路徑的預設音軌 log，Disney+ 要租約）與 DEF-DSN-IDENTITY-REFRESH，不是正式驗收。
- 2026-12-24 qa 用 rc.3 試驗（8b6e9b04）：沒有 FAIL。DSN-AUDIO-PREF：命令列播放會印 `[disney] audio default`，格式正確；這次的設定檔 #2 得到 `source=en`，`source=profile` 沒確認到。DEF-DSN-IDENTITY-REFRESH：舊登入資料照舊可以用（第 6 點）；第 1～5、7 點沒有可以觀察的事件。
- 最終 rc 有 3 個項目要使用者操作，pm 請 lead 安排在同一段時間做完（(3) 不需要使用者）：(1) DEF-DSN-NOPLAYBACK：browse 執行中跑 `omniplay login disney --from-browser`，再播 1 次；(2) DEF-DSN-IDENTITY-REFRESH：用新的 `identity` 登入資料播 1 次，播放時間要超過 access token 的效期，看 `refresh source=identity`；(3) DSN-AUDIO-PREF：設定檔維持 #2，不切換、不輸入 PIN。(1) 的登入就是 (2) 的登入。
- 2026-12-24 lead 決定（`wt/lead-build/qa-rc0190-rc3-lease-req.md`「lead 決定（設定檔）」）：DSN-AUDIO-PREF 驗 `source=profile` 的做法：(a) 網頁版目前設定檔是 #2 時，從 `me` 只讀 `languagePreferences` 的語言代碼，不是 #2 時不切換；(b) 選 1 部有該語言音軌、沒有進度的片播放（`cmn-TW` 時可用 `entity-367ee1b6-…`，先確認沒有進度）；(c) 預期 log 印 `source=profile`；(d) 讀不到 #2 的語言時只記錄 `source`，不判 FAIL，驗收依據改成 `cargo test` 的 (a)～(f) 加命令列印出的 log 行，pm 判定時註明。IDENTITY-REFRESH 的重新登入由 lead 安排使用者。
- 2026-12-24 lead 排好最終 rc 的使用者操作（`wt/lead-build/rc0190-final-user-session.md`）：使用者只登入 1 次（`omniplay-rc login disney --from-browser`）。順序：最終 rc 出版 → qa 領租約開 browse → 通知 lead → 使用者登入 → qa 在同一個 browse 播 1 部，完成 DEF-DSN-NOPLAYBACK (1) → qa 每 20 分鐘開 browse 5 分鐘看 `refresh source=identity status=ok`，最多 4 小時，出現後再播 1 部，完成 DEF-DSN-IDENTITY-REFRESH (2)。(2) 最多要 4 小時，promote 可能因此延後。使用者不方便時 (1) (2) 延後，其他 9 個任務照常驗，pm 判定時註明。
- 2026-12-24 v0.19.0-rc.4 出版（`release/v0.19.0` 043bc511，報告 `docs/releases/v0.19.0-rc.4.md`，main f0673741）。6 個修正都已 pick，**rc.4 是最終 rc**。
  - qa：現在用 rc.4 正式驗收第 3 節的 11 個任務。報告寫 `**版本：** v0.19.0-rc.4`。先確認 `~/.local/bin/omniplay-rc` 指向 rc.4。
  - 使用者操作照 lead 的 `wt/lead-build/rc0190-final-user-session.md`：qa 領租約開 browse → 通知 lead → 使用者登入 1 次 → DEF-DSN-NOPLAYBACK (1) → DEF-DSN-IDENTITY-REFRESH (2)（每 20 分鐘開 browse 5 分鐘，最多 4 小時）。
  - DSN-AUDIO-PREF 照上面 lead 的做法 (a)～(d)。UX-NAV-GENRE 含 R2、R3：(8) 節目頁、電影頁的子類型（`navigationMenuCategories[].subGenres[]`），不播放。
  - X1-windows-play 由 win-lead 用 rc.4 實測，報告要有 rc.4 的版本行（lead 轉 win-lead；home 開視窗的驗收排在 17:00～22:00 以外）。
  - rc 報告的「只在 next.md」列有 DEF-DSN-NOPLAYBACK：release 分支上是 pick 單一 commit（c5a09d51），沒有 `Merge branch` 的訊息，所以合併紀錄比對不到。不影響 promote，next.md 不用改。
- 2026-12-24 promote 的前提多 1 項（lead #628）：TD-RELEASE-WIN-LEGACY（#647，py 第 1 個）合併到 main。rc.4 的 workflow 沒有 tag 觸發，沒有 Windows artifact，不合併時 promote 會停在 REQ-XPL-036 (3)。v0.19.0 不附 Windows 檔案，不出 rc.5。
- 2026-12-24 qa 用 rc.4 驗收（ab3fe5f4，`wt/lead-build/qa-rc0190-rc4-result.md`）。pm 判定 7 個 Done：DEF-HOME-UPDATEPAGE、UX-NAV-GENRE、TD-HOOK-RM-VAR、TD-VTT-TSMAP-LOG、UX-NOTIFY、DSN-AUDIO-PREF（照 lead 決定 (d)，`source=profile` 沒確認到不判 FAIL）、TD-DSN-REFRESH-LOG。
  - 判定保留 4 個（promote 前要補）：
    1. UX-DETAIL-ANIM：(6) 每格間隔，負載低時 qa 用 rc.4 重測。
    2. DEF-DSN-NOPLAYBACK：(1) browse 執行中重新登入後播放。使用者登入沒有成功，lead 重排。
    3. DEF-DSN-IDENTITY-REFRESH：第 1～5、7 點。和 2 同一次登入，lead 重排。
    4. X1-windows-play：win-lead 用 rc.4 在 home 實測（17:00～22:00 以外）。
  - promote 前還要：TD-RELEASE-WIN-LEGACY（#647，PR #650）合併、changelog 的 v0.19.0 段落（4 個都 Done 後 pm 寫）。
- 2026-12-24 lead 判讀（`wt/lead-build/rc0190-rc4-lead.md`）：DEF-DSN-NOPLAYBACK (1)、DEF-DSN-IDENTITY-REFRESH 第 1～5、7 點、UX-DETAIL-ANIM (6) 不擋 promote。pm 判定 Done 附例外，列在 changelog v0.19.0 的「未驗證的項目」。重測結果之後補在 qa 報告，不重出 rc。
  - changelog 的 v0.19.0 段落已寫入。
  - promote 只剩 2 項：X1-windows-play（win-lead 用 rc.4 驗收，22:00 以後或明天 17:00 前）、#650（TD-RELEASE-WIN-LEGACY）合併。2 項都好了 pm 通知 platform-merge promote。
- 2026-12-24 #650 已合併（05696e41）。`promote 0.19.0 --check`（`RELEASE_PUBLISH=0`）：`windows assets skipped: v0.19.0 predates tag-triggered CI`，`WAIT X1-windows-play backlog=Merged`。promote 只等 X1-windows-play。
- 2026-12-24 X1-windows-play rc.4 實機（win-lead，22:08）：部分通過。lead 裁定 (5) PASS（#534），sa 改 REQ-XPL-034 (5) 為「cookie 的值」（3adb58c6）。等補測 (1)、(2) 與 qa 的 (3) Linux 60 秒；(4)、(6) profiles 的處理等 lead。補齊後 pm 判定，再通知 platform-merge promote。
- 2026-12-24 qa 報告 0d8b9858：(3) 含 Linux 無 E123 PASS；(6) level 與 size PASS，profiles 不能判定；(1)(2)(4) 未測；(5) lead 已裁定 PASS（報告待改）。pm：還不能判定，等補測 (1)(2)(6) 與 lead 對 (4) 的決定（#534 留言）。
- 2026-12-24 qa a4dd33c2：(5) 改 PASS，3 個搜尋結果寫進報告與 #534。`NetflixId=` 字面筆數與 (6) profiles 由 win-lead 補測時交回。仍等 (1)(2)(6) 與 lead 對 (4) 的決定。
- 2026-12-24 lead（#534）：(6) 判 PASS（單元測試 `windows_client_values`、rc.4 CI）；(4) 列 v0.19.0 例外，補測 X1-WIN-SLEEP-TEST（#672，0.20.0），changelog「未驗證的項目」已加。X1-windows-play 只等 (1)、(2) 補測。
- 2026-12-24 X1-windows-play rc.4 補測（9eb4b098）：(1)(2)(3)(5) PASS，(6) 依 lead 判 PASS。pm 判定 Done，附 lead 的 2 個例外：(4) 睡眠（#672）、聲音（#529 之後驗）。changelog「未驗證的項目」已加聲音。通知 platform-merge promote v0.19.0。
- 2026-12-24 platform-merge promote v0.19.0（tag v0.19.0，043bc511，同 rc.4）。Release 只附 `omniplay-v0.19.0-x86_64-linux.tar.gz`，沒有 Windows 檔案（pm 用 `gh release view` 確認），REQ-XPL-036 (6) 成立。本版結束。
