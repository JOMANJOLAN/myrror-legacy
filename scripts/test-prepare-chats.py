"""Fictional checks for native import fields and media references; no private sources."""
import importlib.util
import json
import sqlite3
import sys
import types
from contextlib import closing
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

    def test_qq_raw_source_maps_owner_group_names_and_preserves_source_limits(self):
        with tempfile.TemporaryDirectory(prefix="myrror-qq-source-") as directory:
            root = Path(directory)
            tool = root / "tool"
            tool.mkdir()
            # This exporter fixture supplies only parsed message content. Identity mapping
            # must still be taken from the raw QQ source columns by the real qq() path.
            (tool / "3.export.py").write_text("""
import sqlite3, json
from contextlib import closing
def export_database(source, target, batch):
    with closing(sqlite3.connect(source)) as src, closing(sqlite3.connect(target)) as dst:
        for raw, parsed in [('c2c_msg_table','c2c_messages'),('group_msg_table','group_messages')]:
            dst.execute('create table '+parsed+'(msg_id text,content text,text text)')
            for row in src.execute('select "40001" from '+raw):
                dst.execute('insert into '+parsed+' values(?,?,?)',(str(row[0]),json.dumps({'segments':[{'text':'fixture'}]}),'fixture'))
        dst.commit()
""", encoding="utf8")
            columns = ['40001','40020','40033','40013','40021','40030','40093','40090','40050','40003','40011','40900']
            source = root / "source.db"
            with closing(sqlite3.connect(source)) as db:
                for table in ['c2c_msg_table','group_msg_table']:
                    db.execute('create table '+table+'('+','.join('"'+c+'"' for c in columns)+')')
                rows = [
                    ('c2c_msg_table', ('100','u_self',10001,1,'u_peer',10002,'private nickname or remark',None,10,1,2,None)),
                    ('group_msg_table', ('101','u_peer',10002,4,'20001',None,'Peer nickname','First group card',20,1,2,None)),
                    ('group_msg_table', ('102','u_peer',10002,4,'20002',None,'Peer nickname','Second group card',30,1,2,None)),
                ]
                for table,row in rows:
                    db.execute('insert into '+table+' values('+','.join('?' for _ in columns)+')',row)
                db.commit()
            fake_json = types.ModuleType('google.protobuf.json_format')
            fake_json.MessageToDict = lambda *args, **kwargs: {}
            fake_body = types.ModuleType('msgdb.proto.group_40900_pb2')
            fake_body.Body = object
            config = dict(plain_db=str(source), tool_dir=str(tool), owner_uid='u_self', owner_uin='10001')
            out=root/'prepared'; out.mkdir()
            original_path=sys.path[:]
            try:
                with patch.dict(sys.modules, {'google.protobuf.json_format':fake_json,'msgdb.proto.group_40900_pb2':fake_body}):
                    data,report=prepare.qq(config,out,root/'home')
            finally:
                sys.path[:]=original_path
            users={user['uid']:user for user in data['users']}
            self.assertEqual(data['owner_uid'],'u_self')
            self.assertEqual(users['u_self']['uin'],'10001')
            self.assertIsNone(users['u_self']['nickname'])
            self.assertEqual(users['u_peer']['nickname'],'Peer nickname')
            self.assertEqual(users['u_peer']['uin'],'10002')
            cards={(m['chat_key'],m['uid']):m['card'] for m in data['members']}
            self.assertEqual(cards[('group:20001','u_peer')],'First group card')
            self.assertEqual(cards[('group:20002','u_peer')],'Second group card')
            self.assertTrue(all(contact['remark'] is None for contact in data['contacts']))
            self.assertEqual(len(data['messages']),3)
            self.assertEqual(data['messages'][0]['sender_uid'],'u_self')
            self.assertEqual(data['messages'][0]['sender_name'],'private nickname or remark')
            self.assertEqual(report['invalid_message_id'],0)
            # Wrong owner configuration must fail against source direction evidence.
            config['owner_uin']='99999'
            second=root/'wrong-owner'; second.mkdir()
            original_path=sys.path[:]
            try:
                with patch.dict(sys.modules, {'google.protobuf.json_format':fake_json,'msgdb.proto.group_40900_pb2':fake_body}):
                    with self.assertRaisesRegex(ValueError,'owner does not match'):
                        prepare.qq(config,second,root/'home')
            finally:
                sys.path[:]=original_path

    def test_qq_keeps_uid_when_qq_number_is_missing(self):
        data = prepare.QqCollector("self", Path("."))
        data.user("self", "10001")
        data.user("peer")
        result = data.finish()
        self.assertEqual(result["users"][1]["uid"], "peer")
        self.assertIsNone(result["users"][1]["uin"])

if __name__ == "__main__":
    unittest.main()
