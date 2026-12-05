#!/usr/bin/env python3
"""Capture live local encrypted databases and export consistent plaintext using SQLCipher.

Run with the original nt_msg_db_util Python environment (sqlcipher3 installed).
Keys are read in memory from existing private files; never passed as command arguments.
The source clients/databases are not modified. An unstable or invalid copy is rejected.
"""
from __future__ import annotations

import argparse
from contextlib import closing
from datetime import datetime, timezone
import hashlib
import json
from pathlib import Path
import re
import shutil
import sqlite3
import time

import sqlcipher3.dbapi2 as cipher


def needed_wechat_database(relative):
    logical = Path(relative).as_posix()
    return logical in {"contact/contact.db", "session/session.db", "head_image/head_image.db", "hardlink/hardlink.db", "message/message_resource.db"} or bool(
        re.fullmatch(r"message/(?:(?:biz_)?message|media)_\d+\.db", logical))


def signature(path):
    try:
        stat = path.stat()
        return stat.st_size, stat.st_mtime_ns
    except FileNotFoundError:
        return None


def capture(source, destination, strip_header=0):
    """No live SQLite connection: copy only when main DB and WAL metadata stay stable."""
    source, destination = Path(source), Path(destination)
    destination.parent.mkdir(parents=True, exist_ok=True)
    paths = [source, Path(str(source) + "-wal")]
    for attempt in range(3):
        before = [signature(path) for path in paths]
        if before[0] is None:
            raise RuntimeError("source_missing")
        # Retry targets are this invocation's newly created private snapshot only.
        for index, path in enumerate(paths):
            target = destination if index == 0 else Path(str(destination) + "-wal")
            if target.exists():
                target.unlink()
            if before[index] is not None:
                if index == 0 and strip_header:
                    with path.open("rb") as src, target.open("xb") as dst:
                        src.seek(strip_header)
                        shutil.copyfileobj(src, dst)
                else:
                    shutil.copyfile(path, target)
        after = [signature(path) for path in paths]
        if before == after:
            return {"captured_at": datetime.now(timezone.utc).isoformat(),
                    "database_bytes": before[0][0], "wal_bytes": before[1][0] if before[1] else 0,
                    "database_modified_ns": before[0][1], "stable_copy": True}
        time.sleep(0.2)
    raise RuntimeError("source_changed_during_capture")


def export_plain(snapshot, destination, key, platform):
    # Opening only the copy permits SQLCipher WAL recovery without touching the client files.
    source = cipher.connect(str(snapshot))
    try:
        source.execute("pragma cipher_page_size = 4096")
        if platform == "qq":
            source.execute("pragma key = '" + key.replace("'", "''") + "'")
            source.execute("pragma kdf_iter = 4000")
            source.execute("pragma cipher_hmac_algorithm = HMAC_SHA1")
            source.execute("pragma cipher_kdf_algorithm = PBKDF2_HMAC_SHA512")
        else:
            if not re.fullmatch("[0-9a-fA-F]{64}", key):
                raise RuntimeError("invalid_wechat_key_format")
            source.execute("pragma key = \"x'" + key + "'\"")
        source.execute("select count(*) from sqlite_master").fetchone()
        integrity = source.execute("pragma integrity_check").fetchall()
        if integrity != [("ok",)]:
            raise RuntimeError("encrypted_snapshot_integrity_failed")
        destination.parent.mkdir(parents=True, exist_ok=True)
        source.execute("attach database ? as plaintext key ''", (str(destination),))
        source.execute("select sqlcipher_export('plaintext')").fetchone()
        source.execute("detach database plaintext")
    finally:
        source.close()
    with closing(sqlite3.connect(destination)) as plain:
        if plain.execute("pragma integrity_check").fetchall() != [("ok",)]:
            raise RuntimeError("plaintext_integrity_failed")
    return {"integrity": "ok", "sha256": hashlib.sha256(destination.read_bytes()).hexdigest()}


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--sources", type=Path, required=True)
    parser.add_argument("--qq-key-file", type=Path, required=True)
    parser.add_argument("--wechat-key-file", type=Path, required=True)
    parser.add_argument("--out", type=Path, required=True)
    args = parser.parse_args()
    args.out.mkdir(parents=True, exist_ok=False)
    config = json.loads(args.sources.read_text("utf8"))
    sql = args.qq_key_file.read_text("utf8")
    match = re.search(r"pragma\s+key\s*=\s*'((?:''|[^'])*)'\s*;", sql, re.I)
    if not match:
        raise RuntimeError("qq_key_not_found")
    qq_key = match.group(1).replace("''", "'")
    metadata = {"qq": {}, "wechat": {}, "failed": []}
    qq_snapshot = args.out / "encrypted/qq/nt_msg.db"
    metadata["qq"].update(capture(config["qq"]["live_db"], qq_snapshot, strip_header=1024))
    qq_plain = args.out / "plain/qq/nt_msg_plain.db"
    metadata["qq"].update(export_plain(qq_snapshot, qq_plain, qq_key, "qq"))
    payload = json.loads(args.wechat_key_file.read_text("utf8"))
    live_root = Path(payload["_db_storage"])
    keys = {name: value for name, value in payload.items() if not name.startswith("_") and needed_wechat_database(name)}
    discovered = [path.relative_to(live_root).as_posix() for path in live_root.rglob("*.db")
                  if needed_wechat_database(path.relative_to(live_root))]
    known = {Path(name).as_posix() for name in keys}
    if set(discovered) - known:
        raise RuntimeError("new_database_requires_source_key_refresh")
    for logical, value in sorted(keys.items()):
        # Only known local relative DB paths from the original tool's private key file.
        relative = Path(logical)
        if relative.is_absolute() or ".." in relative.parts:
            raise RuntimeError("invalid_database_relative_path")
        source = live_root / relative
        if not source.exists():
            metadata["failed"].append({"database": relative.as_posix(), "reason": "source_missing"})
            continue
        encrypted = args.out / "encrypted/wechat" / relative
        plain = args.out / "plain/wechat" / relative
        try:
            entry = capture(source, encrypted)
            entry.update(export_plain(encrypted, plain, value["enc_key"], "wechat"))
            metadata["wechat"][relative.as_posix()] = entry
        except Exception:
            # No raw exception text: SQLCipher or paths may contain private source information.
            metadata["failed"].append({"database": relative.as_posix(), "reason": "capture_or_validation_failed"})
    (args.out / "capture-report.json").write_text(json.dumps(metadata, indent=2), "utf8")
    needed = ["contact/contact.db", "session/session.db", *discovered]
    if any(item not in metadata["wechat"] for item in needed):
        raise RuntimeError("required_wechat_databases_unavailable")
    config["qq"]["plain_db"] = str(qq_plain.resolve())
    config["wechat"]["db_storage"] = str((args.out / "plain/wechat").resolve())
    (args.out / "sources.json").write_text(json.dumps(config, indent=2), "utf8")
    print(json.dumps({"qq": "captured_and_validated", "wechat_databases": len(metadata["wechat"]),
                      "failed_databases": len(metadata["failed"])}))


if __name__ == "__main__":
    try:
        main()
    except Exception as error:
        # Deliberately no source text, key, path or message payload in terminal errors.
        print(json.dumps({"capture_failed": type(error).__name__}))
        raise SystemExit(1)
