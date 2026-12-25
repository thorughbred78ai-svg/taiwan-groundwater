#!/usr/bin/env python3
"""Telegram query/push example for taiwan-groundwater.

Standard library only. The bot token is read from the environment and is
never stored in this repository. Only chat IDs listed in
TELEGRAM_ALLOWED_CHAT_IDS may query data or subscribe to pushes;
unauthorized chats can only use /id.
"""
from __future__ import annotations

import argparse
import hashlib
import json
import os
import sys
import time
import urllib.parse
import urllib.request
from pathlib import Path
from typing import Any

API_BASE = os.environ.get("GROUNDWATER_API_BASE", "http://127.0.0.1:8908").rstrip("/")
STATE_PATH = Path(os.environ.get(
    "TELEGRAM_STATE_PATH",
    str(Path(__file__).resolve().parent / "telegram_subscriptions.json"),
))
PUSH_INTERVAL_SECS = int(os.environ.get("TELEGRAM_PUSH_INTERVAL_SECS", "1800"))
MAX_MESSAGE = 3900
PUSH_HEADING = "🔔 地下水即時水位更新（{scope}）"

HELP = '台灣地下水與地層下陷 / Taiwan groundwater & subsidence\n/status - 平台狀態與資料量\n/wells [縣市或關鍵字] - 觀測井（年平均/距平）\n/realtime [縣市或關鍵字] - IoW 即時地下水位\n/summary [縣市] - 縣市距平中位數彙總\n/control - 地下水管制區（第一/二級）概要與官方連結\n/apply [縣市] - 地下水申請流程與受理機關（22 縣市）\n/subsidence - 地層下陷 GNSS 趨勢前 5 站（工具估算）\n/subscribe [縣市或關鍵字] - 訂閱即時水位更新推播\n/unsubscribe - 取消訂閱\n/subscriptions - 查看訂閱\n/id - 顯示 chat id（設定白名單用）\n也可直接輸入：狀態、觀測井、即時、彙總、管制區、申請、下陷\n距平判讀有邊界（異常值排除等），以平台說明與官方資料為準。'
ALIASES = {'狀態': '/status', '觀測井': '/wells', '即時': '/realtime', '彙總': '/summary',
           '管制區': '/control', '申請': '/apply', '下陷': '/subsidence'}


def allowed_chat_ids() -> set[str]:
    raw = os.environ.get("TELEGRAM_ALLOWED_CHAT_IDS", "")
    return {part.strip() for part in raw.split(",") if part.strip()}


def is_authorized(chat_id: Any) -> bool:
    return str(chat_id) in allowed_chat_ids()


def api_get(path: str, params: dict[str, Any] | None = None) -> dict[str, Any]:
    url = API_BASE + path
    if params:
        url += "?" + urllib.parse.urlencode(params)
    req = urllib.request.Request(url, headers={"Accept": "application/json"})
    with urllib.request.urlopen(req, timeout=60) as resp:
        return json.loads(resp.read().decode("utf-8"))


def api_post(path: str, payload: dict[str, Any]) -> dict[str, Any]:
    req = urllib.request.Request(
        API_BASE + path,
        data=json.dumps(payload).encode("utf-8"),
        headers={"Content-Type": "application/json", "Accept": "application/json"},
    )
    with urllib.request.urlopen(req, timeout=60) as resp:
        return json.loads(resp.read().decode("utf-8"))


def clip(text: str) -> str:
    return text if len(text) <= MAX_MESSAGE else text[: MAX_MESSAGE - 20] + "\n…（已截斷）"


def fingerprint(value: Any) -> str:
    raw = json.dumps(value, ensure_ascii=False, sort_keys=True, default=str)
    return hashlib.sha256(raw.encode("utf-8")).hexdigest()[:16]


def contains(keyword: str, *texts: Any) -> bool:
    if not keyword:
        return True
    needle = keyword.lower()
    return any(needle in str(t or "").lower() for t in texts)


def format_items(items: list[dict[str, Any]], heading: str, limit: int = 5) -> str:
    if not items:
        return f"{heading}\n查無符合項目。"
    body = "\n\n".join(str(item.get("body") or item.get("title") or "") for item in items[:limit])
    return clip(f"{heading}（共 {len(items)} 筆，顯示 {min(limit, len(items))} 筆）\n\n{body}")

