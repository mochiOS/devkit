"""Verified SDKs can reuse storage without sharing writable inputs."""
import hashlib
import importlib.util
import json
from pathlib import Path
import tempfile
import unittest
from unittest.mock import patch

spec = importlib.util.spec_from_file_location('sdk_storage', Path(__file__).resolve().parents[1] / 'sdk_storage.py')
storage = importlib.util.module_from_spec(spec)
spec.loader.exec_module(storage)


class SdkStorage(unittest.TestCase):
    def setUp(self):
        temp = tempfile.TemporaryDirectory()
        self.addCleanup(temp.cleanup)
        self.contexts = Path(temp.name).resolve()
        self.old = self.contexts / ('a' * 64) / 'tree'
        self.new = self.contexts / ('b' * 64) / 'tree'
        self.name = 'lib/shared.so'
        self.content = b'a' * (1024**2)
        self.sha = hashlib.sha256(self.content).hexdigest()
        self.source, self.dest = self.old / self.name, self.new / self.name
        for path in [self.source, self.dest]:
            path.parent.mkdir(parents=True)
            path.write_bytes(self.content)
            path.chmod(0o444)

    def share(self):
        return storage.share_file(self.new, self.old, self.name, self.sha)

    def test_only_equal_read_only_data_shares_storage(self):
        self.assertTrue(self.share())
        self.assertTrue(self.source.samefile(self.dest))
        self.assertFalse(self.share())
        self.source.unlink()
        self.assertEqual(self.dest.read_bytes(), self.content)

    def test_mode_content_and_alias_mismatch_keep_original(self):
        inode = self.dest.stat().st_ino
        for mode in (0o644, 0o555):
            self.source.chmod(mode)
            self.assertFalse(self.share())
        self.source.unlink()
        self.source.write_bytes(b'b' * len(self.content))
        self.source.chmod(0o444)
        self.assertFalse(self.share())
        self.source.unlink()
        self.source.symlink_to(self.dest)
        self.assertFalse(self.share())
        self.assertEqual(inode, self.dest.stat().st_ino)
        self.assertEqual(self.dest.read_bytes(), self.content)

    def test_no_link_support_or_failed_publication_keeps_copy(self):
        for target in ('os.link', 'pathlib.Path.replace'):
            with patch(target, side_effect=OSError('unavailable')):
                self.assertFalse(self.share())
            self.assertFalse(self.source.samefile(self.dest))
            self.assertEqual(self.dest.read_bytes(), self.content)
            self.assertEqual(list(self.new.parent.iterdir()), [self.new])

    def test_only_canonical_context_bindings_are_hints(self):
        path = self.contexts / 'bindings.json'
        for value in [None, [], {}, {'SHARED_SDK': '/tmp/sdk'}, {'SHARED_SDK': str(self.contexts / '..' / 'tree')}]:
            path.write_text(json.dumps(value))
            self.assertIsNone(storage.previous_tree(path, self.contexts, 'shared'))
        path.write_text(json.dumps({'SHARED_SDK': str(self.old / 'sdk-shared/sdk')}))
        self.assertEqual(storage.previous_tree(path, self.contexts, 'shared'), self.old)
        self.assertIsNone(storage.previous_tree(path, self.contexts, 'native'))
