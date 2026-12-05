#!/usr/bin/env python3
"""Prepare separate QQ and WeChat import JSON from the original local decrypted sources.

Python >= 3.12, protobuf, zstandard, pycryptodomex. Sources are read locally.
Optional --download-avatars fetches Tencent avatar images only; no messages are uploaded.
Only selected user/chat/message fields enter the import files; source snapshots remain private.
"""
from __future__ import annotations

import argparse
from concurrent.futures import ThreadPoolExecutor, as_completed
from contextlib import closing
import contextlib
import hashlib
import importlib.util
import json
import logging
from pathlib import Path
import re
import sqlite3
import sys
import ssl
from urllib.parse import urlparse
from urllib.request import HTTPRedirectHandler, HTTPSHandler, Request, build_opener


def connect(path):
    db = sqlite3.connect(Path(path).resolve().as_uri() + "?mode=ro", uri=True)
    db.row_factory = sqlite3.Row
    return db


def snapshot(source, target):
    target.parent.mkdir(parents=True, exist_ok=True)
    with closing(connect(source)) as src, closing(sqlite3.connect(target)) as dst:
        src.backup(dst)
    return target


def media_info(row):
    return {key: row[key] for key in ("md5", "file_name", "file_size") if key in row}


def authorized_avatar_url(url):
    parsed = urlparse(url)
    return parsed.scheme == "https" and parsed.hostname in ("wx.qlogo.cn", "wework.qpic.cn")


class AvatarRedirectHandler(HTTPRedirectHandler):
    def redirect_request(self, req, fp, code, msg, headers, newurl):
        # urllib follows redirects automatically; each target needs the same download authorization.
        if not authorized_avatar_url(newurl):
            return None
        return super().redirect_request(req, fp, code, msg, headers, newurl)


def download_avatar(url, context):
    """Download an authorized Tencent avatar; never use a URL's text as image bytes."""
    parsed = urlparse(url)
    if parsed.scheme not in ("http", "https"):
        return None
    url = parsed._replace(scheme="https").geturl()
    if not authorized_avatar_url(url):
        return None
    opener = build_opener(AvatarRedirectHandler(), HTTPSHandler(context=context))
    try:
        with opener.open(Request(url), timeout=15) as response:
            if not response.headers.get_content_type().startswith("image/"):
                return None
            image = response.read()
            return image or None
    except Exception:
        # URLs and transport error details may contain personal identifiers.
        return None


class AssetCollector:
    """Only shared file/image mechanics; no platform identities or message model."""
    def __init__(self, home, download_avatars=False):
        self.home = home
        self.assets, self.avatar_images, self.report = {}, {}, {}
        self.download_avatars = download_avatars

    def asset(self, *, url=None, name=None, mime=None, data=None, state="reference", raw=None):
        # 内容摘要仅用于文件命名和复用，不是导入版本，也不逐次重新校验已有文件。
        checksum = hashlib.sha256(data).hexdigest() if data is not None else None
        key = checksum or hashlib.sha256(json.dumps([url, name, raw], sort_keys=True).encode()).hexdigest()
        relative = None
        is_avatar = (raw or {}).get("kind") in ("avatar", "conversation_avatar")
        if data is not None and is_avatar:
            self.avatar_images[key] = list(data)
        if data is not None and not is_avatar:
            relative = "materials/blobs/" + checksum
            path = self.home / relative
            path.parent.mkdir(parents=True, exist_ok=True)
            if not path.exists():
                path.write_bytes(data)
            if state != "encrypted":
                state = "available"
        self.assets.setdefault(key, dict(path=relative, url=url, name=name, mime_type=mime, state=state, metadata=raw or {}))
        return key

    def avatar(self, key):
        return self.avatar_images.get(key)

    def fetch_avatars(self, keys):
        by_url = {}
        for key in keys:
            if key and key not in self.avatar_images:
                url = self.assets[key].get("url")
                if url:
                    by_url.setdefault(url, []).append(key)
        if not self.download_avatars or not by_url:
            return
        context = ssl.create_default_context()
        downloaded = 0
        with ThreadPoolExecutor(max_workers=12) as pool:
            jobs = {pool.submit(download_avatar, url, context): keys for url, keys in by_url.items()}
            for completed, job in enumerate(as_completed(jobs), 1):
                image = job.result()
                if image is not None:
                    downloaded += 1
                    for key in jobs[job]:
                        self.avatar_images[key] = list(image)
                if completed % 100 == 0 or completed == len(jobs):
                    print(f"Avatar images checked: {completed}/{len(jobs)}", file=sys.stderr)
        self.report["avatars"] = {"requested_urls": len(by_url), "downloaded": downloaded,
                                  "unavailable": len(by_url) - downloaded}


