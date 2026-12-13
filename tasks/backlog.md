# Backlog

維護者：pm。里程碑定義見 `docs/gui/plan.md`。交接單在 `handoff/<ID>.md`。

狀態值依 AGENTS.md 流程：任務 `Pending → In Progress → Merged → Done`，qa 實測失敗時 `Redo`。Merged 表示已合併、等 qa 報告（`docs/qa/<ID>.md`）；pm 讀 qa 報告後判定 Done 或 Redo。缺陷另用 Investigating，待確認用 Open、Done。

目標版本欄：該項預定出貨的版號線，對照 `docs/releases/next.md`。`—` 表示不出貨或不適用。版本欄放在狀態欄之後，因為 `tools/release.py` 從第 3 欄讀狀態，不要調整欄位順序。

REQ 欄對照 `docs/requirements/player.md`（REQ-PLAY）與 `docs/requirements/browse.md`（REQ-BRW）。第一個編號寫全名，後面的編號省略前綴。`—` 表示沒有對應的 REQ。

## 任務

| ID | 說明 | 狀態 | 負責 | REQ | 目標版本 | 備註 |
|---|---|---|---|---|---|---|
| G0 | 改成 library + 兩個執行檔（`nfplay`、`nfview`），CLI 行為不變 | Done | lead | — | — | commit 63c956f、c791a76 |
| G2-AUDIO | G1 + G2：AAC 解碼成 f32 PCM、cpal 輸出與音訊時鐘（`nfview test-audio`） | Merged | swe-1 | —（技術驗收，REQ-PLAY-013 前提） | 0.1.0 | 合併 a3c267e（分支 864db8e）。review PASS，見 `handoff/G2-AUDIO-review.md`。測試報告 `docs/test-reports/G2-AUDIO.md`（57f0444，已 push）。qa 報告 `docs/qa/G2-AUDIO.md`（main e38b31b，不是 rc）：條件 2～5 PASS，條件 1「聽得到聲音」未驗證（qa 不能聽，只有 PipeWire stream 正常、RMS 0.0372 的間接證據）。pm 判定：維持 Merged，等使用者用主 tree 執行 `./target/release/nfview test-audio 20` 親耳確認後判定 Done。出 rc 後 qa 仍要用 `nfview-rc` 重測。驗收：20 秒片段 PCM 與音軌差 0 frame，完整 888 s 差 512 frames，時鐘最大誤差 10.6 ms。AudioOut 限幅移到 G3-SYNC。含 G1。`src/audio.rs` 由 lead 先寫（16a4639），本任務實跑驗證。時鐘誤差 < 50 ms 是元件層技術驗收，由 lead 擁有，不另立 REQ |
| G3-VIDEO | G3 前半：wgpu 顯示 CDM 解碼畫面，依單調時鐘照 fps 播放（`nfview test-video`） | Done | swe-2 | REQ-PLAY-042、110、111、112 | 0.1.0 | review FAIL，退回 swe-2（lead 決定 9）：`test_video.rs:205` 第一張畫面前解碼失敗時視窗不關閉；必修 3 項見 `handoff/G3-VIDEO.md` 文末（含結束碼、ureq 讀取逾時）。swe-2 已完成 3 項必修（commit 8326d0c），第 2 輪 review PASS，合併 73d150d，測試報告 `docs/test-reports/G3-VIDEO.md`（ec56866），qa（`docs/qa/G3-VIDEO.md`，main a963499）：條件 1～3、5 PASS（dropped=0，avg_fps 24.00，CPU 30.8%）；條件 4 PSS 平均 295 MiB，超過交接單中間目標 250 MiB，判 FAIL。pm 判定 Done，不 Redo：lead 決定 8 已把 250 MiB 定為中間目標，正式關卡是 G3-SYNC 的 REQ-PLAY-100（300 MiB，含音訊），PSS 對策已列在 G3-SYNC 設計決定 11。出 rc 後要用 `nfview-rc` 重測。PSS 實測約 290 MiB，超過交接單中間目標 250 MiB，不擋合併（lead 決定 8）。不含影音同步 |
| G3-SYNC | G3 後半：畫面依音訊時鐘同步；第一次效能量測，對照 spec 目標表 | Merged | swe-5 | REQ-PLAY-013、083、100、102、103、110、111、112、123、124 | 0.1.0 | swe-5 完成（24b7feb），review PASS（`handoff/G3-SYNC-review.md`），合併 622323e，測試報告 `docs/test-reports/G3-SYNC.md`（ae3e91a，已 push；cargo test 32 passed），qa（`docs/qa/G3-SYNC.md`，main ae3e91a）：條件 2～13 PASS（同步 p95 0.5 ms、丟棄 0、CPU 27.5%、PSS 278 MiB、peak 限幅 1.000）。條件 1「聽得到聲音」與影音對齊未驗證：qa 不能聽，`pts − clock` 量不到時鐘原點錯誤（例如 AAC priming）。pm 判定：維持 Merged，等使用者用主 tree 執行 `./target/release/nfview test-play 60`，用眼睛與耳朵確認有聲音、口型與聲音對齊，再判定 Done。出 rc 後要用 `nfview-rc` 重測。review 建議分配到 G5、G6、G7。REQ-PLAY-100 第一次量測通過：CPU 27.5%、PSS 276 MiB（上限 40%、300 MiB）；同步 p95 0.5 ms，丟棄 0 張。lead 同意 3 項偏差（畫面通道 7 張 + View 1 張 = 8 張；`test_audio` 時鐘誤差 10.6 → 0.6 ms；佇列計數持鎖）。約 60 MiB 的 anon 區塊是 libwidevinecdm.so 的 `.bss`（59 MiB），播放器端不能減少。123、124 依 lead 決定 2 收入。含 AudioOut callback 限幅。已知限制移到 G6、G7（lead 決定 14） |
| G4-SUBS | G4 前半：WebVTT 解析與依時間取字幕（`src/subs.rs`） | Done | swe-3 | REQ-PLAY-053、054 | 0.1.0 | 合併 6952653，測試報告 `docs/test-reports/G4-SUBS.md`（834a380）。cargo test 25 passed。qa PASS，見 `docs/qa/G4-SUBS.md`（10 種語言實測）。只涵蓋解析部分。審查有 7 項不擋合併的建議，見 `handoff/G4-SUBS-review.md` |
| G4-RENDER | G4 後半：字幕繪製 | Done | swe-4 | REQ-PLAY-053、054、055 | 0.1.0 | swe-4 完成（512309d），review PASS（`handoff/G4-RENDER-review.md`），合併 1d1424a，測試報告 `docs/test-reports/G4-RENDER.md`（a38ac14，已 push；cargo test 32 passed），qa PASS（`docs/qa/G4-RENDER.md`，main a38ac14）：條件 1～6 全部通過，字幕時間最大誤差 4.5 ms，字幕不變時 CPU 0.1%。pm 判定 Done。出 rc 後要用 `nfview-rc` 重測。字幕時間誤差全部 < 1 ms（目標 100 ms），13 種樣式截圖正常，CPU 0.1%，32 個測試通過。新增自寫測試字幕 `tests/fixtures/subs/zh-Hant.vtt`，053、054 的中文部分用這個檔驗收。字型記憶體約 40 MB 的問題由 G4-FONTMEM 處理 |
| G4-FONTMEM | 字型記憶體：用 `libc::mmap` 映射 Noto Sans CJK `.ttc`，經 `FontData::from_blob` 交給 egui，不再整個讀進 heap（約 40 MB） | Done | swe-6 | REQ-PLAY-100、054 | 0.1.0 | lead 決定 14（review 建議 A，不新增套件）。G3-SYNC 已是 PSS 276 MiB，G5 把字幕接進 test-play 後估計約 316 MiB，超過 REQ-PLAY-100 的 300 MiB。同時修 G4-RENDER review 建議 1（`%{index} & 0xFFFF`，可變字型的 Bold 會讓 epaint panic）、建議 2（堆疊後夾回影片區域）、建議 3（測試指令參數 `is_finite`）。lead 決定 15：派給 swe-6（swe-4 的 tab 已關閉，編號不重用）。交接單 `handoff/G4-FONTMEM.md`（7a5779d），worktree `wt/G4-FONTMEM-swe-6`（基底 79be28f），pane w1A:pR。驗收重點：同一指令改前改後 `pss_avg` 至少少 25 MiB。swe-6 完成（ddbec33）：PSS 157 → 127／120 MiB（少 30～37 MiB），兩個 `.ttc` 映射合計 Pss 876 kB，35 個測試通過。review PASS（`handoff/G4-FONTMEM-review.md`），合併 68f8682，測試報告 `docs/test-reports/G4-FONTMEM.md`（76a97db，已 push；cargo test 35 passed），qa PASS（`docs/qa/G4-FONTMEM.md`，main 76a97db）：條件 1～7 全部通過，PSS 157 → 120 MiB（少 37 MiB），樣式不變，35 個測試通過，`inf`、`nan` 參數不 panic。pm 判定 Done。出 rc 後要用 `nfview-rc` 重測 |
| G5 | `ui`：控制列、快捷鍵、全螢幕、字幕與音軌選單 | In Progress | swe-7 | REQ-PLAY-002、010～012、030～033、040、041、043、050～052、062、070、071、115 | 0.1.0 | 依賴 G3-SYNC、G4-RENDER（把字幕接進 `test-play`）、G4-FONTMEM（lead 決定 14：G5 等 G3-SYNC 與 G4-FONTMEM 合併後派）。交接單 `handoff/G5.md`，已派給 swe-7（lead 決定 18；pane w1A:pT，worktree `wt/G5-swe-7`；main 2e15adf 先建 `ui` 模組空檔）。範圍（lead 決定 17）：音軌選單只做 062（Sintel 單一音軌），060、061 與 Angel One 移到 G6；070 的左右方向鍵（跳 10 秒）在 G6 驗收；字幕預設語言用 `--sub-lang` 與環境變數 `NFVIEW_SUB_LANG`，不做設定檔；外部字幕檔參數 `--subs <檔案>`，052「字幕是正體中文」用 `nfview test-play --subs tests/fixtures/subs/zh-Hant.vtt` 驗收。含 G3-SYNC review 建議（lead 決定 16）：`testcontent::license` 加逾時（關窗後 join 可能永久等待）；畫面最多 9 張（通道 7 + View 1 + CDM pending 1），`FRAME_CHAN` 改 6 或把 `pending` 算進計數（REQ-PLAY-103）；`clock()` 保持單調（加暫停會動到時鐘）。swe-7 完成（7a44eeb、438f10d），review 中（`handoff/G5-review.md`，nf-review-7）。效能：控制列顯示時 CPU 34.2%、PSS 276 MiB；全螢幕隱藏時 CPU 27.2%、PSS 283 MiB。lead 同意的偏差（決定 19）：單擊等待 180 ms（REQ-PLAY-011 要求 200 ms 內）；字幕預先下載（只限測試內容）；字幕按鈕固定寬度；控制列只在全螢幕自動隱藏；`NFVIEW_UI_LAYOUT` |
| G6 | 跳轉：sidx 索引、Range 下載、`ResetDecoder` | Pending | | REQ-PLAY-014、020～024、060、061、070、081、082 | 0.2.0 | 驗收：任意位置跳轉後 1 秒內恢復播放。含 G3-SYNC 已知限制（lead 決定 14）：音軌先結束或 cpal 失效時，時鐘停住（與 REQ-PLAY-014 片尾一起處理）。含 G3-SYNC review 建議（lead 決定 16）：cpal 一直沒有 callback 時畫面停住；解碼錯誤後沒有 `ResetDecoder`。含 lead 決定 17 從 G5 移來的範圍：060、061 切換音軌（需要 sidx 與 Range 下載，從目前位置下載另一條音軌），在 `src/testcontent.rs` 加 Angel One（音軌 en es fr it de）驗收；070 的左右方向鍵（跳 10 秒）。 |
| G7 | 接 Netflix：登入、manifest、license、release、E123 重試；第二次效能量測（Netflix 1080p） | Pending | | REQ-PLAY-001、080、084、090～092、101、113、114 | 0.2.0 | Netflix 實測只由 lead／qa 執行。含 DEF-CTRLC-UAF 的 Netflix 驗收條件 1、2，與 DEF-EXIT-SEGV 的驗收條件 2（Netflix 按 q 結束，印出 `license released`）。含 DEF-CTRLC-UAF review 建議 2（lead 決定 10）：ctrlc handler 在 `play` 才安裝，`spawn_cdm` 取得 license 後到安裝前按 Ctrl-C 會直接結束，license 沒有釋放，可能 E123。含 DEF-CDM-EARLY-DESTROY 影響的 license 失敗與 E123 重試路徑。含 G3-SYNC 已知限制（lead 決定 14）：elst 沒有解析，用 Netflix 串流確認；license 請求沒有逾時。含 G3-SYNC review 建議（lead 決定 16）：elst 與 AAC priming（21～44 ms）的原點對齊；換 Netflix 串流後重新量每條串流記憶體中的 fragment 數與 PSS。含 G5 偏差（lead 決定 19）：字幕改成只預先下載預設語言與最近用過的語言（G5 對測試內容全部預先下載）。Netflix 量測 CPU 超過 40% 時，提前處理 TD-UI-REPAINT |
| B0 | 研究目錄 API，寫成 `docs/catalog/api.md` | Pending | | REQ-BRW-001 | 0.3.0 | 參考 plugin.video.netflix。B1～B4 依 B0 結論決定可行性 |
| B1 | `catalog`：取得首頁清單、詳細資料、季與集、海報、搜尋、繼續觀看 | Pending | | REQ-BRW-002、003 | 0.3.0 | 依賴 B0。B0 判定不可行的項目，pm 依結論刪除或修改對應 REQ-BRW |
| B2 | 海報下載、解碼、磁碟快取、記憶體上限 | Pending | | REQ-BRW-040～043、060、071 | 0.3.0 | 依賴 B1 |
| B3 | 首頁、詳細頁、選集、搜尋頁 | Pending | | REQ-BRW-004、010～012、020～022、030～032、061、062、072 | 0.3.0 | 依賴 B1、B2、G5 |
| B4 | 觀看進度回報（MSL events） | Pending | | REQ-BRW-023、050～052、070 | 0.3.0 | 驗收：網頁版「繼續觀看」位置正確 |

