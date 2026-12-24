# UX-REMIND：「提醒我」鈴鐺

需求：REQ-UX-082、REQ-UX-001（還沒上線的主打片）、REQ-UX-079。issue #549。決定：lead 決定 175。

## 1. 出現的條件

- 詳細頁：Falcor `availability.isPlayable` 是 false（`DetailsExtra::playable`），而且服務的 `Source::remind_supported` 是 true。
- 主打區：`Billboard::playable` 是 `Some(false)`，而且服務支援提醒。
- `isPlayable` 沒有值時當作已上線，沒有鈴鐺。
- 不支援提醒的服務（Disney+ 假資料）沒有鈴鐺。

## 2. 版面

詳細頁按鈕列由左到右：播放鍵、鈴鐺、加入清單、評分。沒有的按鈕不佔位，後面的往左移。

- 鈴鐺是圓形按鈕，尺寸、底色、外圈與加入清單相同（`ROUND`、`ROUND_BG`、`ROUND_RING`）。
- 圖示是中性的線條鈴鐺：圓頂、底緣、小圓點。不用服務的圖示與配色。
- 狀態 `沒有設定`：空心鈴鐺。說明文字（滑鼠停留）是「提醒我」。
- 狀態 `已設定`：實心鈴鐺，右上角多 1 個小圓點。說明文字是「已設定提醒」。
- 鍵盤焦點的圓環與其他圓形按鈕相同。

截圖（假資料，視窗 1280×720，裁切詳細頁面板）：

- `UX-REMIND/bell-off.png`：還沒設定。按鈕列是播放鍵、鈴鐺、加入清單。
- `UX-REMIND/bell-on.png`：按 `Enter` 後。鈴鐺實心，有焦點圓環。

主打區：還沒上線的主打片是「提醒我」加「更多資訊」，沒有「播放」。「提醒我」140 寬、40 高，在「更多資訊」左邊，間距 16。文字依狀態是「提醒我」或「已設定提醒」。

## 3. 互動

- 點選或 `Enter`：送 1 次請求。設定中（busy）不接受再按。
- 成功：狀態換成回應的 `isInRemindMeList`。回應有 `isInPlaylist` 時，同步更新加入清單按鈕。
- 失敗：狀態不變，底部 1 行「提醒沒有更新：…」，log 1 行。
- `Tab` 順序：播放鍵、鈴鐺、加入清單、其他。`←` `→` 在按鈕列上移動。2 季以上的影集，`→` 照 REQ-UX-079 保留給換季。
- 初始狀態：詳細資料的 `inRemindMeList`，沒有值當作沒有設定。主打區沒有初始狀態，當作沒有設定。

## 4. 請求

- `POST /graphql`，`operationName` 是 `AddReminder` 或 `RemoveReminder`。本文只有 `operationName`、`variables`、`extensions`。
- `variables`：`enableEntityCapabilityStates` false、`entityId` `"Video:<id>"`、`trackId`（詳細資料的 track id 字串，沒有時 null）。
- `extensions.persistedQuery`：`id` 與 `version` 102。
- 回應：`data.addUnifiedEntityToRemindMe` 或 `data.removeUnifiedEntityFromRemindMe` 的 `isInRemindMeList`、`isInPlaylist`。
- 不送 `UpdatePage`（決定 164）。

## 5. log

- `remind send add=<bool> via=<details|billboard>`、`remind done add=<bool> on=<bool> ms=<n>`、`error remind add=<bool> ms=<n> (…)`。
- 不印片名與 id。`NFVIEW_UI_LAYOUT=1` 時，`[ui] remind details button=<add|on|busy> focus=<remind|other> rect=…`。

## 6. 假資料

- `tests/fixtures/browse/titles-ux-remind.json`：89971（還沒上線）、89972（還沒上線、已設定）、89973（已上線）。用搜尋「提醒測試」找。
- 假目錄注入失敗：`config.json` 的 `fail` 加 `{"op": "remind", ...}`。
- 主打區：`billboard-variants.json` 的 `not_playable`。
