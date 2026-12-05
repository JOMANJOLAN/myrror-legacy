#!/usr/bin/env python3
"""Verify QQ and WeChat independently across fresh snapshots using native composite keys."""
import argparse
from contextlib import closing
import json
from pathlib import Path
import sqlite3


def qq_rows(db):
    return list(db.execute("""
        select m.chat_id, owner.uid, c.kind,
            case c.kind when 'private' then c.peer_uid else c.group_id end, m.msg_id
        from qq_messages m join qq_chats c on c.id=m.chat_id
        join qq_users owner on owner.id=c.owner_id
    """))


def wechat_rows(db):
    return list(db.execute("""
        select m.chat_id, owner.wxid, c.kind, c.talker_id, m.server_id
        from wechat_messages m join wechat_chats c on c.id=m.chat_id
        join wechat_users owner on owner.id=c.owner_id
    """))


def qq_input_keys(records):
    chats = {chat['key']: (chat['kind'], chat['peer_uid'] if chat['kind']=='private' else chat['group_id'])
             for chat in records['chats']}
    return [(records['owner_uid'], *chats[message['chat_key']], message['msg_id'])
            for message in records['messages']]


def wechat_input_keys(records):
    chats = {chat['talker_id']: chat['kind'] for chat in records['chats']}
    return [(records['owner_wxid'], chats[message['talker_id']], message['talker_id'], message['server_id'])
            for message in records['messages']]


def verify_keys(baseline, rows, input_keys, current_user_ids):
    # This helper compares sets only; it never combines QQ and WeChat messages.
    before = {tuple(row[1:]): row[0] for row in baseline['messages']}
    after = {tuple(row[1:]): row[0] for row in rows}
    incoming = set(input_keys)
    assert len(incoming)==len(input_keys), 'Snapshot contains duplicate native keys'
    assert len(after)==len(rows), 'Database contains duplicate native keys'
    assert all(after.get(key)==chat for key,chat in before.items()), 'Existing message key or chat UUID changed'
    assert set(baseline['user_ids']).issubset(current_user_ids), 'Existing user UUID lost'
    assert set(after)==set(before)|incoming, 'Message keys differ from old/snapshot union'
    expected_new=len(incoming-before.keys())
    actual_new=len(after.keys()-before.keys())
    assert actual_new==expected_new, 'Unexpected new message count'
    return {'snapshot_messages':len(incoming), 'already_present':len(incoming&before.keys()),
            'expected_new':expected_new, 'actual_new':actual_new,
            'preserved_message_keys':len(before), 'preserved_user_uuids':len(baseline['user_ids']),
            'total_messages':len(after)}


def main():
    parser=argparse.ArgumentParser(description=__doc__)
    parser.add_argument('mode', choices=['baseline','verify'])
    parser.add_argument('--home',type=Path,required=True)
    parser.add_argument('--before',type=Path,required=True)
    parser.add_argument('--qq-input',type=Path)
    parser.add_argument('--wechat-input',type=Path)
    parser.add_argument('--out',type=Path)
    args=parser.parse_args()
    database=args.home/'myrror.db'
    if not database.is_file():
        parser.error('database must already exist; do not create it through the verifier')
    if args.mode=='verify' and (args.qq_input is None or args.wechat_input is None):
        parser.error('verify requires --qq-input and --wechat-input')
    with closing(sqlite3.connect(database.resolve().as_uri()+'?mode=ro',uri=True)) as db:
        qq_users={row[0] for row in db.execute('select id from qq_users')}
        wechat_users={row[0] for row in db.execute('select id from wechat_users')}
        if args.mode=='baseline':
            baseline={'qq':{'messages':qq_rows(db),'user_ids':sorted(qq_users)},
                      'wechat':{'messages':wechat_rows(db),'user_ids':sorted(wechat_users)}}
            args.before.write_text(json.dumps(baseline),'utf8')
            with closing(sqlite3.connect(args.before.with_suffix('.db'))) as backup:
                db.backup(backup)
            print(json.dumps({'qq_messages':len(baseline['qq']['messages']),
                              'wechat_messages':len(baseline['wechat']['messages']),'backup_created':True}))
            return
        baseline=json.loads(args.before.read_text('utf8'))
        qq_input=json.loads(args.qq_input.read_text('utf8'))
        wechat_input=json.loads(args.wechat_input.read_text('utf8'))
        report={
            'qq':verify_keys(baseline['qq'],qq_rows(db),qq_input_keys(qq_input),qq_users),
            'wechat':verify_keys(baseline['wechat'],wechat_rows(db),wechat_input_keys(wechat_input),wechat_users),
        }
        assert not db.execute('pragma foreign_key_check').fetchall()
        assert db.execute('pragma integrity_check').fetchall()==[('ok',)]
        result={'platforms':report,'integrity':'ok'}
        if args.out: args.out.write_text(json.dumps(result,indent=2),'utf8')
        print(json.dumps(result))


if __name__=='__main__':
    main()