## 缺陷

| ID | 說明 | 狀態 | 負責 | REQ | 目標版本 | 備註 |
|---|---|---|---|---|---|---|
| DEF-EXIT-SEGV | `nfplay test-play` 播完或按 q 結束時 SIGSEGV，留下 core dump | Done | triage | REQ-PLAY-090 | 0.1.0 | 合併 d5f7a99（修正 commit 9a25925），review PASS（`handoff/DEF-EXIT-SEGV-review.md`）。測試報告 `docs/test-reports/DEF-EXIT-SEGV.md`（2e144ee，已 push）。qa（`docs/qa/DEF-EXIT-SEGV.md`，main a963499）：條件 1 PASS（vo=gpu 播完 5 次、按 q 5 次，都 exit 0，沒有新 core）；條件 2（Netflix 按 q 結束）未測。pm 判定 Done：v0.1.0 依條件 1 判定，條件 2 移到 G7 驗收。出 rc 後要用 `nfplay-rc` 重測條件 1。license release 不受影響，但 GUI 結束流程會不可靠 |
| DEF-CTRLC-UAF | `nfplay` 的 ctrlc handler 在 `mpv_terminate_destroy` 後仍使用 mpv handle（use-after-free） | Done | triage | — | 0.1.0 | triage 已重現（`MALLOC_PERTURB_=165` 時 3 次 SIGSEGV），修正 commit 6bdd8b7（只改 `src/player.rs`），review PASS（`handoff/DEF-CTRLC-UAF-review.md`），合併 5f0e890，測試報告 `docs/test-reports/DEF-CTRLC-UAF.md`（0b2a947，已 push），qa（`docs/qa/DEF-CTRLC-UAF.md`，main a963499）：條件 3 PASS（3 次 exit 130，沒有新 core）；條件 1、2 要 Netflix，未測。pm 判定 Done：v0.1.0 依條件 3 判定，條件 1、2 移到 G7 驗收。出 rc 後要用 `nfplay-rc` 重測條件 3。review 建議 2 併入 G7，建議 1、3 不處理（lead 決定 10）。目標版本依 lead 決定 9 改為 0.1.0：切線前合併就會在 release 分支上。只影響 nfplay CLI。v0.1.0 的 Done 依驗收條件 3 判定（release 期間連按 2 次 Ctrl-C，exit 130，沒有 core，用 test-play 測）；Netflix 條件 1、2 併入 G7 驗收 |
| DEF-CDM-EARLY-DESTROY | license 失敗後立刻 drop `Cdm` 時 SIGSEGV（3 次 rc=139） | Done | triage | — | 0.1.0 | lead 決定 10、11。交接單 `handoff/DEF-CDM-EARLY-DESTROY.md`。根因：`Drop for Cdm` 後 `dlclose` 卸載 libwidevinecdm.so，CDM 內部執行緒在 Destroy 後還活約 0.5–1 秒。修正 commit 210675a（只改 `src/cdm.rs`，函式庫每個程序只載入一次、不 `dlclose`），迴歸測試 `examples/early_destroy.rs` 補進同一分支。review PASS（`handoff/DEF-CDM-EARLY-DESTROY-review.md`），合併 995d6d0（含迴歸測試 8c22a05），測試報告 `docs/test-reports/DEF-CDM-EARLY-DESTROY.md`（a963499，已 push），qa PASS（`docs/qa/DEF-CDM-EARLY-DESTROY.md`，main a963499）：條件 1～3 全部通過。pm 判定 Done。出 rc 後要用 rc 執行檔重測。合併後 qa 驗收條件 1、3；條件 2（改壞 license URL 的 `nfview test-video`，rc=1 不是 139）在主 tree 暫時修改驗證，不 commit。剩餘風險（Destroy 後 1 秒內程序結束）lead 接受。影響 G3-SYNC 與 nfplay 的 setup 失敗路徑，以及 G7 的 license 失敗與 E123 重試路徑。不擋 G3-VIDEO 合併 |
| DEF-X11-FS-POS | X11（XWayland）離開全螢幕時視窗下移 28 px（winit 0.30）。原生 Wayland 正常 | Pending | | REQ-PLAY-041 | 0.2.0 | lead 決定 19：G5 的已知限制，優先度低，目標 0.2.0 以後 |