def _params(keyword: str, limit: int) -> dict[str, Any]:
    params: dict[str, Any] = {"limit": limit}
    if keyword:
        if keyword.endswith(("市", "縣")):
            params["county"] = keyword
        else:
            params["q"] = keyword
    return params


def format_status() -> str:
    health = api_get("/api/health")
    wells = api_get("/api/wells", {"limit": 1})
    realtime = api_get("/api/realtime", {"limit": 1})
    return (
        "📊 台灣地下水狀態\n"
        f"服務：{health.get('service')} {health.get('version')}（{health.get('status')}）\n"
        f"觀測井：{wells.get('total')}（現存 {wells.get('active_wells')}，年度 {wells.get('annual_year')}）\n"
        f"即時站：{realtime.get('total_stations')}（1 小時內更新 {realtime.get('fresh_1h')}）\n"
        f"最新觀測：{realtime.get('latest_timestamp')}\n"
        f"來源：{wells.get('source_zh', '')}"
    )


def well_item(w: dict[str, Any]) -> dict[str, Any]:
    body = (
        f"🕳️ {w.get('name')}｜{w.get('county', '')}{w.get('town', '')}（{w.get('zone', '')}）\n"
        f"年平均水位：{w.get('annual_avg_m')} m｜距平：{w.get('anomaly_m')} m"
        f"{'（異常值）' if w.get('anomaly_outlier') else ''}\n"
        f"井深：{w.get('depth_m')} m｜現存：{'是' if w.get('active') else '否'}"
    )
    return {"id": str(w.get("well_id") or w.get("profile_id")), "body": body}


def station_item(s: dict[str, Any]) -> dict[str, Any]:
    body = (
        f"💧 {s.get('name')}｜{s.get('county', '')}{s.get('town', '')}\n"
        f"即時水位：{s.get('level_m')} m｜觀測：{s.get('timestamp')}"
    )
    return {"id": f"{s.get('station_id')}@{s.get('timestamp')}", "body": body}


def matching_items(keyword: str = "") -> list[dict[str, Any]]:
    data = api_get("/api/realtime", _params(keyword, 1000))
    return [station_item(s) for s in data.get("stations", [])]


def handle_command(command: str, arg: str) -> str | None:
    if command == "/status":
        return format_status()
    if command == "/wells":
        data = api_get("/api/wells", _params(arg, 5))
        items = [well_item(w) for w in data.get("wells", [])]
        heading = f"🕳️ 觀測井{('：' + arg) if arg else ''}（符合 {data.get('total')} 筆）"
        return format_items(items, heading)
    if command == "/realtime":
        data = api_get("/api/realtime", _params(arg, 5))
        items = [station_item(s) for s in data.get("stations", [])]
        heading = f"💧 即時地下水位{('：' + arg) if arg else ''}（符合 {data.get('total')} 筆）"
        return format_items(items, heading)
    if command == "/control":
        data = api_get("/api/control-areas")
        links = "\n".join(
            f"・{x.get('name_zh')}：{x.get('url')}"
            for x in data.get("official_links", []))
        return clip(
            "🚧 地下水管制區（GWCONARE）\n"
            f"第一級：{data.get('level1_features')} 個圖形｜"
            f"第二級：{data.get('level2_features')} 個圖形\n"
            f"{data.get('note_zh', '')}\n{links}")
    if command == "/apply":
        data = api_get("/api/apply")
        rows = [c for c in data.get("counties", [])
                if contains(arg, c.get("county_zh"), c.get("unit_zh"))]
        items = [{
            "id": str(c.get("county_zh")),
            "body": (f"🏛️ {c.get('county_zh')}｜{c.get('authority_zh')}"
                     f"（{c.get('unit_zh')}）\n電話：{c.get('phone')}\n"
                     f"地址：{c.get('address_zh')}\n官網：{c.get('website')}"
                     + (f"\n註：{c.get('note_zh')}" if c.get("note_zh") else "")),
        } for c in rows]
        steps = " → ".join(
            str(x.get("zh", "")).split("：")[0] for x in data.get("process", []))
        heading = (f"📝 地下水申請（{arg or '22 縣市'}）\n流程：{steps}\n"
                   f"規費：{data.get('fees', {}).get('zh', '')}")
        return format_items(items, heading, limit=5 if arg else 3)
    if command == "/subsidence":
        data = api_get("/api/subsidence")
        rows = data.get("gnss", {}).get("rows", [])[:5]
        items = [{
            "id": str(r.get("station_id")),
            "body": (f"📉 {r.get('name')}｜{r.get('county', '')}\n"
                     f"Sen 斜率估計：{r.get('sen_slope_cm_per_year')} cm/年"
                     f"（{r.get('first_month')}..{r.get('last_month')}）"
                     f"{'（跳階疑慮）' if r.get('jump_suspected') else ''}"),
        } for r in rows]
        return format_items(
            items, "📉 地層下陷 GNSS 趨勢（工具估算，非官方速率）", limit=5)
    if command == "/summary":
        data = api_get("/api/wells/summary", {"group": "county"})
        rows = [r for r in data.get("rows", []) if contains(arg, r.get("name"))]
        items = [{
            "id": str(r.get("name")),
            "body": (f"📍 {r.get('name')}：井 {r.get('wells')}（現存 {r.get('active')}）\n"
                     f"距平中位數：{r.get('median_anomaly_m')} m（n={r.get('anomaly_n')}）"),
        } for r in rows]
        return format_items(items, f"📊 縣市距平彙總（{data.get('annual_year')} 年）", limit=10)
    return None