class QqCollector(AssetCollector):
    def __init__(self, owner_uid, home, download_avatars=False):
        super().__init__(home, download_avatars)
        self.owner_uid = owner_uid
        self.users, self.conversations, self.members = {}, {}, {}
        self.messages = []

    def user(self, uid=None, uin=None, nickname=None, remark=None, avatar=None):
        uid = native_id(uid)
        if not uid:
            return None
        entry = self.users.setdefault(uid, dict(uid=uid, uin=None, nickname=None, remark=None, avatar_key=None))
        for field, value in [("uin", native_id(uin)), ("nickname", text(nickname)), ("remark", text(remark)), ("avatar_key", avatar)]:
            if value is not None:
                entry[field] = value
        return uid

    def conversation(self, key, peer_or_group, kind, title=None, avatar=None):
        self.conversations.setdefault(key, dict(key=key, peer_uid=peer_or_group if kind=="private" else None,
            group_id=peer_or_group if kind=="group" else None, kind=kind, name=title, avatar_key=avatar))
        return key

    def member(self, chat_key, uid, card=None):
        if uid:
            entry = self.members.setdefault((chat_key, uid), dict(chat_key=chat_key, uid=uid, card=None))
            if card is not None:
                entry["card"] = card

    def finish(self):
        self.fetch_avatars({item["avatar_key"] for item in [*self.users.values(), *self.conversations.values()]})
        result = dict(owner_uid=self.owner_uid, users=[], contacts=[], chats=[], members=list(self.members.values()), messages=[])
        for user in self.users.values():
            result["users"].append(dict(uid=user["uid"], uin=user["uin"], nickname=user["nickname"], avatar=self.avatar(user["avatar_key"])))
            result["contacts"].append(dict(uid=user["uid"], remark=user["remark"]))
        for chat in self.conversations.values():
            result["chats"].append(dict(key=chat["key"], peer_uid=chat["peer_uid"], group_id=chat["group_id"],
                kind=chat["kind"], name=chat["name"], avatar=self.avatar(chat["avatar_key"])))
        for message in self.messages:
            record = {key:value for key,value in message.items() if key!="assets"}
            record["content"] = dict(message["content"])
            record["content"]["media"] = [dict(part_index=ref["part_index"], variant=ref["variant"], **self.assets[ref["asset_key"]]) for ref in message["assets"]]
            result["messages"].append(record)
        return result


