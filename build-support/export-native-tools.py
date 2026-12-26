#!/usr/bin/env python3
"""Validate the native producer inputs. MDP exports AppCore from the recipe.

The developer tools package consumes the SDK and binaries directly. Do not
materialize another system tree alongside the producer archive.
"""
import argparse
import hashlib
import importlib.util
import os
from pathlib import Path

KIT = Path(__file__).resolve().parent
spec = importlib.util.spec_from_file_location("native_staging", KIT / "stage-development-tools.py")
staging = importlib.util.module_from_spec(spec)
spec.loader.exec_module(staging)


def verify_vim(release: Path) -> None:
    ready = staging.required(release / ".ready").read_text().strip()
    binary = staging.required(release / "stage/system/bin/vim")
    with binary.open("rb") as stream:
        if hashlib.file_digest(stream, "sha256").hexdigest() != ready:
            raise ValueError("Vim binary does not match the completed build")
    staging.required(KIT / "ports/vim/manifest.toml")


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--sdk", required=True, type=Path)
    args = parser.parse_args()
    root = Path(os.environ["MDP_CONTEXT"]).resolve()
    if "USER_INSTALL_DEVELOPER_TOOLS=y" not in (root / ".config").read_text().splitlines():
        return
    cache = root / "out/cache"
    inputs = staging.native_inputs(
        args.sdk, cache / "llvm/build-target", cache / "rust/target/x86_64-unknown-mochios/release",
    )
    verify_vim(cache / "vim/release")
    print(f"Verified {len(inputs)} native inputs and Vim")


if __name__ == "__main__":
    main()
