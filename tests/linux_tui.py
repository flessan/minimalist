"""Drive Crossterm through a real Linux PTY with isolated XDG directories."""
import fcntl
import os
from pathlib import Path
import pty
import select
import sqlite3
import struct
import subprocess
import tempfile
import termios
import time


def session(root, keys):
    master, slave = pty.openpty()
    fcntl.ioctl(slave, termios.TIOCSWINSZ, struct.pack('HHHH', 24, 100, 0, 0))
    before = termios.tcgetattr(slave)
    env = dict(os.environ, XDG_CONFIG_HOME=str(root / 'config'), XDG_DATA_HOME=str(root / 'data'), TERM='xterm-256color')
    env.pop('TODOIST_API_TOKEN', None)
    proc = subprocess.Popen(['target/release/minimalist', '--debug'], env=env,
                            stdin=slave, stdout=slave, stderr=slave)
    try:
        for key, expected in keys:
            if key:
                os.write(master, key)
            output = b''
            end = time.monotonic() + 10
            while expected not in output:
                assert time.monotonic() < end, (expected, output[-1000:])
                if select.select([master], [], [], .1)[0]:
                    output += os.read(master, 65536)
        assert proc.wait(timeout=5) == 0
        while select.select([master], [], [], 0)[0]:
            output += os.read(master, 65536)
        assert before == termios.tcgetattr(slave)
        assert b'\x1b[?1000l' in output and b'\x1b[?25h' in output
    finally:
        if proc.poll() is None:
            proc.kill()
            proc.wait()
        os.close(master)
        os.close(slave)


with tempfile.TemporaryDirectory() as tmp:
    root = Path(tmp)
    legacy = root / 'config/terminalist/config.toml'
    legacy.parent.mkdir(parents=True)
    legacy.write_text('[display]\nshow_labels = true\n')
    quit_key = (b'q', b'\x1b[?1049l')
    session(root, [(None, b'Tasks'), quit_key])
    assert legacy.read_bytes() == (root / 'config/minimalist/config.toml').read_bytes()
    db = root / 'data/minimalist/minimalist.db'
    old = root / 'data/terminalist/terminalist.db'
    old.parent.mkdir()
    db.rename(old)
    # Emulate the previous schema revision without a color column.
    with sqlite3.connect(old) as conn:
        conn.execute("ALTER TABLE projects DROP COLUMN color")
        conn.execute("INSERT INTO backends VALUES(zeroblob(16),'todoist','Test','legacy')")
        conn.execute("INSERT INTO projects(uuid,backend_uuid,remote_id,name,is_favorite,is_inbox_project,order_index) VALUES(randomblob(16),zeroblob(16),'p','Design',0,0,1)")
    conn.close()
    session(root, [(None, b'Design'), (b'a', b'Inbox'), (b'\t', b'Design'),
                   (b'\x1b[Z', b'Inbox'), (b'\x1b', b'\x1b[?25l'), quit_key])
    assert db.stat().st_mode & 0o777 == 0o600
    for file, expected in [(old, 'legacy'), (db, '{}')]:
        with sqlite3.connect(file) as conn:
            assert conn.execute('SELECT credentials FROM backends').fetchone()[0] == expected
