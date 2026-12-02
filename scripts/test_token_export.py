#!/usr/bin/env python3
"""dsh-token-export.sh の不変条件テスト（実サービス不要・fake PATH 使用）。"""
import os, stat, subprocess, sys, tempfile, unittest
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
SCRIPT = ROOT / "scripts" / "dsh-token-export.sh"


def run_export(fake_bin: Path, token_file: Path, journal_line: str) -> subprocess.CompletedProcess:
    env = dict(os.environ)
    env["PATH"] = f"{fake_bin}:{env['PATH']}"
    env["DSH_TOKEN_UNIT"] = "fake-unit"
    env["DSH_TOKEN_FILE"] = str(token_file)
    (fake_bin / "systemctl").write_text(
        "#!/bin/sh\nprintf 'Wed 2026-12-02 20:00:00 JST\\n'\n", encoding="utf-8")
    (fake_bin / "journalctl").write_text(
        f"#!/bin/sh\ncat <<'EOF'\n{journal_line}\nEOF\n", encoding="utf-8")
    for f in ("systemctl", "journalctl"):
        (fake_bin / f).chmod(0o755)
    return subprocess.run(["bash", str(SCRIPT)], env=env, capture_output=True, text=True, timeout=60)


class TokenExportTest(unittest.TestCase):
    def setUp(self):
        self.tmp = tempfile.TemporaryDirectory()
        self.dir = Path(self.tmp.name)
        self.bin = self.dir / "bin"; self.bin.mkdir()
        self.tf = self.dir / "token.txt"

    def tearDown(self):
        self.tmp.cleanup()

    def test_valid_token_updates_content_keeps_inode_and_mode(self):
        self.tf.write_text("OLDTOKEN" + "\n", encoding="utf-8")
        self.tf.chmod(0o600)
        ino = self.tf.stat().st_ino
        r = run_export(self.bin, self.tf, "dsh web: http://127.0.0.1:3081/?token=NewToken_123-abc")
        self.assertEqual(r.returncode, 0, r.stderr)
        self.assertEqual(self.tf.read_text(encoding="utf-8").strip(), "NewToken_123-abc")
        self.assertEqual(self.tf.stat().st_ino, ino, "inode が変わってはならない（bind mount）")
        self.assertEqual(stat.S_IMODE(self.tf.stat().st_mode), 0o600)

    def test_short_token_keeps_previous(self):
        self.tf.write_text("OLDTOKEN" + "\n", encoding="utf-8")
        ino = self.tf.stat().st_ino
        r = run_export(self.bin, self.tf, "dsh web: http://127.0.0.1:3081/?token=short")
        self.assertEqual(r.returncode, 0)
        self.assertEqual(self.tf.read_text(encoding="utf-8").strip(), "OLDTOKEN")
        self.assertEqual(self.tf.stat().st_ino, ino)

    def test_no_launch_line_keeps_previous(self):
        self.tf.write_text("OLDTOKEN" + "\n", encoding="utf-8")
        r = run_export(self.bin, self.tf, "some unrelated log line")
        self.assertEqual(r.returncode, 0)
        self.assertEqual(self.tf.read_text(encoding="utf-8").strip(), "OLDTOKEN")


if __name__ == "__main__":
    unittest.main(verbosity=2)
