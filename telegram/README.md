# Telegram 查詢與推播範例 / Telegram query & push example

以 Python 標準函式庫（免安裝套件）串接本機 `taiwan-groundwater` REST API，提供 Telegram 指令查詢與訂閱推播（新增／變更去重）。

A standard-library-only Python example that connects this platform's local REST API to Telegram for command queries and subscription pushes (new/changed items, de-duplicated).

## 安全 / Security

- Bot token 只從環境變數 `TELEGRAM_BOT_TOKEN` 讀取，**不要寫入 repo、不要貼到公開聊天室**。
- 只有 `TELEGRAM_ALLOWED_CHAT_IDS` 白名單內的 chat 可查詢與訂閱；未授權者僅能用 `/id` 取得自己的 chat id。
- 訂閱狀態存於本機 `telegram/telegram_subscriptions.json`（已列入 `telegram/.gitignore`），不含 token。

The token is read only from `TELEGRAM_BOT_TOKEN`; never commit it. Only allow-listed chat IDs can query or subscribe; others can only use `/id`. Subscription state stays in a local git-ignored JSON file without the token.

## 啟動 / Run

先啟動平台（`http://127.0.0.1:8908`），向 BotFather 建立自己的 bot，然後：

```bash
export TELEGRAM_BOT_TOKEN='<your-bot-token>'
export TELEGRAM_ALLOWED_CHAT_IDS='<your chat id, comma-separated for multiple>'
python3 telegram/bot.py
```

不知道 chat id 時，先只設 token 啟動，對 bot 傳 `/id`，再把回覆值加入白名單並重新啟動。

可選環境變數：`GROUNDWATER_API_BASE`（預設 `http://127.0.0.1:8908`）、`TELEGRAM_PUSH_INTERVAL_SECS`（推播檢查間隔，預設 1800 秒）、`TELEGRAM_STATE_PATH`。

Start the platform first, create your own bot with BotFather, then set the two environment variables above. If you do not know your chat ID, start with only the token, send `/id`, add the returned value to the allow-list, and restart.

## 指令 / Commands

| 指令 | 說明 |
|---|---|
| `/status` | 平台狀態、觀測井數、即時站數與最新時間 |
| `/wells [縣市或關鍵字]` | 觀測井清單（縣市/鄉鎮、年平均、距平、井深） |
| `/realtime [縣市或關鍵字]` | IoW 即時地下水位站 |
| `/summary [縣市]` | 縣市距平中位數彙總 |
| `/control` | 地下水管制區第一/二級圖形數、判讀邊界與官方連結 |
| `/apply [縣市]` | 申請流程、規費與受理機關（22 縣市，可指定縣市） |
| `/subsidence` | 地層下陷 GNSS 趨勢前 5 站（工具估算，非官方速率） |
| `/subscribe [縣市或關鍵字]` | 訂閱即時水位更新推播（以目前觀測時間為基準，不補推舊資料） |
| `/unsubscribe`、`/subscriptions` | 取消／查看訂閱 |
| `/id` | 顯示 chat id |

也可直接輸入「狀態」、「觀測井」、「即時」、「彙總」、「管制區」、「申請」、「下陷」。

## 測試 / Test

```bash
python3 telegram/bot.py --self-test          # 離線邏輯測試 / offline logic test
python3 -m unittest discover -s telegram -v  # 單元測試（含 mock 推播去重）/ unit tests incl. mock push dedup
python3 telegram/bot.py --dry-run            # 查詢本機 API 並印出，不連 Telegram / query local API, no Telegram
```

## 限制 / Limitations

- 範例採 long polling、單機 JSON 狀態，適合個人／小規模使用；多人正式服務請改 webhook、資料庫與權限控管。
- 推播以即時站「站號+觀測時間」去重；訂閱範圍太大時更新筆數多，建議以縣市或站名訂閱。`/api/sources` 上游較慢，本範例未串接；`/subsidence` 首次查詢需抓 GNSS 上游，可能較慢。
- Long polling with a single-machine JSON state; for multi-user production use a webhook, a database, and proper access control.
- Pushes are de-duplicated by station + observation timestamp; subscribe by county or station name to limit volume. The slower `/api/sources` endpoint is not wired in this example; the first `/subsidence` query fetches the GNSS upstream and may be slow.
