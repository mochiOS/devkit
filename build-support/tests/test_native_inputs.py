"""Native build inputs must match the declared SDK before compilation."""
import importlib.util
from pathlib import Path
import tempfile
import unittest

spec = importlib.util.spec_from_file_location('native_build', Path(__file__).resolve().parents[1] / 'build-development-tools.py')
build = importlib.util.module_from_spec(spec)
spec.loader.exec_module(build)


class NativeSDKInputs(unittest.TestCase):
    def fixture(self, root):
        for name in ('actual', 'expected'):
            for folder in ('lib', 'sysroot/include'):
                (root / name / folder).mkdir(parents=True, exist_ok=True)
            (root / name / 'lib/runtime.a').write_bytes(b'runtime')
            (root / name / 'sysroot/include/header.h').write_bytes(b'header')

    def test_identical_inputs_are_accepted_but_changed_runtime_is_rejected(self):
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            self.fixture(root)
            build.validate_sdk_inputs(root / 'actual', root / 'expected')
            (root / 'actual/lib/runtime.a').write_bytes(b'different runtime')
            with self.assertRaisesRegex(ValueError, 'differ from the locked SDK'):
                build.validate_sdk_inputs(root / 'actual', root / 'expected')

    def test_extra_or_missing_headers_are_rejected(self):
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            self.fixture(root)
            (root / 'actual/sysroot/include/extra.h').write_bytes(b'undeclared')
            with self.assertRaises(ValueError):
                build.validate_sdk_inputs(root / 'actual', root / 'expected')
            (root / 'actual/sysroot/include/extra.h').unlink()
            (root / 'actual/sysroot/include/header.h').unlink()
            with self.assertRaises(ValueError):
                build.validate_sdk_inputs(root / 'actual', root / 'expected')


class NativeCargoInputs(unittest.TestCase):
    graph = b'version = 4\n\n[[package]]\nname = "tool"\nversion = "1.0.0"\n'
    first = b'\n[[patch.unused]]\nname = "libc"\nversion = "0.2.190"\n'
    second = b'\n[[patch.unused]]\nname = "viewkit"\nversion = "2.0.0"\n'

    def identity(self, data):
        with tempfile.TemporaryDirectory() as tmp:
            path = Path(tmp) / 'Cargo.lock'
            path.write_bytes(data)
            identity = build.input_identity(path)
            self.assertEqual(path.read_bytes(), data)
            return identity[1]

    def test_unused_patch_order_is_ignored_but_multiplicity_is_not(self):
        before = self.identity(self.graph + self.first + self.second + self.first)
        self.assertEqual(before, self.identity(self.graph + self.first * 2 + self.second))
        self.assertNotEqual(before, self.identity(self.graph + self.first + self.second))

    def test_patch_and_package_changes_invalidate_cache(self):
        data = self.graph + self.first + self.second
        before = self.identity(data)
        for version in (b'1.0.0', b'2.0.0'):
            self.assertNotEqual(before, self.identity(data.replace(version, b'3.0.0')))

    def test_malformed_or_mixed_sections_keep_original_bytes(self):
        for suffix in (b'[', b'\n[metadata]\nkey = "value"\n'):
            data = self.graph + self.second + self.first + suffix
            self.assertEqual(build.cargo_lock_input(data), data)


if __name__ == '__main__':
    unittest.main()
