"""The MDP producer verifies its inputs without duplicating an OS tree."""
import hashlib
import importlib.util
from pathlib import Path
import tempfile
import unittest
from unittest.mock import patch

path = Path(__file__).resolve().parents[1] / "export-native-tools.py"
spec = importlib.util.spec_from_file_location("native_export", path)
export = importlib.util.module_from_spec(spec)
spec.loader.exec_module(export)


class NativeExport(unittest.TestCase):
    def test_only_verified_inputs_are_used_without_staging(self):
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            sdk = root / "locked"
            kit = root / "build-support"
            release = root / "out/cache/vim/release"
            binary = release / "stage/system/bin/vim"
            binary.parent.mkdir(parents=True)
            binary.write_bytes(b"editor")
            (release / ".ready").write_text(hashlib.sha256(b"editor").hexdigest())
            (root / ".config").write_text("USER_INSTALL_DEVELOPER_TOOLS=y")
            (kit / "ports/vim").mkdir(parents=True)
            (kit / "ports/vim/manifest.toml").write_text("manifest")
            with (patch.object(export, "KIT", kit),
                  patch.dict("os.environ", MDP_CONTEXT=tmp),
                  patch("sys.argv", ["verify", "--sdk", str(sdk)]),
                  patch.object(export.staging, "native_inputs", return_value={}) as check):
                export.main()
                self.assertEqual(check.call_args.args[0], sdk)
                self.assertFalse((root / "out/mdp/native").exists())
                binary.write_bytes(b"changed")
                with self.assertRaisesRegex(ValueError, "Vim binary"):
                    export.main()
                check.reset_mock()
                (root / ".config").write_text("USER_INSTALL_DEVELOPER_TOOLS=n")
                export.main()
                check.assert_not_called()
