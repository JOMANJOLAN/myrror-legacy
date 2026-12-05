"""Fictional checks for native import fields and media references; no private sources."""
import importlib.util
import json
from pathlib import Path
import tempfile
import unittest
from unittest.mock import patch
from email.message import Message
from io import BytesIO

spec = importlib.util.spec_from_file_location("prepare", Path(__file__).with_name("prepare-chats.py"))
prepare = importlib.util.module_from_spec(spec)
spec.loader.exec_module(prepare)

class PlatformPreparationTests(unittest.TestCase):
    def test_no_platform_switching_collector_remains(self):
        self.assertFalse(hasattr(prepare, "ChatCollector"))
        self.assertFalse(hasattr(prepare, "message"))

    def test_invalid_wechat_messages_are_still_excluded(self):
        sessions = {"peer": True}
        for value in [None, 0, -1, "123", True]:
            self.assertEqual(prepare.wechat_rejection(value, "peer", sessions), "invalid_server_id")
        self.assertEqual(prepare.wechat_rejection(123, "unknown", sessions), "not_in_session_table")
        self.assertIsNone(prepare.wechat_rejection(123, "peer", sessions))

    def test_platform_fields_alias_and_media_are_preserved_without_a_version(self):
        with tempfile.TemporaryDirectory(prefix="myrror-chats-") as directory:
            data = prepare.WeChatCollector("self", Path(directory))
            data.user("self")
            peer = data.user("peer", nickname="display", remark="remark", wechat_id="public-id")
            data.conversation("private:peer", "peer", "private")
            entry = prepare.wechat_message("peer", peer, "snapshot", "123", 100, 7, 1, "hello", {"parts":[]})
            asset = data.asset(name="example.silk", data=b"fictional media", mime="audio/silk")
            entry["assets"].append(dict(part_index=0, variant="voice", asset_key=asset))
            data.messages.append(entry)
            result = data.finish()
            self.assertNotIn("version", result)
            self.assertNotIn("platform", result)
            self.assertNotIn("assets", result)
            self.assertEqual(result["users"][1]["wechat_id"], "public-id")
            self.assertEqual(result["contacts"][1]["remark"], "remark")
            self.assertEqual(result["messages"][0]["sender_wxid"], "peer")
            self.assertEqual(result["messages"][0]["timestamp"], 100)
            self.assertEqual(result["messages"][0]["seq"], 7)
            media = result["messages"][0]["content"]["media"][0]
            self.assertEqual((Path(directory)/media["path"]).read_bytes(), b"fictional media")
            json.dumps(result)

    def test_cached_avatar_is_image_bytes_in_json(self):
        with tempfile.TemporaryDirectory(prefix="myrror-avatar-") as directory:
            data = prepare.WeChatCollector("self", Path(directory))
            image = b"\x89PNG\r\n\x1a\nfictional-image"
            avatar = data.asset(data=image, raw={"kind": "avatar"})
            data.user("self", avatar=avatar)
            data.conversation("private:peer", "peer", "private", avatar=avatar)
            result = data.finish()
            self.assertEqual(result["users"][0]["avatar"], list(image))
            self.assertEqual(result["chats"][0]["avatar"], list(image))
            self.assertEqual(json.loads(json.dumps(result))["users"][0]["avatar"], list(image))

    def test_remote_avatar_is_not_saved_as_url_bytes_without_download(self):
        data = prepare.WeChatCollector("self", Path("."))
        avatar = data.asset(url="https://wx.qlogo.cn/fictional", raw={"kind": "avatar"})
        data.user("self", avatar=avatar)
        self.assertIsNone(data.finish()["users"][0]["avatar"])

    def test_downloaded_avatar_is_deduplicated_and_non_images_are_rejected(self):
        data = prepare.WeChatCollector("self", Path("."), download_avatars=True)
        url = "https://wx.qlogo.cn/fictional"
        avatar = data.asset(url=url, raw={"kind": "avatar"})
        data.user("self", avatar=avatar)
        data.user("peer", avatar=avatar)
        with patch.object(prepare, "download_avatar", return_value=b"fictional-image") as fetch:
            result = data.finish()
            fetch.assert_called_once()
        self.assertEqual(result["users"][0]["avatar"], list(b"fictional-image"))
        self.assertEqual(result["users"][1]["avatar"], list(b"fictional-image"))
        self.assertEqual(data.report["avatars"]["downloaded"], 1)
        response = BytesIO(b"<html>not an image</html>")
        response.headers = Message()
        response.headers["Content-Type"] = "text/html"
        with patch.object(prepare, "build_opener") as opener:
            opener.return_value.open.return_value = response
            self.assertIsNone(prepare.download_avatar(url, None))
        with patch.object(prepare, "build_opener") as opener:
            opener.return_value.open.side_effect = TimeoutError
            self.assertIsNone(prepare.download_avatar(url, None))
        with patch.object(prepare, "build_opener") as fetch:
            self.assertIsNone(prepare.download_avatar("https://example.com/avatar", None))
            fetch.assert_not_called()

    def test_avatar_redirects_cannot_leave_authorized_https_hosts(self):
        handler = prepare.AvatarRedirectHandler()
        request = prepare.Request("https://wx.qlogo.cn/fictional")
        for target in ["https://example.com/avatar", "http://wx.qlogo.cn/avatar"]:
            self.assertIsNone(handler.redirect_request(request, None, 302, "Found", {}, target))
        redirected = handler.redirect_request(request, None, 302, "Found", {}, "https://wework.qpic.cn/avatar")
        self.assertEqual(redirected.full_url, "https://wework.qpic.cn/avatar")

    def test_qq_keeps_uid_when_qq_number_is_missing(self):
        data = prepare.QqCollector("self", Path("."))
        data.user("self", "10001")
        data.user("peer")
        result = data.finish()
        self.assertEqual(result["users"][1]["uid"], "peer")
        self.assertIsNone(result["users"][1]["uin"])

if __name__ == "__main__":
    unittest.main()