def dry_run_text() -> str:
    return format_status() + "\n\n" + str(handle_command("/realtime", "桃園市"))


def load_state() -> dict[str, Any]:
    if not STATE_PATH.exists():
        return {"subscriptions": {}}
    try:
        data = json.loads(STATE_PATH.read_text(encoding="utf-8"))
    except (OSError, json.JSONDecodeError):
        return {"subscriptions": {}}
    if not isinstance(data.get("subscriptions"), dict):
        data["subscriptions"] = {}
    return data


def save_state(state: dict[str, Any]) -> None:
    STATE_PATH.parent.mkdir(parents=True, exist_ok=True)
    tmp = STATE_PATH.with_suffix(STATE_PATH.suffix + ".tmp")
    tmp.write_text(json.dumps(state, ensure_ascii=False, indent=2), encoding="utf-8")
    tmp.replace(STATE_PATH)


def subscribe(chat_id: Any, keyword: str, state: dict[str, Any]) -> str:
    items = matching_items(keyword)
    state["subscriptions"][str(chat_id)] = {
        "keyword": keyword,
        "seen_ids": [str(item.get("id")) for item in items if item.get("id")],
    }
    save_state(state)
    scope = keyword or "全部"
    return f"已訂閱「{scope}」推播（目前 {len(items)} 筆作為基準，不補推舊資料；新增或變更時推播）。"


def new_push_messages(state: dict[str, Any]) -> list[tuple[str, str]]:
    """Return (chat_id, text) for new/changed matching items; updates state."""
    messages: list[tuple[str, str]] = []
    changed = False
    for chat_id, sub in list(state.get("subscriptions", {}).items()):
        keyword = str(sub.get("keyword") or "")
        items = matching_items(keyword)
        seen = set(sub.get("seen_ids") or [])
        fresh = [item for item in items if str(item.get("id")) not in seen]
        if fresh:
            messages.append((chat_id, format_items(
                fresh, PUSH_HEADING.format(scope=keyword or "全部"))))
        sub["seen_ids"] = [str(item.get("id")) for item in items if item.get("id")]
        changed = True
    if changed:
        save_state(state)
    return messages


def handle_text(chat_id: Any, text: str, state: dict[str, Any]) -> str:
    text = (text or "").strip()
    if text in {"/id", "id"}:
        return f"chat id: {chat_id}\n請將此值加入 TELEGRAM_ALLOWED_CHAT_IDS 後重新啟動。"
    if not is_authorized(chat_id):
        return "未授權的 chat。請先傳 /id，並由管理者加入白名單。"
    if text in ALIASES:
        text = ALIASES[text]
    parts = text.split(maxsplit=1)
    command = parts[0].split("@", 1)[0].lower() if parts else ""
    arg = parts[1].strip() if len(parts) > 1 else ""
    try:
        if command in {"/start", "/help"}:
            return HELP
        if command == "/subscribe":
            return subscribe(chat_id, arg, state)
        if command == "/unsubscribe":
            existed = state["subscriptions"].pop(str(chat_id), None) is not None
            save_state(state)
            return "已取消訂閱。" if existed else "目前沒有訂閱。"
        if command == "/subscriptions":
            sub = state["subscriptions"].get(str(chat_id))
            return f"目前訂閱：{sub.get('keyword') or '全部'}" if sub else "目前沒有訂閱。"
        result = handle_command(command, arg)
        if result is not None:
            return result
    except Exception as exc:  # keep bot alive; never echo token-bearing URLs
        return f"查詢失敗：{type(exc).__name__}。請確認本機平台已啟動（{API_BASE}）。"
    return HELP


