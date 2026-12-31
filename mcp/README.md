# MCP 調用說明 / MCP Invocation — taiwan-groundwater

台灣地下水與地層下陷分析 / Taiwan Groundwater & Land-Subsidence Analysis · Creator: HHHuang · MIT

## 現況（誠實標示）/ Current state

**本 repo 未內建 MCP server**，也未發布 MCP 套件。服務本體是本機 HTTP（Rust axum，`http://127.0.0.1:8908`）；AI Agent 目前應直接以 HTTP/curl 呼叫（見 [../SKILL.md](../SKILL.md) 與 [../docs/API.md](../docs/API.md)）。若你的 MCP host 需要 tool 介面，可用任一通用 HTTP-to-MCP wrapper 把下表端點逐一映射為 tool；映射是呼叫端設定，不是本 repo 提供的程式。

**This repo does not ship an MCP server.** Call the local HTTP API directly, or map the endpoints below to tools with a generic HTTP-to-MCP wrapper on the caller side.

## 建議 tool 映射 / Suggested tool mapping

| Tool 名稱（建議） | 對應 HTTP | 用途 |
|---|---|---|
| `taiwan_groundwater_get_api_health` | GET `/api/health` | 健康檢查 |
| `taiwan_groundwater_get_api_sources` | GET `/api/sources` | 來源與串接狀態 |
| `taiwan_groundwater_get_api_wells` | GET `/api/wells` | 觀測井清單 |
| `taiwan_groundwater_get_api_wells_summary` | GET `/api/wells/summary` | 距平中位數彙總 |
| `taiwan_groundwater_get_api_realtime` | GET `/api/realtime` | IoW即時地下水位 |
| `taiwan_groundwater_get_api_subsidence` | GET `/api/subsidence` | GNSS趨勢（含座標）+等值線目錄 |
| `taiwan_groundwater_get_api_subsidence_datasets` | GET `/api/subsidence/datasets` | 下陷開放資料集目錄（11筆） |
| `taiwan_groundwater_get_api_map_wells` | GET `/api/map/wells` | GIS圖台即時井點著色 |
| `taiwan_groundwater_get_api_control_areas` | GET `/api/control-areas` | GWCONARE管制區GeoJSON |
| `taiwan_groundwater_get_api_apply` | GET `/api/apply` | 申請資訊+22縣市受理機關 |
| `taiwan_groundwater_get_api_export_csv` | GET `/api/export.csv` | CSV匯出 |
| `taiwan_groundwater_post_api_import` | POST `/api/import` | CSV趨勢檢定（不存檔） |

## Wrapper 設定要點 / Wrapper configuration notes

- Base URL 固定 `http://127.0.0.1:8908`；先以 `GET /api/health` 健康檢查，服務未啟動時回報錯誤，不要回傳假造資料。
- Tool 的 input schema 直接採 [../docs/API.md](../docs/API.md) 表格的「輸入」欄；輸出原樣回傳 JSON/CSV/GeoJSON，錯誤時回傳 HTTP 狀態碼與錯誤訊息。
- 寫入型端點（POST/PUT）若有覆寫或持久化效果，wrapper 應標示為需確認操作，不要自動重試。
- 金鑰類參數（如有）只能由使用者當次提供或經環境變數注入 wrapper，**不得**寫入 wrapper 設定檔後 commit、不得寫入本 repo 任何檔案；文件與範例一律佔位符。
- 服務僅綁 127.0.0.1；wrapper 與服務應在同一台機器，不要為了遠端 MCP 把服務改綁公網位址。

## 設定範例 / Configuration example（通用 wrapper 概念示意，非本 repo 提供的程式）

```json
{
  "mcpServers": {
    "taiwan-groundwater": {
      "command": "<your-http-to-mcp-wrapper>",
      "args": ["--base-url", "http://127.0.0.1:8908"],
      "env": {}
    }
  }
}
```

實際欄位依你使用的 MCP host / wrapper 文件為準；重點是 base URL 指向本機服務且不內嵌任何金鑰。

## 直接呼叫範例 / Direct call examples

```bash
curl http://127.0.0.1:8908/api/health
curl http://127.0.0.1:8908/api/sources
curl "http://127.0.0.1:8908/api/wells?county=<縣市名稱>&limit=20"
curl "http://127.0.0.1:8908/api/wells/summary?group=county"
curl "http://127.0.0.1:8908/api/realtime?limit=20"
curl -X POST http://127.0.0.1:8908/api/import -H 'content-type: application/json' \
  -d '{"csv":"year,well,level_m\n2015,A,12.4\n2016,A,12.1\n2017,A,11.9"}'
```

## 限制 / Limitations

- 年度統計僅最新一年、歷年統計為每井彙總，無逐年水位序列；距平為兩者差值，非長期趨勢檢定。
- 井況個別列縣市/地址不一致、歷年統計個別極值含哨兵值（-99.99等已排除）；分層代碼表未公開於詮釋資料。
- IoW即時站與井況井號無公開對接鍵；圖台unknown不代表安全。管制區幾何簡化，範圍以公告地籍為準；申請資訊非官方整理。
- GNSS趨勢為工具估計非官方速率；跳階站（>15cm月跳階）斜率僅供參考。
- 等值線為圖檔目錄，速率/下陷量數值在KML/SHP內，本工具未解析圖檔內容。
- 資料著作權歸原提供機關所有；僅供統計查詢參考，行政決策請以主管機關最新公告為準並經專業判斷。
