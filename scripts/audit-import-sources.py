"""Replay the existing QQ export and inspect source schemas without printing private values."""
import argparse
import contextlib
import importlib.util
import json
import hashlib
import logging
from pathlib import Path
import sqlite3
import sys


def connect(path):
    return sqlite3.connect(path.resolve().as_uri() + "?mode=ro", uri=True)


def quote(name):
    return '"' + name.replace('"', '""') + '"'


def inspect(path, tables):
    result = {}
    with connect(path) as db:
        present = {row[0] for row in db.execute("select name from sqlite_master where type='table'")}
        for table in tables:
            if table not in present:
                continue
            columns = [row[1] for row in db.execute("pragma table_info(" + quote(table) + ")")]
            info = {"rows": db.execute("select count(*) from " + quote(table)).fetchone()[0], "columns": columns}
            coverage = {}
            for field in ("username", "remark", "nick_name", "alias", "big_head_url", "small_head_url", "ext_buffer", "voice_data", "40093", "40900", "40800", "direction", "sender_uid", "sender_qq", "text", "content"):
                if field in columns:
                    column = quote(field)
                    coverage[field] = db.execute("select count(*) from " + quote(table) + " where " + column + " is not null and length(cast(" + column + " as blob)) > 0").fetchone()[0]
            info["nonempty"] = coverage
            result[table] = info
    return result



def audit_extra(root):
    from msgdb.proto import group_40900_pb2
    report={}
    with sqlite3.connect((root/'tools/qq-db/nt_msg_plain.db').resolve().as_uri()+'?mode=ro',uri=True) as db:
     for table in ('c2c_msg_table','group_msg_table'):
      result={'direct_name_text':0,'proto_records':0,'parsed_proto_records':0,'proto_sender_names':0}
      for name,blob in db.execute(f'select "40093","40900" from {table}'):
       if isinstance(name,str) and name.strip():result['direct_name_text']+=1
       if blob:
        result['proto_records']+=1
        try:
         body=group_40900_pb2.Body();body.ParseFromString(blob)
         result['parsed_proto_records']+=1
         result['proto_sender_names']+=sum(bool(item.sender_name) for item in body.content)
        except Exception: pass
      report[table]=result
    wechat=root/'tools/wechatmsg-4x/WeChatMsg-4x/app/DataBase/decrypted'
    with sqlite3.connect((wechat/'session/session.db').resolve().as_uri()+'?mode=ro',uri=True) as db:
     sessions=[row[0] for row in db.execute('select username from SessionTable') if row[0]]
    tables={'Msg_'+hashlib.md5(session.encode()).hexdigest():session for session in sessions}
    seen=set();matched=missing=duplicates=unreferenced=0
    for path in (wechat/'message').glob('*.db'):
     with sqlite3.connect(path.resolve().as_uri()+'?mode=ro',uri=True) as db:
      for (table,) in db.execute("select name from sqlite_master where type='table' and name like 'Msg_%'"):
       if table not in tables:
        unreferenced+=db.execute(f'select count(*) from "{table}"').fetchone()[0];continue
       for (server_id,) in db.execute(f'select server_id from "{table}"'):
        matched+=1
        if not server_id:missing+=1;continue
        key=(tables[table],server_id)
        if key in seen:duplicates+=1
        seen.add(key)
    report['wechat_keys']={'matched_source_rows':matched,'without_server_id':missing,'duplicate_native_keys':duplicates,'unreferenced_table_rows':unreferenced,'unique_native_keys':len(seen)}
    return report

def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("--root", type=Path, required=True)
    parser.add_argument("--out", type=Path, required=True)
    args = parser.parse_args()
    root, out = args.root.resolve(), args.out.resolve()
    out.mkdir(parents=True, exist_ok=False)
    tool = root / "tools/qq-db/nt_msg_db_util"
    sys.path.insert(0, str(tool))
    spec = importlib.util.spec_from_file_location("qq_export_replay", tool / "3.export.py")
    module = importlib.util.module_from_spec(spec)
    # Third-party diagnostics stay local; only our aggregate report is printed.
    with (out / "qq-export.log").open("w", encoding="utf-8") as log:
        with contextlib.redirect_stdout(log), contextlib.redirect_stderr(log):
            spec.loader.exec_module(module)
            logging.disable(logging.CRITICAL)
            module.export_database(str(root / "tools/qq-db/nt_msg_plain.db"), str(out / "qq-replay.db"), 5000)
    report = {"qq_plain": inspect(root / "tools/qq-db/nt_msg_plain.db", ["c2c_msg_table", "group_msg_table"]), "qq_replay": inspect(out / "qq-replay.db", ["c2c_messages", "group_messages"])}
    wechat = root / "tools/wechatmsg-4x/WeChatMsg-4x/app/DataBase/decrypted"
    report["wechat_contact"] = inspect(wechat / "contact/contact.db", ["contact", "stranger", "chat_room", "chatroom_member"])
    report["wechat_session"] = inspect(wechat / "session/session.db", ["SessionTable"])
    report["wechat_message_shards"] = []
    report["wechat_voice"] = []
    for path in sorted((wechat / "message").glob("*.db")):
        with connect(path) as db:
            tables = [row[0] for row in db.execute("select name from sqlite_master where type='table'")]
        message_tables = [table for table in tables if table.startswith("Msg_")]
        if message_tables:
            with connect(path) as db:
                rows = sum(db.execute("select count(*) from " + quote(table)).fetchone()[0] for table in message_tables)
                columns = [row[1] for row in db.execute("pragma table_info(" + quote(message_tables[0]) + ")")]
            report["wechat_message_shards"].append({"file": path.name, "tables": len(message_tables), "rows": rows, "columns": columns})
        if "VoiceInfo" in tables:
            report["wechat_voice"].append(inspect(path, ["VoiceInfo"]))
    report["extra"] = audit_extra(root)
    (out / "source-audit.json").write_text(json.dumps(report, ensure_ascii=False, indent=2), encoding="utf-8")
    print(json.dumps(report, ensure_ascii=False))


if __name__ == "__main__":
    main()
