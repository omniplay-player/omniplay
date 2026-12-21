# qa 報告：PLAY-NEXT-AUDIO

- **Issue：** #309
- **說明：** 合併時沒有 qa 報告。本檔從 v0.5.0-rc.1 的 rc 重測開始。

## v0.5.0-rc.1 重測

- **版本：** v0.5.0-rc.1（`0121c5a4`）
- **執行檔：** `~/.local/bin/omniplay-rc`（sha256 開頭 `af6eb69ae0a11b30`）
- **判定：** PASS（不用帳號的範圍，帳號實測另記）
- **日期：** 2026-12-17 23:50～23:52
- **執行環境：** 暫時的 `HOME` 與 3 個 XDG 變數。主 tree 的 `tools/headless.sh`，`NFVIEW_AUDIO_STATS=1`，不設 `OMNIPLAY_NO_AUDIO`（聲音送到 nfnull）。`browse --fake tests/fixtures/browse`（取自 `0121c5a4`）。「音軌測試影集」（`titles-next-audio.json`，每集播 Angel One）。負載 load average 12～47（16 核）。
- **方法：** 選設定檔 #1。`key=slash`、`text=音軌` 搜尋，`Enter` 2 次開詳細頁，`Enter` 播第 1 集。播放中 `key=a` 開面板，`arrowleft` 移到音軌欄，`arrowdown` 2 次，`Enter`。再開面板，字幕欄 `arrowdown`、`Enter`（nl）。之後 `N` 換到第 2 集，第 2 集等倒數結束換到第 3 集，第 3 集用 `e`、下鍵、`Enter` 換到第 4 集。
- **帳號實測，qa 另做：** 驗收 4（REQ-PLAY-063 (3)，Netflix 與 Disney+ 各 1 部影集）。

| 驗收項目 | 判定 | 證據 |
|---|---|---|
| 1：單元測試 | PASS | 引用 rc 的 `cargo test`（`docs/releases/v0.5.0-rc.1.log`）：`player_next::tests::next_audio_default_format`、`next_audio_missing_language`、`next_audio_other_order`、`next_audio_same_kind`、`next_audio_same_language`、`next_subs_language`、`next_subs_off`、`next_subs_win_over_sub_lang`、`next_tracks_line`、`browse::tests::carry_audio_first`、`browse::tests::fake_content_field`，11 個都是 ok |
| 2：第 1 集換軌 | PASS | `play pick season=1 episode=1 id=89000301`。`audio menu: en es fr it de`。換軌前 stats `track=en`。`audio track=fr via=menu pos=5.537`，`subtitles=nl via=menu-key` |
| 2：`N` 換到第 2 集 | PASS | `next: play episode=2 via=N`，`next carry audio=fr subs=nl`，`audio menu: fr en es it de`，`next tracks audio=fr audio_match=yes subs=nl subs_match=yes`。第 1 行 stats `t=1.933 ... rms_src=-30.6 ... track=fr`，這一集 25 行 stats 都是 `track=fr` |
| 2：倒數結束換到第 3 集 | PASS | `next: countdown start pos=20.000 credits=20 secs=5`，`next: play episode=3 via=countdown`。`next tracks audio=fr audio_match=yes subs=nl subs_match=yes`。這一集 8 行 stats 都是 `track=fr`，`t=4.901 ... rms_src=-33.3` |
| 2：選集面板換到第 4 集 | PASS | `next: panel open via=key ... current=3`，`next: play episode=4 via=panel-key`。`next tracks audio=fr audio_match=yes subs=nl subs_match=yes`。這一集 5 行 stats 都是 `track=fr`，`t=4.453 ... rms_src=-29.7` |
| 2：字幕 | PASS | 第 2～4 集都是 `subtitles=nl via=next`，`subtitles=nl shown cues=26` |
| license | PASS | 4 集都有 `play end ... license released` |
| log | PASS | 1 次執行，結束碼 0。`panic` 0 行 |

- 換的音軌是 fr（音軌欄下鍵 2 次）。platform 合併時換的是 es。

## v0.5.0-rc.2

- **版本：** v0.5.0-rc.2（`a5726faa`）
- **執行檔：** `~/.local/bin/omniplay-rc`（sha256 開頭 `06c2093d36dfa860`）
- **判定：** 引用 v0.5.0-rc.1 的結果（上一節）。
- **日期：** 2026-12-18
- **理由：** rc.1 到 rc.2 只多 1 個 commit `a5726faa`（DEF-NAVBAR-HIGHLIGHT）。它只改 `src/browse.rs`（1 行）與 `src/browse_home.rs`（詳細頁的導覽列反白）。本任務的驗收不含導覽列反白，所以沒有重跑。
- **rc.2 的 `cargo test`：** `docs/releases/v0.5.0-rc.2.log`，lib `812 passed; 0 failed; 4 ignored`，`omniplay` 執行檔 24 passed。

### 帳號實測（2026-12-18，租約 NF-ACCT-1218）

