"""Fictional checks for independent QQ and WeChat native-key verification."""
from contextlib import closing
import json
from pathlib import Path
import sqlite3
import subprocess
import sys
import tempfile
import unittest

ROOT=Path(__file__).resolve().parents[1]
SCRIPT=ROOT/'scripts/verify-chat-refresh.py'


class VerificationTests(unittest.TestCase):
    def command(self,*args):
        return subprocess.run([sys.executable,str(SCRIPT),*map(str,args)],capture_output=True,text=True)

    def test_first_import_and_refresh_keep_platform_key_spaces_separate(self):
        with tempfile.TemporaryDirectory(prefix='myrror-verify-') as directory:
            home=Path(directory)
            with closing(sqlite3.connect(home/'myrror.db')) as db:
                db.executescript((ROOT/'migrations/0001_init.sql').read_text('utf8'))
                db.execute("insert into qq_users(id,uid) values('q-owner','self')")
                db.execute("insert into wechat_users(id,wxid) values('w-owner','self')")
                db.execute("insert into qq_chats(id,owner_id,kind,group_id) values('same-chat','q-owner','group','20001')")
                db.execute("insert into wechat_chats(id,owner_id,kind,talker_id) values('same-chat','w-owner','group','20001')")
                db.commit()
            qq={'owner_uid':'self','chats':[{'key':'group:20001','kind':'group','group_id':'20001'}],
                'messages':[{'chat_key':'group:20001','msg_id':'1'}]}
            wechat={'owner_wxid':'self','chats':[{'talker_id':'20001','kind':'group'}],
                    'messages':[{'talker_id':'20001','server_id':'1'}]}
            qpath,wpath=home/'qq.json',home/'wechat.json'
            qpath.write_text(json.dumps(qq),'utf8');wpath.write_text(json.dumps(wechat),'utf8')
            before=home/'before.json'
            result=self.command('baseline','--home',home,'--before',before)
            self.assertEqual(result.returncode,0,result.stderr)
            with closing(sqlite3.connect(home/'myrror.db')) as db:
                db.execute("insert into qq_messages(chat_id,msg_id,msg_type,content_json) values('same-chat','1',2,'{}')")
                db.execute("insert into wechat_messages(chat_id,server_id,msg_type,content_json) values('same-chat','1',1,'{}')")
                db.commit()
            result=self.command('verify','--home',home,'--before',before,'--qq-input',qpath,'--wechat-input',wpath)
            self.assertEqual(result.returncode,0,result.stderr)
            report=json.loads(result.stdout)
            self.assertEqual(report['platforms']['qq']['actual_new'],1)
            self.assertEqual(report['platforms']['wechat']['actual_new'],1)
            second=home/'second.json'
            self.assertEqual(self.command('baseline','--home',home,'--before',second).returncode,0)
            result=self.command('verify','--home',home,'--before',second,'--qq-input',qpath,'--wechat-input',wpath)
            self.assertEqual(result.returncode,0,result.stderr)
            report=json.loads(result.stdout)
            self.assertEqual(report['platforms']['qq']['actual_new'],0)
            self.assertEqual(report['platforms']['wechat']['actual_new'],0)

    def test_missing_database_is_not_created_by_verification(self):
        with tempfile.TemporaryDirectory(prefix='myrror-verify-') as directory:
            home=Path(directory)
            result=self.command('baseline','--home',home,'--before',home/'before.json')
            self.assertNotEqual(result.returncode,0)
            self.assertFalse((home/'myrror.db').exists())


if __name__=='__main__':
    unittest.main()
