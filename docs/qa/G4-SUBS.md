# QA 報告：G4-SUBS

- **判定：** PASS
- **版本：** main `834a380`（合併 commit `6952653`）。不是 rc。出 rc 後要用 `nfview-rc` 重測。
- **執行檔：** 主 tree 的 `target/release/nfview`
- **日期：** 2026-12-14
- **Netflix 實測：** 沒有執行。本任務的驗收條件只用 Sintel 公開字幕。

## 準備

1. 在主 tree 執行 `cargo build --release --bin nfview`。結果：`Finished`，沒有重新編譯。執行檔與 main 一致。
2. 執行 `cargo test --lib subs`。結果：`25 passed; 0 failed`。

## 驗收條件結果

| 條件 | 結果 | 證據 |
|---|---|---|
| 1. 解析各項格式 | PASS | 每一項都有單元測試，見交接單 Reply 的對照表。25 個測試全部通過。 |
| 2. `cargo test --lib subs` 全部通過，`at()` 涵蓋 5 種情況 | PASS | `test result: ok. 25 passed; 0 failed`。有 `at_before`、`at_inside`、`at_boundaries`、`at_overlap`、`at_gap_and_after`。 |
| 3. `nfview test-subs <lang>` 下載、解析、印出總數與前 5 則 | PASS | 見下方。10 種語言的字幕數、時間與文字都和原始檔一致。 |

## 條件 3 實測輸出

```
$ nfview test-subs
available languages: nl en fr de it pl pt ru es vi
exit=0
$ nfview test-subs en
url: https://storage.googleapis.com/shaka-demo-assets/sintel-widevine/s-eng.webvtt
cues: 26
00:01:47.250 --> 00:01:49.220  This blade has a dark past.
00:01:51.800 --> 00:01:55.800  It has shed much innocent blood.
00:01:58.000 --> 00:02:01.450  You're a fool for traveling alone, / so completely unprepared.
00:02:01.750 --> 00:02:04.800  You're lucky your blood's still flowing.
00:02:05.250 --> 00:02:06.300  Thank you.
exit=0
$ nfview test-subs xx
available languages: nl en fr de it pl pt ru es vi
Error: no subtitle track for language: xx
exit=1
```

可用語言清單和 `dash.mpd` 的 10 個 `contentType="text"` AdaptationSet 一致。

## 和原始檔比對

比對方法：

1. 用 `nfview test-subs <lang>` 取得 URL，用 curl 下載原始 `.webvtt`。
2. 用 `rg -c -- '-->'` 計算原始檔的 cue 數，和 `cues:` 比對。
3. 把原始檔前 5 則的時間補成 `hh:mm:ss.ttt`，和輸出比對。
4. 把原始檔前 5 則的文字用 ` / ` 接成一行，和輸出比對。

```
nl url=s-dut.webvtt cues=26 orig=26 times=OK  text OK
en url=s-eng.webvtt cues=26 orig=26 times=OK  text OK
fr url=s-fre.webvtt cues=26 orig=26 times=OK  text OK
de url=s-ger.webvtt cues=26 orig=26 times=OK  text OK
it url=s-ita.webvtt cues=26 orig=26 times=OK  text OK
pl url=s-pol.webvtt cues=26 orig=26 times=OK  text OK
pt url=s-por.webvtt cues=26 orig=26 times=OK  text OK
ru url=s-rus.webvtt cues=26 orig=26 times=OK  text OK
es url=s-spa.webvtt cues=26 orig=26 times=OK  text OK
vi url=s-vie.webvtt cues=26 orig=26 times=OK  text OK
```

## 限制

- Sintel 的 10 個字幕檔都沒有 BOM、CRLF、標記與 entity。這些格式只由單元測試驗證，沒有真實檔案驗證。
- `X-TIMESTAMP-MAP` 偏移目前不套用。要等 Netflix `webvtt-lssdh-ios8` 實測再決定。這項不屬於本任務的驗收條件。需要時由 lead 派 Netflix 實測單給 qa。

## v0.2.0-rc.2 重測

- **版本：** v0.2.0-rc.3（`0eea37a`）。沿用 v0.2.0-rc.2 的結果，rc.3 的差異只有 nfplay。下表的結果是 v0.2.0-rc.2（`e66788a`）的執行檔測得（pm 決定，`handoff/KICKOFF-pm.md`）
- **執行檔：** `~/.local/bin/nfview-rc`（`/home/foxdie/.local/opt/nfplay/v0.2.0-rc.2/nfview`）
- **日期：** 2026-12-14 16:57
- **執行環境：** 主 tree 的 `tools/headless.sh`，聲音送 `nfnull`。不開視窗。
- **結論：** PASS。和 main 的結果相同。

| 項目 | 結果 | 證據 |
|---|---|---|
| 語言清單 | PASS | `test-subs` 列出 10 種：`nl en fr de it pl pt ru es vi` |
| en、ru 字幕 | PASS | 都是 `cues: 26`，時間與文字正確 |
| 不存在的語言 | PASS | `test-subs xx`：rc=1，`Error: no subtitle track for language: xx` |
| 10 種語言比對原檔 | PASS | 10 行都是 `cues=26 orig=26 times=OK text=OK` |

原始資料：`/tmp/claude-1000/-home-foxdie-Projects-netflix-linux-poc-netflix-linux-poc/3ddc8284-e2f1-4c86-bc7c-2ad6a7a5b40f/scratchpad/rc022/`（本機，沒有 commit）。
