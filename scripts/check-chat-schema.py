"""Check the platform schema with fictional users and native message IDs."""
from pathlib import Path
import sqlite3

root=Path(__file__).resolve().parents[1]
db=sqlite3.connect(':memory:')
db.execute('pragma foreign_keys=on')
db.executescript((root/'migrations/0001_init.sql').read_text('utf8'))
for platform,native in [('qq','uid'),('wechat','wxid')]:
    db.executemany(f'insert into {platform}_users(id,{native},nickname) values(?,?,?)',[(platform+'-self','self','same'),(platform+'-peer','peer','same')])
    db.execute(f'insert into {platform}_contacts values(?,?,?)',(platform+'-self',platform+'-peer','remark'))
db.execute("insert into qq_chats(id,owner_id,kind,group_id) values('qq-chat','qq-self','group','10001')")
db.execute("insert into wechat_chats(id,owner_id,talker_id,kind) values('wx-chat','wechat-self','peer','private')")
for platform,chat,native in [('qq','qq-chat','msg_id'),('wechat','wx-chat','server_id')]:
    sql=f"insert into {platform}_messages(chat_id,{native},sender_id,timestamp,msg_type,text,content_json) values(?,?,?,?,?,?,?) on conflict(chat_id,{native}) do update set text=excluded.text"
    db.execute(sql,(chat,'123',platform+'-peer',100,1,'first','{}'))
    db.execute(sql,(chat,'123',platform+'-peer',100,1,'updated','{}'))
    assert db.execute(f'select {native},text from {platform}_messages').fetchall()==[('123','updated')]
assert not db.execute('pragma foreign_key_check').fetchall()
assert db.execute("select count(*) from sqlite_master where type='table' and name glob 'chat_*'").fetchone()[0]==0
print('Platform schema check passed: separate native users/messages, native composite primary keys, idempotent upsert, and foreign keys.')
