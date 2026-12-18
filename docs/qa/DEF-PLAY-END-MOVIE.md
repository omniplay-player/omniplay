# qa 報告：DEF-PLAY-END-MOVIE

- **Issue／PR：** issue #278，PR #281（合併 commit `1a6dbb1`）
- **版本：** platform 合併時 build 的執行檔（`../wt/platform-merge`，HEAD `a04773e`，`src`、`Cargo.toml`、`Cargo.lock` 和 `1a6dbb1` 相同），複製到 qa 的 scratchpad。sha256 開頭 `a1a05e1e6de1aee3`，30784960 bytes（和 platform 的新執行檔大小相同）。
- **日期：** 2026-12-17 04:45～04:55
- **判定：** PASS

## 測試條件

- `browse --fake tests/fixtures/browse`（`git archive 1a6dbb1` 的假資料），經主 tree 的 `tools/headless.sh`。沒有送 Netflix 或 Disney+ 的請求。
- 每次用新的暫時 `HOME` 與 `XDG_*`，設 `OMNIPLAY_NO_AUDIO=1`。
- 電影：「紀錄片」排第 1 張（81065，`kind=movie`）。開頭腳本 `1:key=enter;3:click=4,0;5:key=enter;9:tap=1261,666`：選設定檔、開詳細頁、播放、點進度條跳到 883 s（Sintel 888 s，結尾前 5 秒）。
- 影集：「繼續觀看」第 1 張（81034，`kind=show`，bookmark 600 s）。
- load（1 分鐘值）：12.9～17.9。

## 驗收 1：REQ-UX-034 (1)～(4)

| 項目 | 腳本（開頭之後） | 結果 | 判定 |
|---|---|---|---|
| (1) 1 秒內出現播完畫面 | `16:shot` | `end of stream at 887.959s` 之後，`ended` 與 `post-play screen shown pos=887.959` 是同一個時間（`t=9.323`）。截圖是黑底，左上只有「← 返回瀏覽（Esc）」 | PASS |
| (2) 不操作 60 秒 | `16:shot`、`76:shot` | 2 張截圖逐位元組相同（`cmp`）。這段時間沒有 `playing id`，沒有 `page=details` | PASS |
| (3) 按「返回瀏覽」 | `77:tap=105,36` | `post-play screen left via=post-play-click shown_s=62.2`。`t=77.048 play end id=81065 via=post-play-click license released release_ms=6`，同一個時間 `page=details back from play id=81065`。79 秒的截圖是 81065 的詳細頁 | PASS |
| (4) 按 `Esc` | `16:key=escape` | `post-play screen left via=Esc shown_s=1.3`。`t=16.006 play end … via=Esc license released release_ms=6`，同一個時間 `page=details back from play id=81065`。18 秒的截圖是 81065 的詳細頁 | PASS |

- `ui` 的 `t=` 從播放開始算，`browse` 的 `t=` 從程式開始算。2 者差約 5.5 秒（例如 `ui t=71.531` 對 `browse t=77.048`）。
- 2 次返回都在 `license released` 的同一個時間回到詳細頁，小於 2 秒。

## 驗收 2：REQ-BRW-022 (1)～(3)

| 項目 | 腳本 | 結果 | 判定 |
|---|---|---|---|
| (1) 點第 2 集 | `3:click=0,0;6:tap=640,445` | 詳細頁的選集清單點「第 2 集：紙鳶」。`t=7.391 playing id=95034001`，點選後 1.4 秒開始，中間沒有確認畫面 | PASS |
| (2) 播 60 秒後點「返回」 | `66:tap=105,36` | `back via=button`。`t=66.058 play end id=95034001 via=button license released release_ms=9`，同一個時間 `page=details back from play id=81034`。`69:key=enter` 再播，`t=70.192` 開始，沒有 E123 | PASS |
| (3) 「繼續觀看」從 bookmark 開始 | `3:click=0,0;5:key=enter` | `play start position id=95034003 start_s=600 (bookmark)`，`t=5.494` 開始。`66:key=escape` 返回後再播，同樣 `start_s=600 (bookmark)` | PASS |

