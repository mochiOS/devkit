"""The SDK overlay must not depend on a previous workspace build."""
import json
import os
from pathlib import Path
import runpy
import shutil
import subprocess
import sys
import tempfile
import unittest
from unittest import mock


SCRIPT = Path(__file__).resolve().parents[1] / 'shared-sdk.py'


class SharedSDK(unittest.TestCase):
    def setUp(self):
        temp = tempfile.TemporaryDirectory()
        self.addCleanup(temp.cleanup)
        self.root = Path(temp.name)
        self.base = self.root / 'out/sdk/shared-base'
        self.output = self.root / 'out/cache/mdp/shared-sdk'
        for directory in ('bin', 'host/bin', 'libexec', 'lib', 'share'):
            (self.base / directory).mkdir(parents=True)
        (self.base / 'sdk.json').write_text(json.dumps({
            'target': 'x86_64-unknown-mochios', 'abi': 'mochios-1', 'version': 'test',
        }))
        (self.base / 'bin/mochios-c++').symlink_to('driver.py')
        (self.base / 'bin/driver.py').write_text('base')
        self.objcopy = self.base / 'host/bin/objcopy'
        self.objcopy.write_text('#!/bin/sh\nexit 0\n')
        self.objcopy.chmod(0o755)
        self.output.parent.mkdir(parents=True)
        (self.output.parent / 'native-bindings.json').write_text(json.dumps({'RUST_SDK': str(self.root)}))
        (self.root / 'lib').mkdir()
        self.runtime = self.root / 'lib/libmochi_user_newlib_runtime.a'
        self.runtime.write_bytes(b'first')
        self.build()

    def build(self):
        subprocess.run([sys.executable, SCRIPT], env=dict(os.environ, MDP_CONTEXT=str(self.root)),
                       check=True, capture_output=True)

    def test_switching_bases_drops_old_headers_and_preserves_aliases(self):
        (self.output / 'old.h').touch()
        self.build()
        self.assertFalse((self.output / 'old.h').exists())
        self.assertEqual((self.output / 'bin/mochios-c++').readlink(), Path('driver.py'))
        self.assertEqual((self.base / 'bin/driver.py').read_text(), 'base')

    def test_failed_overlay_keeps_last_complete_sdk(self):
        self.runtime.write_bytes(b'second')
        self.objcopy.write_text('#!/bin/sh\nexit 1\n')
        with self.assertRaises(subprocess.CalledProcessError):
            self.build()
        self.assertEqual((self.output / 'lib' / self.runtime.name).read_bytes(), b'first')

    def test_interrupted_publication_restores_previous_before_retry(self):
        self.output.rename(self.output.with_suffix('.previous'))
        self.objcopy.write_text('#!/bin/sh\nexit 1\n')
        with self.assertRaises(subprocess.CalledProcessError):
            self.build()
        self.assertEqual((self.output / 'lib' / self.runtime.name).read_bytes(), b'first')

    def test_interrupted_cleanup_does_not_poison_next_build(self):
        previous = self.output.with_suffix('.previous')
        for recovering in [False, True]:
            with self.subTest(recovering=recovering):
                if recovering:
                    shutil.copytree(self.output, previous, symlinks=True)

                def interrupt(path, *args, **kwargs):
                    # Simulate stopping after removal of the old SDK marker.
                    for marker in Path(path).rglob('sdk.json'):
                        marker.unlink()
                    raise InterruptedError('cleanup interrupted')

                cleanup = tempfile.TemporaryDirectory.cleanup

                def interrupt_workdir(directory):
                    self.addCleanup(cleanup, directory)
                    interrupt(directory.name)

                with mock.patch.dict(os.environ, MDP_CONTEXT=str(self.root)), \
                        mock.patch.object(shutil, 'rmtree', interrupt), \
                        mock.patch.object(tempfile.TemporaryDirectory, 'cleanup', interrupt_workdir), \
                        self.assertRaises(InterruptedError):
                    runpy.run_path(str(SCRIPT))
                self.assertFalse(previous.exists())
                self.assertTrue((self.output / 'sdk.json').is_file())
                self.build()

    def test_unmanaged_previous_is_left_alone(self):
        previous = self.output.with_suffix('.previous')
        previous.mkdir()
        (previous / 'sdk.json').write_text('{}')
        with self.assertRaises(subprocess.CalledProcessError):
            self.build()
        self.assertEqual((previous / 'sdk.json').read_text(), '{}')

    def test_unmanaged_cache_is_left_alone(self):
        (self.output / 'sdk.json').write_text('{}')
        with self.assertRaises(subprocess.CalledProcessError):
            self.build()
        self.assertEqual((self.output / 'sdk.json').read_text(), '{}')
