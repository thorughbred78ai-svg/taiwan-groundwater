import os
import unittest
from unittest.mock import patch

os.environ["TELEGRAM_ALLOWED_CHAT_IDS"] = "123"
import bot


class BotTest(unittest.TestCase):
    def test_whitelist_and_id(self):
        state = {"subscriptions": {}}
        self.assertIn("未授權", bot.handle_text(999, "/status", state))
        self.assertIn("999", bot.handle_text(999, "/id", state))
        self.assertIn("123", bot.handle_text(123, "/id", state))

    def test_format_items(self):
        text = bot.format_items(
            [{"id": "a", "body": "示範項目 body"}], "測試")
        self.assertIn("示範項目", text)
        self.assertIn("查無", bot.format_items([], "測試"))

    def test_push_only_new(self):
        state = {"subscriptions": {"123": {"keyword": "", "seen_ids": ["old"]}}}
        items = [{"id": "old", "body": "舊"}, {"id": "new", "body": "新項目"}]
        with patch.object(bot, "matching_items", return_value=items), \
             patch.object(bot, "save_state"):
            messages = bot.new_push_messages(state)
        self.assertEqual(len(messages), 1)
        self.assertIn("新項目", messages[0][1])
        self.assertEqual(state["subscriptions"]["123"]["seen_ids"], ["old", "new"])
        # second round: nothing new, deduped
        with patch.object(bot, "matching_items", return_value=items), \
             patch.object(bot, "save_state"):
            self.assertEqual(bot.new_push_messages(state), [])


    def test_control_apply_subsidence_mocked(self):
        def fake_api_get(path, params=None):
            if path == "/api/control-areas":
                return {"level1_features": 1, "level2_features": 11,
                        "note_zh": "以公告地籍為準",
                        "official_links": [{"name_zh": "公告",
                                            "url": "https://example.invalid/"}]}
            if path == "/api/apply":
                return {"process": [{"zh": "確認管制區：x"}, {"zh": "興辦申請：y"}],
                        "fees": {"zh": "登記費 1200"},
                        "counties": [{"county_zh": "桃園市",
                                      "authority_zh": "桃園市政府",
                                      "unit_zh": "水務局水利行政科",
                                      "phone": "03-3033688#3700",
                                      "address_zh": "桃園市桃園區成功路一段32號6樓",
                                      "website": "https://www.tycg.gov.tw/",
                                      "note_zh": ""}]}
            if path == "/api/subsidence":
                return {"gnss": {"rows": [{"station_id": "X", "name": "示範站",
                        "county": "雲林縣", "sen_slope_cm_per_year": -4.2,
                        "first_month": "2015-01", "last_month": "2025-12",
                        "jump_suspected": False}]}}
            raise AssertionError(path)
        with patch.object(bot, "api_get", side_effect=fake_api_get):
            self.assertIn("第一級：1", bot.handle_command("/control", ""))
            self.assertIn("桃園市政府", bot.handle_command("/apply", "桃園市"))
            self.assertIn("非官方速率", bot.handle_command("/subsidence", ""))
            state = {"subscriptions": {}}
            self.assertIn("管制區", bot.handle_text(123, "管制區", state))


if __name__ == "__main__":
    unittest.main()