- **執行檔：** `~/.local/bin/omniplay-rc`（v0.5.0-rc.2，sha256 開頭 `06c2093d36dfa860`）。
- **播放：** 18:28～18:30，1 次。`tools/nflease.py run -- tools/headless.sh omniplay-rc browse`，聲音送到 `headless.sh` 的無聲裝置 `nfnull`。設 `NFVIEW_AUDIO_STATS=1` 與 `NFVIEW_UI_LAYOUT=1`。
- **腳本：** 搜尋「愛情怎麼翻譯」，開詳細頁（`page=details open id=81697769`），按 `Enter` 播放接著看的集：第 9 集 `81697783`，從 bookmark 95 秒開始。第 38 秒用面板把音軌換成英語。第 47.5 秒點進度列的 92% 位置，讓片尾倒數自動換到第 10 集 `81697784`。第 10 集播約 60 秒後按 `Q`。
- **license：** `license ok` 2 次，2 集都有 `license released`（`release_ms` 338 與 479）。E123 0 行，`panic` 0 行。
- **第 1 次（18:20）不算數：** 設了 `OMNIPLAY_NO_AUDIO=1`，程式略過換音軌（`audio track=英語 via=menu ignored (no audio)`）。點進度列的座標是舊版面的位置，沒有換集。license 有釋放。
- **判定：** 驗收 4 的 Netflix 部分 PASS。Disney+ 部分待 Disney+ 租約。

| 項目 | 判定 | 證據 |
|---|---|---|
| 第 1 集換音軌 | PASS | `audio menu: 韓語 [原始] 國語 日語 英語`。`t=12.613 audio track=英語 via=menu pos=105.508`，`audio switch done track=英語 ... resume_ms=1000` |
| 換集 | PASS | `next: countdown start pos=3666.199 credits=3651 secs=5`，`next: play episode=10 via=countdown` |
| 下一集沿用音軌 | PASS | `next carry audio=en subs=zh-Hant`，`next tracks audio=en audio_match=yes subs=zh-Hant subs_match=yes`。第 10 集的第 1 個有聲音的 `stats` 是 `t=11.705 ... rms_src=-39.8 track=英語` |

- 計畫是按 `N` 換集。這次用片尾倒數換集，同一次也驗 DEF-NEXT-START-POS。2 種換集都走 `play next`。

## v0.5.0-rc.3

- **版本：** v0.5.0-rc.3（`d5867fa3`）
- **執行檔：** `~/.local/bin/omniplay-rc`（sha256 開頭 `d65df4a29211b955`）
- **判定：** 引用上一節 v0.5.0-rc.2 的結果。
- **日期：** 2026-12-18
- **理由：** rc.2 到 rc.3 只多 1 個 commit `d5867fa3`（DEF-BACK-SHRINK）。它只改 `src/ui.rs`（視窗最大化時不拖動）與 `docs/usage.md`（1 行）。照 `handoff/RC-v0.5.0-pm.md` 第 12 節，沒有重跑。
- **rc.3 的 `cargo test`：** `docs/releases/v0.5.0-rc.3.log`，lib `813 passed; 0 failed; 4 ignored`，`omniplay` 執行檔 24 passed。
- **Disney+ 帳號實測：** 見下面。

### Disney+ 帳號實測（2026-12-21）

- **判定：** 驗收 4 的 Disney+ 部分 PASS。Netflix 部分引用上面 NF-ACCT-1218 的結果（PASS），沒有重跑。驗收 4 全部 PASS。
- **租約：** RC-v0.5.0-DSN（第 2 次，lead 發，10:05～12:35）。10:21 歸還。
- **執行檔：** `~/.local/bin/omniplay-rc`（v0.5.0-rc.3，sha256 開頭 `d65df4a29211b955`）。
- **方式：** 用 `tools/nflease.py run --service disney` 開 `browse` 3 次（10:07、10:13、10:19，每次之間等 300 秒）。指令加主 tree 的 `tools/headless.sh`，聲音送到它的無聲裝置。設 `NFVIEW_UI_LAYOUT=1`。帳號畫面不截圖。
- **使用者的程序：** 每次開始前看使用者 browse 的 log 最後幾行。3 次都在 Netflix 首頁，沒有播 Disney+。沒有結束使用者的程序。
- **腳本（第 3 次）：** 搜尋後開影集 `entity-5b4ab988-e3a7-4750-a11a-9aa3d65f8cfe`，`Enter` 播第 1 集。第 48 秒用面板把音軌換成第 3 個，第 62 秒按 `N` 換到第 2 集，第 80 秒按 `Q`。設 `NFVIEW_AUDIO_STATS=1`，不設 `OMNIPLAY_NO_AUDIO`。

| 項目 | 判定 | 證據 |
|---|---|---|
| 第 1 集換音軌 | PASS | `play pick season=1 episode=1 id=69fc4afc-de6a-4328-8676-c77dba377906`。`audio menu: Czech English French German ...`。`t=10.643 audio track=French via=menu pos=9.162`，`audio switch done track=French ... resume_ms=1000`。stats：換前 `track=Czech`，`t=10.516 ... rms_src=-21.9 ... track=French` |
| 換集 | PASS | `next: play episode=2 via=N`，`play end ... via=next license released`，`play request id=b737dadc-7438-4b1f-a0a0-2081a8ede30d` |
| 下一集沿用音軌與字幕 | PASS | `next carry audio=fr-FR subs=zh-Hant`，`audio menu: French Czech English ...`，`next tracks audio=fr-FR audio_match=yes subs=zh-Hant subs_match=yes`，`subtitles=zh-Hant via=next`。第 2 集第 1 行有聲音的 stats：`t=0.698 ... rms_src=-24.4 ... track=French` |
| license | PASS | 2 集都有 `play end ... license released`（`release_ms` 8 與 25）。`E123`、`Quota`、`LEASE WARN` 0 行，`panic` 0 行，結束碼 0 |

- 第 1 集的預設音軌是 Czech（選單的第 1 個）。
- `[disney] progress playbackStarted sent` 與 `playbackEnded sent` 有印，沒有 HTTP 400 的行。
