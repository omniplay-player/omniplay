# QA 報告：DEF-EXIT-SEGV

- **判定：** 條件 1 PASS。條件 2 未測，等 Netflix title id。
- **版本：** main `a963499`（合併 commit `d5f7a99`）。不是 rc。出 rc 後要用 `nfplay-rc` 重測。
- **執行檔：** 主 tree 的 `target/release/nfplay`
- **日期：** 2026-12-14

## 驗收條件結果

| 條件 | 結果 | 證據 |
|---|---|---|
| 1. `test-play` 用 vo=gpu 播到結束 5 次、中途按 q 5 次，exit 0，沒有新 core | PASS | 10 次都 exit 0。主 tree `nfplay` 的 core 數在測試前後都是 2 |
| 2. `nfplay play <Netflix id>` 按 q 結束，印出 `license released`，exit 0 | 未測 | 等使用者提供 title id |

## 測試方法

- **播到結束：** Sintel 測試串流長 60 秒。串流不能 seek，所以每次都從頭播到結束，每次約 64 秒。
- **按 q：** 用 `input-ipc-server` 開 mpv IPC，第 10 秒送 `{"command":["keypress","q"]}`。這和在視窗按 q 走同一個按鍵綁定。
- **core 數：** 用 `coredumpctl list` 計算主 tree 執行檔路徑的項目數。triage worktree 同時在產生 core，所以不用總數。

## 實測輸出

```
head=a963499 cores_before=2 03:54:00
end run1 exit=0 dur_ms=64307
end run2 exit=0 dur_ms=64258
end run3 exit=0 dur_ms=64764
end run4 exit=0 dur_ms=64756
end run5 exit=0 dur_ms=64623
q run1 exit=0 dur_ms=10591 time-pos=5.88
q run2 exit=0 dur_ms=10636 time-pos=6.04
q run3 exit=0 dur_ms=10568 time-pos=6.00
q run4 exit=0 dur_ms=10583 time-pos=5.88
q run5 exit=0 dur_ms=10616 time-pos=4.96
cores_after=2 04:00:31
```

`time-pos` 是送 q 前的播放位置，單位是秒。`keypress` 的回應都是 `"error":"success"`。主 tree 的 2 個 core 是 01:38 的舊項目，在修正之前。

另外，在 `ed415ff` 也跑過 10 次播到結束。那一輪的 IPC socket 路徑太長，q 沒有送到。10 次都 exit 0，沒有新 core。