- 2 次影集的執行都有 `next: input seen (unattended count 0 -> 0)`。沒有播到片尾，所以沒有測自動換集。

## 驗收 3：播完畫面按 `Q`

- 腳本 `16:key=q`。`post-play screen left via=quit shown_s=1.1`，`t=16.006 play end id=81065 via=quit license released release_ms=5`，同一個時間 `quit via=Q (post-play screen)`。結束碼 0。

## 其他

- 6 次執行的結束碼都是 0，`panic` 0 行，`E123` 0 行。
- 驗收 4、5（單元測試、clippy、regress）：以 platform 的結果為準（`docs/test-reports/DEF-PLAY-END-MOVIE.md`：lib 720 passed，`summary pass=16 diff=0`，`load_max` 16.66）。qa 沒有重跑。

## 沒有驗證的項目

- 播完畫面按 `Enter` 與其他按鍵：驗收沒有要求。platform 的報告有結果。
- 影集最後一集播完回到詳細頁、影集自動換集：只看 platform 的報告與單元測試。
- 真實服務的播完行為：本任務只用假資料。

## 原始資料

- qa scratchpad 的 `pem/run.sh`、`pem/*.err`（本機，沒有 commit）。截圖寫完報告後刪除。

## v0.5.0-rc.1 重測

- **版本：** v0.5.0-rc.1（`0121c5a4`）
- **執行檔：** `~/.local/bin/omniplay-rc`（sha256 開頭 `af6eb69ae0a11b30`）
- **判定：** PASS
- **日期：** 2026-12-17 23:55～00:05
- **執行環境：** `browse --fake tests/fixtures/browse`（取自 `0121c5a4`），主 tree 的 `tools/headless.sh`。每次新的暫時 `HOME` 與 `XDG_*`，`OMNIPLAY_NO_AUDIO=1`。負載 load average 12～47（16 核）。
- **片子：** 電影 81065（「繼續觀看」第 4 張，`kind=movie`，bookmark 1140 s，Sintel 888 s）。開頭腳本 `2:key=enter;4:click=0,3;6:key=enter`，開始後約 1.5 秒播完。影集 81034（「繼續觀看」第 1 張，`kind=show`，bookmark 600 s）。
- **和 main 的 qa 報告不同的地方：** 電影改用 platform 的方法（bookmark 1140 s，直接播完），不點進度條。影集播放中的「返回」用 `[ui] layout` 的 `back=30,30..74,74`，點 `52,52`。

