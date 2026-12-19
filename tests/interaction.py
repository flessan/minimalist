"""End-to-end input against the real TUI with only the network backend replaced."""
import datetime
import fcntl
import json
import os
from pathlib import Path
import pty
import select
import struct
import subprocess
import tempfile
import termios
import time

import pyte


def fixture():
    build = subprocess.check_output(['cargo', 'test', '--locked', '--lib', '--no-run', '--message-format=json'])
    return next(e['executable'] for e in map(json.loads, build.splitlines())
                if e.get('executable') and e['target']['name'] == 'minimalist')


def mouse(x, y, button=0):
    return f'\033[<{button};{x+1};{y+1}M'.encode()


def exercise(root):
    config = root / 'minimalist/config.toml'
    config.parent.mkdir()
    config.write_text('[ui]\nlayout="auto"\nicon_mode="plain"\nsidebar_width=25\npreview_width=35\n[keybindings]\ncreate_task="n"\n')
    original = config.read_bytes()
    master, slave = pty.openpty()
    width, height = 132, 28
    fcntl.ioctl(slave, termios.TIOCSWINSZ, struct.pack('HHHH', height, width, 0, 0))
    screen = pyte.Screen(width, height)
    stream = pyte.ByteStream(screen)
    env = dict(os.environ, XDG_CONFIG_HOME=str(root), XDG_DATA_HOME=str(root), TERM='xterm-256color')
    env.pop('TODOIST_API_TOKEN', None)
    # No network, browser, real clipboard or printer even on a developer machine.
    for name, script in [('xdg-open', 'printf "%s" "$1" > "$HOME/opened"'),
                         ('lp', 'exit 1'),
                         ('wl-copy', 'cat > "$HOME/copied"')]:
        program = root / name
        program.write_text('#!/bin/sh\n[ -z "$TEST_CHILD_TOKEN" ] || exit 2\n' + script + '\n')
        program.chmod(0o700)
    env.update(TEST_CHILD_TOKEN='sentinel', HOME=str(root), PATH=str(root) + ':' + env['PATH'], WAYLAND_DISPLAY='test')
    proc = subprocess.Popen([fixture(), '--ignored', '--nocapture', '--exact',
                             'sync::tasks::tests::interactive_fixture'], env=env,
                            stdin=slave, stdout=slave, stderr=slave)

    def rows_now():
        # pyte 0.8.2 display can index an empty continuation cell after a
        # wide glyph is overwritten. Keep a character per terminal column.
        return [''.join(screen.buffer[y][x].data or ' ' for x in range(width))
                for y in range(height)]

    def workspace(rows):
        # Both the task title and footer can survive behind a modal.
        text = '\n'.join(rows)
        overlays = ('New Task', 'Edit Task', 'Esc · Cancel', 'Enter · Save', ' × ', 'OSGA', 'S Settings', 'Settings /', 'Ctrl+U')
        if 'Tasks' in rows[0] and 'Tab panels' in rows[-1] and not any(m in text for m in overlays):
            return text
        return ''

    def close():
        send(b'\x1b', 'Tasks', workspace)

    def send(data, expected, region=lambda rows: '\n'.join(rows)):
        if data:
            os.write(master, data)
        deadline = time.monotonic() + 6
        while time.monotonic() < deadline:
            if select.select([master], [], [], .1)[0]:
                stream.feed(os.read(master, 65536))
            elif expected in region(rows_now()):
                return
        print(f"::error::Missing {expected} after {data!r}", flush=True)
        for y, line in enumerate(rows_now()):
            print(f"::error::row {y} {line.rstrip()}", flush=True)
        raise AssertionError(f'After {data!r}, missing {expected!r}:\n' + '\n'.join(rows_now()))

    def click(text, button=0, start=0):
        for y, line in enumerate(rows_now()):
            x = line.find(text, start)
            if x >= 0:
                return mouse(x, y, button)
        raise AssertionError(f'No mouse target: {text}')

    def click_in_tasks(text, button=0):
        # Keep task-row clicks inside the Tasks pane; the same title is also
        # rendered earlier in the Details pane.
        for y, line in enumerate(rows_now()):
            x = line.find(text, 26, 97)
            if x >= 0:
                return mouse(x, y, button)
        raise AssertionError(f'No task-row mouse target: {text}')

    def click_menu(text):
        # Resolve the option relative to the Actions popup, not the contextual
        # footer which can contain the same label (for example, "Edit").
        rows = rows_now()
        for title_y, line in enumerate(rows):
            title_x = line.find('Actions')
            if title_x < 0:
                continue
            for y in range(title_y + 1, min(title_y + 8, height)):
                x = rows[y].find(text, title_x)
                if title_x <= x < title_x + 32:
                    return mouse(x, y)
        raise AssertionError(f'No Actions menu target: {text}')

    def preview(rows):
        return '\n'.join(r[-35:] for r in rows)

    def form(rows):
        return '\n'.join(r[20:96] for r in rows[7:21])

    def status(rows):
        return rows[-2]

    try:
        send(None, 'urgent')
        send(b'n', '› Inbox', form)
        send(b'\t', '› Project', form)
        send(b'\x1b[Z', '› Inbox', form)
        send(b'\x1b[C', '› Project', form)
        send(click('› Project'), '› Inbox', form)
        send(b'First', 'First', form)
        send(click('Enter · Save'), 'First', preview)
        send(click_in_tasks('First', 2), 'Actions', lambda rows: '\n'.join(rows[:-1]))
        send(click_menu('Edit'), 'Edit Task')
        send(click('Esc · Cancel'), 'First', preview)
        send(mouse(35, 2), '#Project', preview)
        send(mouse(27, 2, 65), 'First', preview)
        send(b"\r", "First", lambda rows: rows[1][:35])
        send(b"\x1b", "First", preview)
        send(b" ", "Completed", status)
        send(None, "#Project", preview)
        assert "First" not in "".join(rows_now()[:-2])
        send(b"u", "First", lambda rows: "".join(r[25:96] for r in rows))
        send(click("[ ]", start=25), "Completed", status)
        send(None, "1/1", status)
        send(b"u", "/2", status)
        send(mouse(3, 1, 65), 'Tomorrow', status)
        send(b'nSecond\r', 'Second', preview)
        send(click('Upcoming'), 'Upcoming', status)
        send(b'n', 'choose due day', form)
        due = str(datetime.date.today() + datetime.timedelta(days=2))
        send(b'\x1b[6~', due, form)
        send(b'Third\r', 'Third', preview)
        send(mouse(3, 5), '#Project', status)
        send(b'nFourth\r', 'Fourth', preview)
        send(click('urgent'), '@urgent', status)
        send(b'nFifth\r', 'Fifth', preview)
        send(None, '@urgent', preview)
        send(mouse(3, 5, 2), 'Rename')
        send(b'\x1b', 'Tab panels', lambda rows: rows[-1])
        send(b'/First', '1 task found')
        send(click('First', start=20), 'First', preview)
        send(b'\t', 'Actions', lambda rows: rows[-1])
        send(b'M', 'Actions', lambda rows: '\n'.join(rows[:-1]))
        send(b'\x1b', 'Tasks', workspace)
        # Start from the master, then verify focus, split geometry and explicit persistence.
        send(mouse(50, 0), '┏', lambda rows: rows[0][25:26])
        send(b'\t', '┏', lambda rows: rows[0][97:98])
        send(b'\x1b[Z', '┏', lambda rows: rows[0][25:26])
        send(mouse(24, 6) + mouse(30, 6, 32), 'Tasks', lambda rows: rows[0][31:40])
        send(b'z', 'columns', status)
        send(b'z', 'master-stack', status)
        send(None, 'Details', lambda rows: rows[17])
        send(mouse(60, 17) + mouse(60, 14, 32), 'Details', lambda rows: rows[14])
        send(mouse(50, 0), '┏', lambda rows: rows[0][31:32])
        send(b'S', 'Saved workspace.toml', status)
        assert config.read_bytes() == original
        saved = (config.parent / 'workspace.toml').read_text()
        assert 'sidebar_width = 31' in saved and 'stack_percent = 47' in saved
        send(b'z', 'single', status)
        send(b'\t', 'Details', lambda rows: rows[0][:12])
        send(b'\t', 'Minimalist', lambda rows: rows[0][:15])
        os.write(master, b'q')
        assert proc.wait(timeout=6) == 0
        # A fresh process must restore both divider positions without rewriting config.
        screen = pyte.Screen(width, height)
        stream = pyte.ByteStream(screen)
        proc = subprocess.Popen(proc.args, env=env, stdin=slave, stdout=slave, stderr=slave)
        send(None, 'urgent')
        send(None, 'Details', lambda rows: rows[14][31:45])
        send(None, 'Tasks', lambda rows: rows[0][31:45])
        send(b'mjjj\r', 'Settings / Appearance')
        close()
        send(b'm', 'Application', lambda rows: '\n'.join(rows[:-1]))
        send(None, 'Ada Example')
        send(click('Settings'), 'Settings / Appearance')
        send(click('theme preset'), 'graphite')
        prefs = config.parent / 'preferences.json'
        assert json.loads(prefs.read_text())['ui']['theme_preset'] == 'graphite'
        send(click('accent'), '/theme/accent')
        send(b'\x15#ZZZZZZ\r', 'Expected #RRGGBB')
        send(b'\x15#11BBDD\r', 'Saved · preferences.json')
        assert json.loads(prefs.read_text())['theme']['accent'].lower() == '#11bbdd'
        send(click('Workspace'), '31 columns')
        send(click('sidebar width'), '32 columns')
        close()
        send(b'm', 'Disconnect Todoist')
        close()
        send(b'O', 'S Settings')
        send(b'\x1b', 'Tab panels', workspace)
        send(b'OQ', 'Tab panels', workspace)
        send(b'O', 'S Settings')
        send(None, 'Tab panels', lambda rows: rows[-1] if 'S Settings' not in rows[-1] else '')  # timeout without another input event
        assert json.loads(prefs.read_text())['keybindings']['create_task'] == 'n'
        before = form(rows_now())
        send(b'n', 'Enter · Save')
        send(b'OSGA', 'OSGA', form)
        assert 'Esc · Cancel' in ''.join(rows_now())
        send(b'\x1b', 'Tasks', lambda rows: workspace(rows) if form(rows) == before else '')
        send(b'OP', 'ada@example.org')
        assert all(s in ''.join(rows_now()) for s in ('Profile', 'Ada Example', 'Demo team'))
        close()
        send(b'GA', 'Statistics unavailable')
        close()
        send(b'OW', 'Invite by email')
        send(click('Pin in menu'), 'Pinned in account menu')
        send(click('Invite by email'), 'Invite 42')
        send(b'invalid\r', 'Invalid email')
        send(b'\x15person@example.org\r', 'Invite person@example.org to Demo team?')
        assert '403' not in ''.join(rows_now())
        send(click('Confirm'), '403 Forbidden')
        send(click('Create team'), 'Team name')
        send(b'Example\r', 'Create team Example on Todoist?')
        send(b'\r', 'Team created')
        close()
        send(b'\x10', 'Plain text')
        send(click('Print'), 'Print this view')
        send(click('Confirm'), 'lp failed')
        before_txt = set(root.rglob('tasks-*.txt'))
        send(click('Plain text'), 'PLAIN_TEXT_EXPORT_CREATED',
             lambda rows: 'PLAIN_TEXT_EXPORT_CREATED' if set(root.rglob('tasks-*.txt')) - before_txt else '')
        new_txt = set(root.rglob('tasks-*.txt')) - before_txt
        assert len(new_txt) == 1 and 'Task' in next(iter(new_txt)).read_text()

        before_md = set(root.rglob('tasks-*.md'))
        send(click('Markdown'), 'MARKDOWN_EXPORT_CREATED',
             lambda rows: 'MARKDOWN_EXPORT_CREATED' if set(root.rglob('tasks-*.md')) - before_md else '')
        new_md = set(root.rglob('tasks-*.md')) - before_md
        assert len(new_md) == 1 and 'Task' in next(iter(new_md)).read_text()
        close()
        send(b'OI', 'Ask ChatGPT')
        send(click('Ask ChatGPT'), 'Help me plan')
        assert not (root / 'opened').exists() and not (root / 'copied').exists()
        send(click('Confirm'), 'Sent to default browser')
        assert (root / 'opened').read_text() == 'https://chatgpt.com/'
        assert 'Task' in (root / 'copied').read_text()
        copier = root / 'wl-copy'
        original_copy = copier.read_bytes()
        copier.write_text('#!/bin/sh\ncat >/dev/null\nexit 1\n')
        send(click('Todoist MCP'), 'https://ai.todoist.net/mcp')
        send(b'\r', 'wl-copy failed')
        copier.write_bytes(original_copy)
        send(click('Todoist MCP'), 'https://ai.todoist.net/mcp')
        send(b'\r', 'MCP endpoint copied')
        assert (root / 'copied').read_text() == 'https://ai.todoist.net/mcp'
        send(click('Add browser link'), 'Save link')
        send(click('Name'), 'Ctrl+U')
        send(b'Example\r', 'Name  Example')
        send(click('URL'), 'Ctrl+U')
        send(b'example.org/?a=1&b=2\r', 'example.org')
        send(click('Save link'), 'Edit Example')
        send(click('Example'), 'Sent to default browser')
        assert (root / 'opened').read_text() == 'https://example.org/?a=1&b=2'
        (root / 'xdg-open').write_text('#!/bin/sh\nexit 1\n')
        send(click('Example'), 'Browser opener failed')
        close()
        send(b'OS', 'Settings / Appearance')
        for category, control in [('Panels', 'preview description'), ('Task behavior', 'Search titles only'),
                                  ('Synchronization', 'Automatic sync'), ('Integrations', 'Edit Example'),
                                  ('Account', 'ada@example.org'), ('About', 'Support URL')]:
            send(click(category), 'Settings / ' + category)
            send(None, control)
            if category == 'Synchronization':
                send(click('startup sync'), 'startup sync   Off')
                assert not json.loads(prefs.read_text())['preferences']['startup_sync']
        send(click('Keyboard & Mouse'), 'O S')
        prior = prefs.read_bytes()
        send(click('O S'), 'Ctrl+U')
        send(b'\x15O P\r', 'Conflicting shortcut')
        assert prefs.read_bytes() == prior
        send(b'\x15O K\r', 'Saved · preferences.json')
        assert original == config.read_bytes()
        assert saved == (config.parent / 'workspace.toml').read_text()
        close()
        os.write(master, b'q')
        assert proc.wait(timeout=6) == 0
        screen = pyte.Screen(width, height)
        stream = pyte.ByteStream(screen)
        proc = subprocess.Popen(proc.args, env=env, stdin=slave, stdout=slave, stderr=slave)
        send(None, 'urgent')
        send(None, 'Todoist', status)
        # FakeBackend deliberately rejects incomplete section snapshots.
        send(b'OY', 'Failed to fetch sections', status)
        send(b'OK', 'Settings / Appearance')
        assert '#11bbdd' in ''.join(rows_now()).lower()
        send(click('Back up preferences'), 'Backup:')
        backup, = config.parent.glob('preferences-*.json')
        assert json.loads(backup.read_text()) == json.loads(prefs.read_text())
        assert 'example.org/?a=1' in backup.read_text()
        send(click('Reset all'), 'Reset all local preferences')
        assert prefs.read_bytes() == backup.read_bytes()
        send(b'\r', 'Saved · preferences.json')
        assert json.loads(prefs.read_text())['preferences']['shortcuts']['Settings'] == 'O S'
        close()
        send(b',', 'Disconnect Todoist')
        send(click('Disconnect Todoist'), 'Disconnect this session?')
        send(b'\r', 'Disconnected for this session')
        send(b'OP', 'Offline')
        assert 'ada@example.org' not in ''.join(rows_now())
        close()
        os.write(master, b'q')
        assert proc.wait(timeout=6) == 0
    except Exception as error:
        print(f"::error::PTY {type(error).__name__}: {str(error).splitlines()[0] if str(error) else 'assertion'}", flush=True)
        for y, line in enumerate(rows_now()):
            print(f"::error::row {y} {line.rstrip()}", flush=True)
        raise
    finally:
        if proc.poll() is None:
            proc.kill()
            proc.wait()
        os.close(master)
        os.close(slave)


with tempfile.TemporaryDirectory() as tmp:
    exercise(Path(tmp))