class WeChatCollector(AssetCollector):
    def __init__(self, owner_wxid, home, download_avatars=False):
        super().__init__(home, download_avatars)
        self.owner_wxid = owner_wxid
        self.users, self.conversations, self.members = {}, {}, {}
        self.messages = []

    def user(self, wxid=None, nickname=None, remark=None, avatar=None, wechat_id=None):
        wxid = native_id(wxid)
        if not wxid:
            return None
        entry = self.users.setdefault(wxid, dict(wxid=wxid, wechat_id=None, nickname=None, remark=None, avatar_key=None))
        for field, value in [("wechat_id", text(wechat_id)), ("nickname", text(nickname)), ("remark", text(remark)), ("avatar_key", avatar)]:
            if value is not None:
                entry[field] = value
        return wxid

    def conversation(self, key, talker_id, kind, title=None, avatar=None):
        self.conversations.setdefault(key, dict(talker_id=talker_id, kind=kind, name=title, avatar_key=avatar))
        return key

    def member(self, conversation, wxid, display_name=None):
        if wxid:
            talker_id = self.conversations[conversation]["talker_id"]
            entry = self.members.setdefault((talker_id, wxid), dict(talker_id=talker_id, wxid=wxid, display_name=None))
            if display_name is not None:
                entry["display_name"] = display_name

    def finish(self):
        self.fetch_avatars({item["avatar_key"] for item in [*self.users.values(), *self.conversations.values()]})
        result = dict(owner_wxid=self.owner_wxid, users=[], contacts=[], chats=[], members=list(self.members.values()), messages=[])
        for user in self.users.values():
            result["users"].append(dict(wxid=user["wxid"], wechat_id=user["wechat_id"], nickname=user["nickname"], avatar=self.avatar(user["avatar_key"])))
            result["contacts"].append(dict(wxid=user["wxid"], remark=user["remark"]))
        for chat in self.conversations.values():
            result["chats"].append(dict(talker_id=chat["talker_id"], kind=chat["kind"], name=chat["name"], avatar=self.avatar(chat["avatar_key"])))
        for message in self.messages:
            record = {key:value for key,value in message.items() if key!="assets"}
            record["content"] = dict(message["content"])
            record["content"]["media"] = [dict(part_index=ref["part_index"], variant=ref["variant"], **self.assets[ref["asset_key"]]) for ref in message["assets"]]
            result["messages"].append(record)
        return result


def qq_message(chat_key, sender_uid, display, msg_id, timestamp, sequence, kind, searchable, content):
    return dict(chat_key=chat_key, sender_uid=sender_uid, sender_name=display, msg_id=msg_id,
                timestamp=timestamp or None, seq=sequence, msg_type=int(kind), text=searchable, content=content, assets=[])


def wechat_message(talker_id, sender_wxid, display, server_id, timestamp, sequence, kind, searchable, content):
    return dict(talker_id=talker_id, sender_wxid=sender_wxid, sender_name=display, server_id=server_id,
                timestamp=timestamp or None, seq=sequence, msg_type=int(kind), text=searchable, content=content, assets=[])


def text(value):
    return value if isinstance(value, str) and value.strip() else None

def native_id(value):
    return str(value) if value not in (None, "", 0, "0") else None

def wechat_rejection(server_id, conversation, sessions):
    """Formal import follows the original scope and requires the native server ID."""
    if conversation not in sessions:
        return "not_in_session_table"
    if not isinstance(server_id, int) or isinstance(server_id, bool) or server_id <= 0:
        return "invalid_server_id"
    return None