class Telegram:
    def __init__(self, token: str):
        self.base = f"https://api.telegram.org/bot{token}"

    def call(self, method: str, payload: dict[str, Any]) -> dict[str, Any]:
        req = urllib.request.Request(
            f"{self.base}/{method}",
            data=json.dumps(payload).encode("utf-8"),
            headers={"Content-Type": "application/json"},
        )
        with urllib.request.urlopen(req, timeout=40) as resp:
            return json.loads(resp.read().decode("utf-8"))

    def send(self, chat_id: Any, text: str) -> None:
        self.call("sendMessage", {"chat_id": chat_id, "text": clip(text),
                                  "disable_web_page_preview": True})


def run_bot() -> int:
    token = os.environ.get("TELEGRAM_BOT_TOKEN", "")
    if not token:
        print("TELEGRAM_BOT_TOKEN is required", file=sys.stderr)
        return 2
    if not allowed_chat_ids():
        print("TELEGRAM_ALLOWED_CHAT_IDS is empty; only /id will answer", file=sys.stderr)
    tg = Telegram(token)
    state = load_state()
    offset = 0
    next_push = time.monotonic() + PUSH_INTERVAL_SECS
    while True:
        try:
            data = tg.call("getUpdates", {"offset": offset, "timeout": 5})
            for update in data.get("result", []):
                offset = max(offset, int(update.get("update_id", 0)) + 1)
                message = update.get("message") or {}
                chat_id = (message.get("chat") or {}).get("id")
                if chat_id is not None and message.get("text"):
                    tg.send(chat_id, handle_text(chat_id, message["text"], state))
            if time.monotonic() >= next_push:
                for chat_id, text in new_push_messages(state):
                    if is_authorized(chat_id):
                        tg.send(chat_id, text)
                next_push = time.monotonic() + PUSH_INTERVAL_SECS
        except KeyboardInterrupt:
            return 0
        except Exception as exc:
            print(f"polling error: {type(exc).__name__}", file=sys.stderr)
            time.sleep(5)


def self_test() -> int:
    os.environ["TELEGRAM_ALLOWED_CHAT_IDS"] = "123"
    state: dict[str, Any] = {"subscriptions": {}}
    assert "未授權" in handle_text(999, "/status", state)
    assert "123" in handle_text(123, "/id", state)
    assert "999" in handle_text(999, "/id", state)
    sample = [{"id": "a", "title": "示範", "body": "示範項目 body"}]
    assert "示範項目" in format_items(sample, "測試")
    # push dedup with a mocked source
    global matching_items
    original = matching_items
    try:
        matching_items = lambda keyword="": [  # noqa: E731
            {"id": "old", "body": "舊"}, {"id": "new", "body": "新項目"}]
        sub_state: dict[str, Any] = {"subscriptions": {"123": {"keyword": "", "seen_ids": ["old"]}}}
        import unittest.mock as mock
        with mock.patch(__name__ + ".save_state"):
            messages = new_push_messages(sub_state)
        assert len(messages) == 1 and "新項目" in messages[0][1]
        assert sub_state["subscriptions"]["123"]["seen_ids"] == ["old", "new"]
    finally:
        matching_items = original
    print("self-test ok")
    return 0


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--self-test", action="store_true", help="offline logic test")
    parser.add_argument("--dry-run", action="store_true",
                        help="query local API and print, no Telegram")
    args = parser.parse_args()
    if args.self_test:
        return self_test()
    if args.dry_run:
        print(dry_run_text())
        return 0
    return run_bot()


if __name__ == "__main__":
    raise SystemExit(main())
