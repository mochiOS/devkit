#!/usr/bin/env python3
"""Export local SDK bindings for independently owned mochiOS producer pipelines."""
import json
import os
from pathlib import Path
import re
import shlex
import tomllib

root = Path(os.environ['MDP_CONTEXT']).resolve()
kit = Path(__file__).resolve().parent
(root / "out/tmp").mkdir(parents=True, exist_ok=True, mode=0o700)
values = {'ROOT': str(root), 'OUT': str(root / 'out'), 'MMAKE_OUT': str(root / 'out/build/os'),
          'SCRIPTS': str(root / 'scripts'), 'HOST_TOOLS_DIR': str(root / 'out/build/os/host-tools')}
for line in (root / '.config').read_text().splitlines():
    if line.strip() and not line.startswith('#') and '=' in line:
        key, value = line.split('=', 1)
        values[key] = shlex.split(value)[0]
for line in (kit / 'toolchain.mk').read_text().splitlines():
    match = re.match(r'([A-Z_][A-Z0-9_]*)\s*(:=|\+=)\s*(.*)', line)
    if match:
        key, op, value = match.groups()
        values[key] = (values.get(key, '') + ' ' if op == '+=' else '') + value
# These bindings are expanded in shell commands. Use the workspace's locked
# release metadata and reject invalid values before writing any context.
version_file = Path(os.environ.get('MDP_VERSION_FILE', root / 'version.toml'))
version = tomllib.loads(version_file.read_text())
release, build = version.get('release'), version.get('build')
if not isinstance(release, str) or not re.fullmatch(r'[0-9][0-9A-Za-z.+_-]*', release):
    raise ValueError(f'Invalid release in {version_file}')
if type(build) is not int or build < 0:
    raise ValueError(f'Invalid build number in {version_file}')
values.update(MOCHIOS_VERSION=release, MOCHIOS_BUILD_NUMBER=str(build))
# Keep both the test trust store and the client endpoint in the locked profile.
test_web = values.get('DEVELOPMENT_TEST_WEB_PKI', 'n') == 'y'
if test_web and values.get('DEVELOPMENT_SYSTEM_SIGNATURES') != 'y':
    raise ValueError('Test HTTPS requires development System signatures')
values['SERVICE_FEATURES'] = '--features network/test-web-pki' if test_web else ''
values['APPSTORE_ENV'] = ('env APPSTORE_API_BASE_URL=https://tls.test.mochios:18723/api/v1'
                          if test_web else 'env -u APPSTORE_API_BASE_URL')
values['SIGNING_CARGO_PATCHES'] = '--config ' + shlex.quote('patch.\"https://github.com/mochiOS/syscalls\".mochios-certificate.path=' + json.dumps(str(root / 'user/crates/certificate')))
values.update(
    MSIGN='$(HOST_TOOLS_DIR)/release/msign',
    MPACK='$(HOST_TOOLS_DIR)/release/mpack',
    EAC='$(HOST_TOOLS_DIR)/release/eac',
)
# The producer kit owns compiler definitions, not the product's root Makefile.
output = Path(os.environ['MDP_VARIABLES'])
output.parent.mkdir(parents=True, exist_ok=True)
text = json.dumps(values, indent=2) + '\n'
if not output.exists() or output.read_text() != text:
    output.write_text(text)
