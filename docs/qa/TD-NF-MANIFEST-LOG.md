# qa 報告：TD-NF-MANIFEST-LOG

- **Issue：** #586（PR #593）
- **合併 commit：** `4ac3de72`（0.20.0）。測試報告 `docs/test-reports/TD-NF-MANIFEST-LOG.md`。
- **執行檔：** main `93940f2b`，用 `git archive` 取出後 build。
- **日期：** 2026-12-24
- **判定：** PASS。播放 1 次印出 16 行 `[nfmanifest]`，沒有 URL 與其他值外洩。片頭的時間在 `timecodeAnnotations[]`，種類的欄位沒有印出（見「給 UX-SKIP-NF」）。

## 方式

- 租約：TD-NF-MANIFEST-LOG（Netflix），14:16 歸還。
- 選片：用 `omniplay catalog` 查《怪奇物語》第 1 季。8 集的書籤都是 `-`（沒有進度）。
- 播放：第 1 季第 2 集 `80077369`（長度 3384 秒），播放前書籤 `-`。
- 指令：主 tree 的 `tools/headless.sh` 加 `omniplay play 80077369`。播 30 秒，按 `q` 結束。
- 播完：`license released`，`decode_errors=0`，沒有 E123。
- 播放從 0 秒開始。帳號的書籤可能變成約 30 秒。

## `[nfmanifest]` 的 log（16 行，原樣）

```
[nfmanifest] key=audioTextShortcuts[].audioTrackId type=string value=A:2:1;2;en;1;0;0;
[nfmanifest] key=audioTextShortcuts[].audioTrackId type=string value=A:2:1;2;en;1;0;0;
[nfmanifest] key=auxiliaryManifests[].maxRecommendedAudioRank type=number value=2
[nfmanifest] key=auxiliaryManifests[].maxRecommendedTextRank type=number value=0
[nfmanifest] key=auxiliaryManifests[].recommendedMedia type=object
[nfmanifest] key=auxiliaryManifests[].recommendedMedia.audioTrackId type=string value=A:2:1;2;zxx;1;0;0;
[nfmanifest] key=maxRecommendedAudioRank type=number value=3
[nfmanifest] key=maxRecommendedTextRank type=number value=5
[nfmanifest] key=recommendedMedia type=object
[nfmanifest] key=recommendedMedia.audioTrackId type=string value=A:2:1;2;en;1;0;0;
[nfmanifest] key=timecodeAnnotations[].endOffsetMs type=number value=5025
[nfmanifest] key=timecodeAnnotations[].startOffsetMs type=number value=5025
[nfmanifest] key=timecodeAnnotations[].endOffsetMs type=number value=3194503
[nfmanifest] key=timecodeAnnotations[].startOffsetMs type=number value=3194503
[nfmanifest] key=timecodeAnnotations[].endOffsetMs type=number value=324887
[nfmanifest] key=timecodeAnnotations[].startOffsetMs type=number value=275985
```

## 檢查

| 項目 | 結果 |
|---|---|
| 每次播放印 1 次 | 16 行，只在開始時印 1 次 |
| 不印 URL | log 中 `https://` 0 筆 |
| 值的規則 | 數字印原值。`audioTrackId` 的字串符合 `[A-Za-z0-9:;._-]`，印原值 |
| 上限 40 行 | 16 行，沒有 `more=` |
| 播放行為 | 和之前相同：`audio default lang=en index=0 native=yes`，音軌選單「英語 [原始]、日語」 |

## 給 UX-SKIP-NF 與預設音軌

- 片頭與片尾的時間在 `timecodeAnnotations[]`，有 3 筆：
  - 275985～324887 ms（約 4:36～5:25，49 秒）：時間範圍，可能是片頭。
  - 5025 ms：開始與結束相同，是 1 個時間點。
  - 3194503 ms（約 53:15）：時間點，離片尾 190 秒，可能是片尾字幕的開始。
- 每筆的種類（例如是片頭還是片尾）存在其他鍵。鍵名不符合篩選規則，所以沒有印出。要判斷哪一筆是片頭，要再印這個種類欄位。值是固定的代碼時，可以照 `audioTrackId` 的字元規則印出。
- 沒有鍵名含 `intro`、`credit`、`recap`、`skip` 的欄位。
- 預設音軌：`recommendedMedia.audioTrackId` 的語言是 `en`，和 omniplay 的選擇相同。`auxiliaryManifests[]` 的推薦音軌是 `zxx`（沒有語言），可能是其他附加的 manifest。
