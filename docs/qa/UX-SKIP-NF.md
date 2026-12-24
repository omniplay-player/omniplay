# qa 報告：UX-SKIP-NF

- **Issue：** #619（PR #622）
- **合併 commit：** `53810fce`（0.20.0）。測試報告 `docs/test-reports/UX-SKIP-NF.md`。
- **執行檔：** main `055044a4`，用 `git archive` 取出後 build。
- **日期：** 2026-12-24
- **判定：** PASS。Netflix 的片頭從 manifest 取得，按鈕在片頭範圍出現，按 `Enter` 跳到片頭結束。

## 方式

- 租約：UX-SKIP-NF（Netflix），15:37 歸還。播放 1 次，`catalog details` 1 次。
- 片子：《怪奇物語》第 1 季第 2 集 `80077369`（長度 3384 秒）。原本沒有進度，播放前的進度是 qa 在 TD-NF-MANIFEST-LOG 播的約 30 秒（lead 同意）。
- 指令：主 tree 的 `tools/headless.sh` 加 `omniplay play 80077369`。腳本：第 8 秒 `seek=270`，第 21 秒按 `Enter`，第 30 秒按 `q`。
- 播完：`license released`，沒有 E123。log 中 `https://` 0 筆。播完的書籤是 331 秒。
- 帳號實測的畫面有服務的內容，沒有截圖。

## 結果

| 驗收 5 | log | 結果 |
|---|---|---|
| `type` 的值 | `key=timecodeAnnotations[].type type=string value=skip_credits`，另外 2 筆是 `start`、`ending` | PASS |
| 片頭秒數 | `[nfmanifest] intro start=276 end=324`（275985 ms 進位、324887 ms 捨去） | PASS |
| 播放器收到片頭 | `[ui] skip intro: 276-324s` | PASS |
| 按鈕出現 | 跳到 270 秒後，`t=14.292 skip intro show=276.027` | PASS |
| 按 `Enter` | `t=21.001 skip intro hide=282.736 reason=skip`，`seek via=skip-intro-Enter target=324.000`，187 ms 後畫面在 324.032 秒 | PASS |

- `timecodeAnnotations[]` 的 3 筆：

| `type` | start（ms） | end（ms） |
|---|---|---|
| `start` | 5025 | 5025 |
| `ending` | 3194503 | 3194503 |
| `skip_credits` | 275985 | 324887 |

- `creditsOffset`：`catalog details 80077369` 印 `credits 3194s`。`ending` 是 3194503 ms（3194.5 秒），2 者相同。
- `nfmanifest` 的其他行和 TD-NF-MANIFEST-LOG 時相同，共 20 行，沒有超過 40 行。

## 單元測試

- 指令：`cargo test --release --locked --lib`，跑本任務新增的 3 個測試與名稱含 `skip` 的測試，`26 passed; 0 failed`。
- 涵蓋：
  - `intro_from_skip_credits_rounds_inward`：秒數的進位與捨去。
  - `no_intro_without_skip_credits_or_with_bad_fields`：只有 `start`、`ending`、`recap`，或欄位錯誤時沒有片頭。
  - `time_code_annotations_print_every_key`：印出 `type` 的值，不安全的值印 `value=?`。
  - 驗收 3：既有的 `player_skip::tests::*` 與 `browse::tests::skip_intro_from_fixture` 都通過。
