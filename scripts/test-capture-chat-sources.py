"""Fictional encrypted WAL regression; no live client or private key access."""
import importlib.util
from contextlib import closing
from pathlib import Path
import shutil
import sqlite3
import tempfile
import unittest
import sqlcipher3.dbapi2 as cipher

spec = importlib.util.spec_from_file_location("capture", Path(__file__).with_name("capture-latest-chat-sources.py"))
capture = importlib.util.module_from_spec(spec)
spec.loader.exec_module(capture)

class CaptureTests(unittest.TestCase):
    def test_only_material_databases_are_selected(self):
        for path in ["message/message_0.db", "message/biz_message_1.db", "message/media_2.db", "contact/contact.db"]:
            self.assertTrue(capture.needed_wechat_database(path))
        for path in ["message/message_fts.db", "contact/contact_fts.db", "sns/sns.db", "../message/message_0.db"]:
            self.assertFalse(capture.needed_wechat_database(path))

    def test_native_sqlcipher_reads_committed_wal_without_touching_source(self):
        with tempfile.TemporaryDirectory(prefix="myrror-capture-test-") as directory:
            root = Path(directory)
            source = root / "live.db"
            key = "ab" * 32
            db = cipher.connect(str(source))
            try:
                db.execute("pragma key = \"x'" + key + "'\"")
                db.execute("pragma journal_mode = wal")
                db.execute("create table fixture(value integer)")
                db.execute("insert into fixture values(1)")
                db.commit()
                db.execute("insert into fixture values(2)")
                before = source.read_bytes(), Path(str(source) + "-wal").read_bytes()
                snapshot = root / "snapshot/encrypted.db"
                info = capture.capture(source, snapshot)
                self.assertGreater(info["wal_bytes"], 0)
                plain = root / "snapshot/plain.db"
                capture.export_plain(snapshot, plain, key, "wechat")
                with closing(sqlite3.connect(plain)) as result:
                    self.assertEqual(result.execute("select value from fixture").fetchall(), [(1,)])
                self.assertEqual(before, (source.read_bytes(), Path(str(source) + "-wal").read_bytes()))
            finally:
                db.rollback()
                db.close()

if __name__ == "__main__":
    unittest.main()