## 技術債

| ID | 說明 | 狀態 | 負責 | REQ | 目標版本 | 備註 |
|---|---|---|---|---|---|---|
| TD-FRAGSAMPLE-DUR | `mp4::FragSample` 加 `dur` 欄位，刪除 `test_audio.rs` 自己寫的 trun 解析 | Pending | | — | 0.2.0 | 併入 G6 一起做（跳轉需要樣本時長）。來源：G2-AUDIO Reply |
| TD-UI-REPAINT | 控制列只在時間文字或輸入改變時重畫，影片用獨立的 paint callback | Pending | | REQ-PLAY-100、101 | 0.2.0 | lead 決定 19：G5 控制列顯示時 CPU 多約 7 個百分點（34.2% 對 27.2%），因為每張畫面都重畫控制列。G7 的 Netflix 量測超過 40% 時提前處理 |

## 待確認

| ID | 說明 | 狀態 | 負責 | REQ | 目標版本 | 備註 |
|---|---|---|---|---|---|---|
| Q-VTT-TSMAP | Netflix `webvtt-lssdh-ios8` 是否需要套用 `X-TIMESTAMP-MAP` 偏移 | Open | qa | REQ-PLAY-053 | 0.2.0 | G7 時實測。G4-SUBS 目前不套用偏移 |
| Q-CACHE-DIR | 海報快取目錄：建議 `~/.cache/nfview/posters/`，並修改 REQ-PLAY-113 允許該目錄 | Done | lead | REQ-BRW-041、REQ-PLAY-113 | — | lead 決定 3：用 `$XDG_CACHE_HOME/nfview/posters/`（未設定時 `~/.cache/nfview/posters/`）。REQ-PLAY-113 改成允許 3 個目錄（另含 CDM 憑證 `$XDG_DATA_HOME/nfplay/cdm/`），spec 已改（c28203e），REQ 已改（9264e62） |
| Q-BRW-LIMITS | 上限數值：磁碟快取 200 MiB、海報記憶體 64 MiB、閒置 CPU 5% 是 sa 提議值，spec 沒有規定 | Done | lead | REQ-BRW-042、043、061 | — | lead 決定 3：同意提議值。B2 實測後不合理再由 lead 調整 |
| Q-BRW-CMD | `nfview browse` 指令名稱暫定 | Done | lead | REQ-BRW-010 | — | lead 決定 3：定案 `nfview browse`、`nfview play <網址或 id>`、`nfview test-play`。需求文件已移除「暫定」字樣（9264e62） |
