"""The native Vim stage must still match its inputs and installed files."""
import importlib.util
import json
import os
from pathlib import Path
import tempfile
import unittest
from unittest.mock import patch

port = Path(__file__).resolve().parents[1] / "ports/vim/build.py"
spec = importlib.util.spec_from_file_location("native_vim", port)
vim = importlib.util.module_from_spec(spec)
with patch.dict(os.environ, MDP_CONTEXT=str(port.parents[3])):
    spec.loader.exec_module(vim)


class VimCache(unittest.TestCase):
    def setUp(self):
        directory = tempfile.TemporaryDirectory()
        self.addCleanup(directory.cleanup)
        self.out = Path(directory.name)
        self.stage = self.out / "stage"
        self.binary = self.stage / "system/bin/vim"
        self.binary.parent.mkdir(parents=True)
        self.binary.write_bytes(b"executable")
        self.binary.chmod(0o755)
        self.ready = vim.digest(self.binary)
        self.record = self.out / "build.json"
        self.record.write_text(json.dumps({
            "inputs": "inputs", "stage_sha256": vim.tree_digest(self.stage),
            "vim_sha256": self.ready,
        }))

    def matches(self):
        return vim.matches_stage(self.out, "inputs", self.ready)

    def test_input_or_marker_change_requires_rebuild(self):
        self.assertTrue(self.matches())
        self.assertFalse(vim.matches_stage(self.out, "changed", self.ready))
        self.assertFalse(vim.matches_stage(self.out, "inputs", None))
        self.record.write_text("{")
        self.assertFalse(self.matches())

    def test_mode_extra_file_and_content_invalidate_cache(self):
        self.binary.chmod(0o644)
        self.assertFalse(self.matches())
        self.binary.chmod(0o755)
        extra = self.stage / "untracked"
        extra.touch()
        self.assertFalse(self.matches())
        extra.unlink()
        self.assertTrue(self.matches())
        self.binary.write_bytes(b"other data")
        self.assertFalse(self.matches())

    def test_symlink_is_not_followed(self):
        target = self.out / "outside"
        self.binary.rename(target)
        self.binary.symlink_to(target)
        self.assertIsNone(vim.tree_digest(self.stage))
        self.assertFalse(self.matches())

    def test_native_inputs_reusable_across_contexts_but_headers_must_match(self):
        other = self.out / "other-sdk"
        other.mkdir()
        (other / "a.h").write_text("one")
        before = vim.tree_digest(other)
        relocated = other.rename(self.out / "new-sdk")
        self.assertEqual(before, vim.tree_digest(relocated))
        (relocated / "a.h").write_text("two")
        self.assertNotEqual(before, vim.tree_digest(relocated))
