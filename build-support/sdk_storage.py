"""Share large identical files between immutable local SDK trees."""
import hashlib
import json
import os
from pathlib import Path
import re
import stat
import tempfile


def previous_tree(bindings, contexts, kind):
    """The last binding is only a hint. Never follow it out of the cache."""
    key = 'RUST_SDK' if kind == 'native' else 'SHARED_SDK'
    try:
        path = Path(json.loads(bindings.read_text())[key])
        identity, tree, *_ = path.relative_to(contexts).parts
        if tree != 'tree' or not re.fullmatch('[0-9a-f]{64}', identity):
            return None
        return contexts / identity / tree
    except (OSError, TypeError, KeyError, ValueError):
        return None


def share_file(tree, previous, name, expected):
    """A failed optimization leaves the freshly installed file in place."""
    if (previous is None or previous == tree or previous.parent.parent != tree.parent.parent
            or Path(name).is_absolute() or '..' in Path(name).parts
            or not hasattr(os, 'listxattr')):
        return False
    path = tree / name
    try:
        current = path.lstat()
        if (current.st_size < 1024**2 or current.st_nlink != 1
                or current.st_mode != (stat.S_IFREG | 0o444) or current.st_uid != os.getuid()):
            return False
        source = previous / name
        if path.resolve() != path or source.resolve() != source:
            return False
        # Keep temporary names outside the verified payload. Inspect the
        # actual linked inode before publishing, never a writable fallback.
        with tempfile.TemporaryDirectory(dir=tree.parent, prefix='.share-') as work:
            link = Path(work) / 'candidate'
            os.link(source, link, follow_symlinks=False)
            other = link.lstat()
            if (other.st_mode != current.st_mode or other.st_size != current.st_size
                    or other.st_uid != current.st_uid or other.st_gid != current.st_gid
                    or os.listxattr(link) or os.listxattr(path)):
                return False
            with link.open('rb') as stream:
                if hashlib.file_digest(stream, 'sha256').hexdigest() != expected:
                    return False
            if path.lstat() != current:
                return False
            link.replace(path)
            return True
    except (OSError, RuntimeError, NotImplementedError):
        return False
