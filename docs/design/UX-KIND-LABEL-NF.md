# UX-KIND-LABEL-NF：Netflix 卡片展開的種類文字

來源：`docs/qa/NF-OBS-12E16.md` 第 3 項、REQ-UX-004。

## 規則

卡片展開第 1 行的種類文字，依來源服務與種類決定：

| 服務 | 影集 | 電影 |
|---|---|---|
| Netflix | 節目 | 電影 |
| Disney+ | 影集 | 電影 |

## 實作

- `browse_home::kind_word(service, kind)` 是唯一決定文字的地方。
- `facts_text` 與 `card_line` 多一個 `service` 參數。`Model::card_facts` 與 `card_text` 把卡片所屬的服務傳進去。

## 不變

- 首頁列名稱（例如「影集」這一列）、詳細頁、播放器控制列的文字。
- 卡片高度與版面。只有第 1 行的字不同，行數與間距不變。
