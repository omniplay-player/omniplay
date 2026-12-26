# Y-PLAYLIST-MEMBERS 驗收（issue #1094，PR #1101）

- 版本：main `2544d0ef`，release 建置。
- `browse --fake` 的執行：用 `tools/headless.sh`，每次用暫時的 HOME、XDG_CONFIG_HOME、XDG_DATA_HOME、XDG_CACHE_HOME。視窗 1280×720。
- 假資料的播放清單「週末單車路線」（`PLfake1`）有 `vid-050` 到 `vid-057`。其中 `vid-051`、`vid-052`、`vid-057` 是會員專屬。

## 結果

| 項 | 結果 | 判定 |
|---|---|---|
| 1. 清單的「下一部」跳過會員專屬 | `vid-050` 的下一部是 `vid-053` | PASS |
| 2. 自動接續跳過會員專屬 | `vid-050` 播完接 `vid-053` | PASS |
| 3. 真實回應的徽章位置 | 播放清單面板沒有這個位置的徽章，見第 3 節 | 記錄 |
| 4. 決定 222 | 登入與匿名都是結束碼 0，有畫面 | PASS |

## 1、2. 下一部與自動接續

操作：開 YouTube 頁，選「播放清單」，開「週末單車路線」，點第 1 張卡片（`vid-050`）。之後按 `Shift+N`，或按 `End` 跳到片尾。設定是「隱藏」（預設）與「變暗顯示」各做 1 次。

| 設定 | 清單頁的卡片 | 操作 | log |
|---|---|---|---|
| 隱藏 | 5 張 | `Shift+N` | `play end id=vid-050 via=next-video`，接著 `play service=youtube id=vid-053` |
| 隱藏 | 5 張 | `End`，播完 | `play end id=vid-050 via=ended`、`youtube playlist autoplay`，接著 `play service=youtube id=vid-053` |
| 變暗顯示 | 8 張 | `Shift+N` | 同「隱藏」的 `Shift+N`，接 `vid-053` |
| 變暗顯示 | 8 張 | `End`，播完 | 同「隱藏」的 `End`，接 `vid-053` |

4 份 log 都沒有 `vid-051`、`vid-052`、`vid-057` 的任何一行，所以沒有送它們的播放請求。

## 3. 真實回應的徽章位置（未登入）

用 9338（未登入，暫時的設定檔）整頁載入，讀 `ytInitialData`。只記欄位路徑與數量。測試頻道和 Y-MEMBERS-OBS 相同。9338 由 qa 用 `tools/cred_browser.py` 開啟，讀完已關閉。

| 頁面 | 結果 |
|---|---|
| 觀看頁，清單是會員專屬影片清單（`UUMO…`） | 播放清單面板有 63 個 `playlistPanelVideoRenderer`。沒有 1 個項目有 `badges[].metadataBadgeRenderer.style` 的會員徽章，也沒有其他含 `MEMBER` 的 style。整頁只有 1 個 `BADGE_STYLE_TYPE_MEMBERS_ONLY`，在影片本身的 `videoPrimaryInfoRenderer.badges[].metadataBadgeRenderer.style` |
| 觀看頁，清單是頻道的上傳清單（`UU…`） | 面板有 79 個項目。和 `UUMO` 清單的 63 個 id 比對，重疊是 0 個。未登入時，上傳清單沒有會員專屬影片 |
| 播放清單頁（`UUMO…`） | 63 個 `lockupViewModel`。徽章在 `lockupViewModel.metadata.lockupMetadataViewModel.metadata.contentMetadataViewModel.metadataRows[].badges[].badgeViewModel.badgeStyle`，值是 `BADGE_MEMBERS_ONLY`，63 個都有 |

- PR 的推論位置（面板項目的 `badges[].metadataBadgeRenderer.style`），這次的真實回應沒有出現。
- 這個頻道、未登入的情況下，面板中的會員專屬影片只出現在 `UUMO` 清單，由「清單 id 以 `UUMO` 開頭」的規則判斷。
- 其他清單（例如使用者自己建的清單）有會員專屬影片時，面板有沒有徽章，這次沒有看到這種清單，沒有確認。
- 已登入的回應沒有看。

## 4. 決定 222

`yt-play aqz-KE-bpKQ 20`：

| 模式 | 結束碼 | 畫面 | 媒體位元組 |
|---|---|---|---|
| 登入 | 0 | `shown=1142 dropped=8` | 19574637 |
| 匿名 | 0 | `shown=1156 dropped=2` | 19574637 |

2 次都沒有 `request failed`。