| 驗收項目 | 判定 | 證據 |
|---|---|---|
| 1 (1) 1 秒內出現播完畫面 | PASS | `end of stream at 887.959s` 之後，`t=1.500 ended` 與 `t=1.500 post-play screen shown pos=887.959` 同一個時間。截圖是黑底，左上只有「← 返回瀏覽（Esc）」 |
| 1 (2) 不操作 60 秒 | PASS | browse `t=12` 與 `t=72` 的 2 張截圖逐位元組相同（`cmp`）。這段時間沒有 `playing id`，沒有 `page=details` |
| 1 (3) 點「返回瀏覽」 | PASS | `73:tap=105,36`：`post-play screen left via=post-play-click shown_s=64.2`。`t=73.058 play end id=81065 via=post-play-click license released release_ms=9`，同一個時間 `page=details back from play id=81065`。76 秒的截圖是 81065 的詳細頁 |
| 1 (4) 按 `Esc` | PASS | `post-play screen left via=Esc shown_s=4.0`。`t=12.007 play end id=81065 via=Esc license released release_ms=7`，同一個時間 `page=details back from play id=81065`。14 秒的截圖是 81065 的詳細頁 |
| 2 (1) 點第 2 集 | PASS | 詳細頁的焦點在第 4 集（`play pick season=1 episode=4 ... resume=true`），上鍵 2 次到「第 2 集：紙鳶」，`Enter`。`t=9.000 play request id=95034001`，`t=10.303 playing id=95034001`，中間沒有確認畫面 |
| 2 (2) 播 60 秒後點「返回」 | PASS | `69:tap=52,52`：`back via=button`，`t=69.047 play end id=95034001 via=button license released release_ms=5`，同一個時間 `page=details back from play id=81034`。`72:key=enter` 再播，`t=72.946 playing id=95034001`，沒有 E123 |
| 2 (3) 「繼續觀看」從 bookmark 開始 | PASS | `play start position id=95034003 start_s=600 (bookmark)`，`start position=600 ok`。`Esc` 返回（`t=66.032 play end ... license released`）後再播，同樣 `start_s=600 (bookmark)` |
| 3 播完畫面按 `Q` | PASS | `post-play screen left via=quit shown_s=3.4`，`t=12.006 play end id=81065 via=quit license released release_ms=5`，同一個時間 `quit via=Q (post-play screen)`。結束碼 0 |
| 4 單元測試 | PASS | 引用 rc 的 `cargo test`（`docs/releases/v0.5.0-rc.1.log`）：`ui::tests::end_of_title`、`ui::tests::post_play_keys`、`browse::tests::post_play_back_to_details`、`player_next::tests::next_at_the_end`，都是 ok |
| log | PASS | 7 次執行，結束碼都是 0。`panic` 0 行，`E123` 0 行 |

- 第 1 次的 2 (2) 用 main qa 報告的 `tap=105,36`。播放中這個位置不是按鈕（`back=30,30..74,74`），沒有返回。`72:key=enter` 也沒有作用，到 `80:key=escape` 才返回（`back via=Esc`，`license released`）。這是腳本座標的問題，不是程式的問題。播完畫面的「返回瀏覽」在 `105,36` 可以點（1 (3)）。
- REQ-BRW-022 (4)：本節的 1 (1)～(3) 是它的 3 個條件，都是 PASS。
  - 1 秒內出現播完畫面。
  - 60 秒後仍停在播完畫面。
  - 按「返回瀏覽」回到同一個詳細頁。
  - UX-PLAYFLOW 的 rc 報告引用本節。

## v0.5.0-rc.2

- **版本：** v0.5.0-rc.2（`a5726faa`）
- **執行檔：** `~/.local/bin/omniplay-rc`（sha256 開頭 `06c2093d36dfa860`）
- **判定：** 引用 v0.5.0-rc.1 的結果（上一節）。
- **日期：** 2026-12-18
- **理由：** rc.1 到 rc.2 只多 1 個 commit `a5726faa`（DEF-NAVBAR-HIGHLIGHT）。它只改 `src/browse.rs`（1 行）與 `src/browse_home.rs`（詳細頁的導覽列反白）。本任務的驗收不含導覽列反白，所以沒有重跑。
- **rc.2 的 `cargo test`：** `docs/releases/v0.5.0-rc.2.log`，lib `812 passed; 0 failed; 4 ignored`，`omniplay` 執行檔 24 passed。

## v0.5.0-rc.3

- **版本：** v0.5.0-rc.3（`d5867fa3`）
- **執行檔：** `~/.local/bin/omniplay-rc`（sha256 開頭 `d65df4a29211b955`）
- **判定：** 引用上一節 v0.5.0-rc.2 的結果。
- **日期：** 2026-12-18
- **理由：** rc.2 到 rc.3 只多 1 個 commit `d5867fa3`（DEF-BACK-SHRINK）。它只改 `src/ui.rs`（視窗最大化時不拖動）與 `docs/usage.md`（1 行）。照 `handoff/RC-v0.5.0-pm.md` 第 12 節，沒有重跑。
- **rc.3 的 `cargo test`：** `docs/releases/v0.5.0-rc.3.log`，lib `813 passed; 0 failed; 4 ignored`，`omniplay` 執行檔 24 passed。