def qq(config, out, home, download_avatars=False):
    source = snapshot(config["plain_db"], out / "qq/nt_msg_plain.db")
    sys.path.insert(0, config["tool_dir"])
    spec = importlib.util.spec_from_file_location("original_qq_export", Path(config["tool_dir"]) / "3.export.py")
    exporter = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(exporter)
    export = out / "qq/nt_msg_export.db"
    with (out / "qq-export.log").open("w", encoding="utf8") as log:
        logging.getLogger().handlers.clear()
        logging.basicConfig(stream=log, level=logging.WARNING, force=True)
        with contextlib.redirect_stdout(log), contextlib.redirect_stderr(log):
            exporter.export_database(str(source), str(export), 5000)
    owner = config["owner_uid"]
    collector = QqCollector(owner, home, download_avatars)
    collector.user(config["owner_uid"], config["owner_uin"])
    from google.protobuf.json_format import MessageToDict
    from msgdb.proto.group_40900_pb2 import Body
    excluded = {"invalid_message_id": 0, "missing_conversation_id": 0}
    with connect(source) as db, connect(export) as parsed:
        owner_candidates = {(str(row[0]), str(row[1])) for row in db.execute(
            'select distinct "40020", "40033" from c2c_msg_table where "40013" in (1,2,3)')
            if row[0] and row[1] and row[1] > 0}
        if owner_candidates != {(config["owner_uid"], config["owner_uin"])}:
            raise ValueError("QQ owner does not match source account evidence")
        for raw_table, export_table, kind, peer_column in [
            ("c2c_msg_table", "c2c_messages", "private", "peer_uid"),
            ("group_msg_table", "group_messages", "group", "group_id"),
        ]:
            decoded = {str(row["msg_id"]): dict(row) for row in parsed.execute(f"select * from {export_table}")} if export_table else {}
            for row in db.execute(f'select rowid as _source_rowid, * from "{raw_table}" order by "40050", rowid'):
                msg_id = native_id(row["40001"])
                item = decoded.get(str(row["40001"]), {})
                peer = native_id(row["40021"])
                if not msg_id:
                    excluded["invalid_message_id"] += 1
                    continue
                if not peer:
                    excluded["missing_conversation_id"] += 1
                    continue
                key = kind + ":" + peer
                conv = collector.conversation(key, peer, kind)
                nickname = text(row["40093"]) if kind == "group" else None
                sender = collector.user(row["40020"], row["40033"], nickname=nickname)
                display = text(row["40090"]) or text(row["40093"])
                if kind == "group":
                    collector.member(conv, sender, card=text(row["40090"]))
                elif peer:
                    collector.user(peer, row["40030"])
                payload = json.loads(item["content"]) if item.get("content") else {}
                forward = None
                if isinstance(row["40900"], bytes) and row["40900"]:
                    try:
                        body = Body.FromString(row["40900"])
                        forward = MessageToDict(body, preserving_proto_field_name=True)
                    except Exception:
                        # 保留无法解释的转发标记；不把内层作者当作外层发送者。
                        forward = {"parse_status": "unsupported"}
                content = {"parts": payload.get("segments", [payload]), "decoded": payload, "forward_cache": forward}
                entry = qq_message(conv, sender, display, msg_id, row["40050"], row["40003"], row["40011"], item.get("text"), content)
                # 富媒体引用与原始协议一起保留；没有文件本体时不标记为 available。
                for index, part in enumerate(content["parts"]):
                    if isinstance(part, dict) and any(field in part for field in ("filename", "file_name", "url", "file_id", "md5", "file_md5")):
                        asset = collector.asset(url=text(part.get("url")), name=text(part.get("filename")) or text(part.get("file_name")), raw=part)
                        entry["assets"].append(dict(part_index=index, variant="source", asset_key=asset))
                collector.messages.append(entry)
        collector.report = excluded
    return collector.finish(), collector.report

