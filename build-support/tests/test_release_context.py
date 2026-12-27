"""The declared release file is authoritative for desktop builds."""
import json
import os
from pathlib import Path
import subprocess
import sys
import tempfile
import unittest


CONTEXT = Path(__file__).resolve().parents[1] / 'context.py'


class ReleaseContext(unittest.TestCase):
    def setUp(self):
        temp = tempfile.TemporaryDirectory()
        self.addCleanup(temp.cleanup)
        root = Path(temp.name)
        (root / '.config').touch()
        self.version = root / 'selected.toml'
        self.output = root / 'context.json'
        self.env = dict(os.environ, MDP_CONTEXT=str(root), MDP_VERSION_FILE=str(self.version),
                        MDP_VARIABLES=str(self.output), MOCHIOS_VERSION='previous', MOCHIOS_BUILD_NUMBER='0')

    def generate(self, content):
        self.version.write_text(content)
        subprocess.run([sys.executable, CONTEXT], env=self.env, check=True, capture_output=True)
        return json.loads(self.output.read_text())

    def test_release_and_build_flow_into_the_cargo_command(self):
        for version, build in [('27.0.0', 19), ('27.1.2-rc.1', 32)]:
            context = self.generate(f'release = "{version}"\nbuild = {build}\n')
            self.assertEqual(context['MOCHIOS_VERSION'], version)
            self.assertEqual(context['MOCHIOS_BUILD_NUMBER'], str(build))
            self.assertIn('MOCHIOS_VERSION=$(MOCHIOS_VERSION)', context['MOCHIOS_CARGO'])
            self.assertIn('MOCHIOS_BUILD_NUMBER=$(MOCHIOS_BUILD_NUMBER)', context['MOCHIOS_CARGO'])

    def test_isolated_test_web_pki_needs_development_signatures(self):
        version = 'release="27"\nbuild=1'
        config = self.version.parent / '.config'
        normal = self.generate(version)
        self.assertEqual(normal['SERVICE_FEATURES'], '')
        self.assertEqual(normal['APPSTORE_ENV'], 'env -u APPSTORE_API_BASE_URL')
        config.write_text('DEVELOPMENT_TEST_WEB_PKI=y\n')
        with self.assertRaises(subprocess.CalledProcessError):
            self.generate(version)
        config.write_text('DEVELOPMENT_TEST_WEB_PKI=y\nDEVELOPMENT_SYSTEM_SIGNATURES=y\n')
        test = self.generate(version)
        self.assertEqual(test['SERVICE_FEATURES'], '--features network/test-web-pki')
        self.assertIn('https://tls.test.mochios:', test['APPSTORE_ENV'])

    def test_missing_or_invalid_release_never_publishes_a_context(self):
        for content in ['build=1', 'release="27.0.0"', 'release="27.0.0"\nbuild=-1',
                        'release="27.0.0"\nbuild=true', 'release="27.0.0 extra"\nbuild=1']:
            with self.subTest(content=content), self.assertRaises(subprocess.CalledProcessError):
                self.generate(content)
            self.assertFalse(self.output.exists())