def wechat(config, out, home, download_avatars=False):
    target = out / "wechat"
    files = []
    root = Path(config["db_storage"])
    for directory in ["contact", "session", "message", "head_image", "hardlink"]:
        for path in sorted((root / directory).glob("*.db")):
            logical = path.relative_to(root).as_posix()
            files.append((logical, snapshot(path, target / logical)))
    sys.path.insert(0, config["tool_dir"])
    from wx4.reader import open_data
    from wx4.media import decode_dat
    owner = config["owner_uid"]
    collector = WeChatCollector(owner, home, download_avatars)
    collector.user(config["owner_uid"])
    account_name = Path(config["account_dir"]).name
    if account_name != config["owner_uid"] and not account_name.startswith(config["owner_uid"] + "_"):
        raise ValueError("WeChat owner does not match original account directory")
    data = open_data(str(target), config["owner_uid"], account_dir=config["account_dir"])
    known = set()
    contact_by_id = {}
    contact_rows = {}
    group_rows = []
    avatars = {}
    head_db = target / "head_image/head_image.db"
    if head_db.exists():
        with connect(head_db) as db:
            for row in db.execute("select * from head_image"):
                if row["image_buffer"]:
                    avatars[row["username"]] = collector.asset(data=bytes(row["image_buffer"]),
                        raw={"kind": "avatar"})
    with connect(target / "contact/contact.db") as db:
        for table in ["contact", "stranger"]:
            for row in db.execute(f"select * from {table}"):
                uid = row["username"]
                if not uid:
                    continue
                known.add(uid)
                contact_by_id[row["id"]] = uid
                contact_rows[uid] = dict(row)
                if uid.endswith("@chatroom"):
                    continue
                url = text(row["big_head_url"]) or text(row["small_head_url"])
                avatar = avatars.get(uid) or (collector.asset(url=url, raw={"kind": "avatar"}) if url else None)
                collector.user(uid, nickname=row["nick_name"], remark=row["remark"], wechat_id=text(row["alias"]), avatar=avatar)
        group_rows = [dict(row) for row in db.execute("select * from chat_room")]
        member_rows = [dict(row) for row in db.execute("select * from chatroom_member")]
    with connect(target / "session/session.db") as db:
        sessions = {row["username"]: True for row in db.execute("select * from SessionTable") if row["username"]}
    known.update(sessions)
    name_maps = {}
    shards = []
    for logical, path in files:
        if re.fullmatch(r"message/(?:biz_)?message_\d+\.db", logical):
            db = connect(path)
            names = {row[0]: row[1] for row in db.execute("select rowid,user_name from Name2Id")}
            known.update(value for value in names.values() if value)
            name_maps[logical] = names
            shards.append((logical, db))
    hashed = {"Msg_" + hashlib.md5(uid.encode()).hexdigest(): uid for uid in known}
    room_map = {row["id"]: row["username"] for row in group_rows}
    asset_index = {}
    cache = Path(config["account_dir"]) / "msg"
    for path in cache.rglob("*"):
        if path.is_file():
            asset_index.setdefault(path.stem.lower(), []).append(path)
    hardlinks = {}
    hardlink_db = target / "hardlink/hardlink.db"
    if hardlink_db.exists():
        with connect(hardlink_db) as db:
            for table in ["image_hardlink_info_v4", "file_hardlink_info_v4", "video_hardlink_info_v4"]:
                for row in db.execute(f"select * from {table}"):
                    if row["md5"]:
                        hardlinks.setdefault(row["md5"].lower(), []).append(dict(row))
    excluded = {"not_in_session_table": 0, "invalid_server_id": 0}
    try:
        for logical, db in shards:
            for (table,) in db.execute("select name from sqlite_master where type = 'table' and name glob 'Msg_*'"):
                if not re.fullmatch(r"Msg_[0-9a-fA-F]{32}", table):
                    raise ValueError("Unexpected WeChat message table name")
                uid = hashed.get(table)
                # 延续原导入范围：缺少有效会话来源的表只留在原始快照，不生成兜底会话。
                if uid not in sessions:
                    excluded["not_in_session_table"] += db.execute(f'select count(*) from "{table}"').fetchone()[0]
                    continue
                kind = "group" if uid.endswith("@chatroom") else "private"
                key = kind + ":" + uid
                info = contact_rows.get(uid, {})
                url = text(info.get("big_head_url")) or text(info.get("small_head_url"))
                avatar = avatars.get(uid) or (collector.asset(url=url, raw={"kind": "conversation_avatar"}) if url else None)
                conv = collector.conversation(key, uid, kind, title=text(info.get("remark")) or text(info.get("nick_name")),
                    avatar=avatar)
                for row in db.execute(f'select rowid as _source_rowid,* from "{table}" order by create_time,sort_seq,rowid'):
                    reason = wechat_rejection(row["server_id"], uid, sessions)
                    if reason:
                        excluded[reason] += 1
                        continue
                    decoded = data._build_msg(row, name_maps[logical], uid, 0)
                    sender_uid = decoded.get("sender_wxid")
                    sender = collector.user(sender_uid)
                    display = text(decoded.get("sender")) if sender else None
                    if kind == "group":
                        collector.member(conv, sender)
                    platform_id = native_id(row["server_id"])
                    content = {"parts": [{"type": decoded.get("kind", "other"), "content": decoded["content"]}],
                        "decoded": decoded}
                    entry = wechat_message(uid, sender, display, platform_id, row["create_time"], row["sort_seq"], row["local_type"], decoded.get("text"), content)
                    if decoded["type"] == 34 and uid and platform_id:
                        voice = data.voice_blob(uid, int(platform_id))
                        if voice:
                            asset = collector.asset(data=bytes(voice), mime="audio/silk", name=platform_id + ".silk", raw={"kind": "voice"})
                            entry["assets"].append(dict(part_index=0, variant="original_voice", asset_key=asset))
                    if decoded["type"] in (3, 43, 62, 49, 11002):
                        hashes = re.findall(r"\b[0-9a-fA-F]{32}\b", decoded["content"] + " " + decoded.get("packed_hex", ""))
                        for checksum in dict.fromkeys(value.lower() for value in hashes):
                            matches = [path for suffix in ("", "_h", "_t") for path in asset_index.get(checksum + suffix, [])]
                            for link in hardlinks.get(checksum, []):
                                filename = text(link.get("file_name"))
                                candidates = asset_index.get(Path(filename).stem.lower(), []) if filename else []
                                verified = [path for path in candidates if path.name == filename and path.stat().st_size == link.get("file_size")]
                                if len(verified) == 1:
                                    matches.extend(verified)
                            matches = list(dict.fromkeys(matches))
                            if not matches:
                                asset = collector.asset(state="missing", raw={"kind": "message_media", "md5": checksum, "hardlinks": [media_info(row) for row in hardlinks.get(checksum, [])]})
                                entry["assets"].append(dict(part_index=0, variant="missing:" + checksum, asset_key=asset))
                            for index, path in enumerate(matches):
                                raw = path.read_bytes()
                                encrypted = path.suffix.lower() == ".dat"
                                asset = collector.asset(data=raw, name=path.name, state="encrypted" if encrypted else "available", raw={"kind": "cached_media"})
                                entry["assets"].append(dict(part_index=0, variant="cache:" + checksum + ":" + str(index), asset_key=asset))
                                if encrypted:
                                    decoded_image = decode_dat(raw)
                                    if decoded_image is not None:
                                        derived = collector.asset(data=decoded_image, raw={"kind": "decoded_image", "original_asset": asset})
                                        entry["assets"].append(dict(part_index=0, variant="decoded:" + checksum + ":" + str(index), asset_key=derived))
                    collector.messages.append(entry)
        # 当前未解析 RoomData/ext_buffer 中的群名片；这里只关联可确认的成员身份。
        # 未解析字段留在本轮源库快照，不宣称已写入规范化消息 JSON 或应用数据库。
        for member in member_rows:
            room, user = room_map.get(member["room_id"]), contact_by_id.get(member["member_id"])
            conv = "group:" + room if room else None
            if conv in collector.conversations and user:
                collector.member(conv, collector.user(user))
        collector.report = excluded
    finally:
        for _, db in shards:
            db.close()
        data.close()
    return collector.finish(), collector.report

def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--sources", type=Path, required=True)
    parser.add_argument("--out", type=Path, required=True)
    parser.add_argument("--home", type=Path, required=True)
    parser.add_argument("--download-avatars", action="store_true", help="Download Tencent avatar images; no chat data is sent")
    args = parser.parse_args()
    args.out.mkdir(parents=True, exist_ok=False)
    config = json.loads(args.sources.read_text("utf8"))
    report = {}
    for platform, prepare in [("qq", qq), ("wechat", wechat)]:
        records, excluded = prepare(config[platform], args.out, args.home.resolve(), args.download_avatars)
        with (args.out / (platform + ".json")).open("x", encoding="utf8") as stream:
            json.dump(records, stream, ensure_ascii=False, separators=(",", ":"))
        report[platform] = {field: len(records[field]) for field in ("users", "contacts", "chats", "members", "messages")}
        report[platform]["excluded"] = {key: value for key, value in excluded.items() if key != "avatars"}
        if "avatars" in excluded:
            report[platform]["avatars"] = excluded["avatars"]
    (args.out / "preparation-report.json").write_text(json.dumps(report, indent=2), "utf8")
    print(json.dumps(report))


if __name__ == "__main__":
    main()
