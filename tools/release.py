#!/usr/bin/env python3
"""Release checks, archive staging, verification and notes."""

import re
import subprocess
import sys
import tarfile
import zipfile
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
SECTIONS = ("Added", "Changed", "Fixed")


def fail(message):
    print(f"FAIL {message}", file=sys.stderr)
    sys.exit(1)


def ok(message):
    print(f"PASS {message}")


def version_from_tag(tag):
    if not re.fullmatch(r"v\d+\.\d+\.\d+", tag):
        fail(f"release tag must look like vX.Y.Z, got {tag}")
    return tag[1:]


def workspace_version():
    text = (ROOT / "Cargo.toml").read_text(encoding="utf-8")
    block = re.search(r"^\[workspace\.package\]\s*$(.*?)(?=^\[|\Z)", text, re.M | re.S)
    if not block:
        fail("Cargo.toml has no [workspace.package]")
    version = re.search(r'^version\s*=\s*"([^"]+)"', block.group(1), re.M)
    if not version:
        fail("Cargo.toml [workspace.package] has no version")
    return version.group(1)


def member_names():
    text = (ROOT / "Cargo.toml").read_text(encoding="utf-8")
    block = re.search(r"^members\s*=\s*\[(.*?)\]", text, re.M | re.S)
    if not block:
        fail("Cargo.toml has no members list")
    names = []
    for member in re.findall(r'"([^"]+)"', block.group(1)):
        crate = ROOT / member / "Cargo.toml"
        if not crate.is_file():
            fail(f"missing member manifest {member}/Cargo.toml")
        text = crate.read_text(encoding="utf-8")
        name = re.search(r'^name\s*=\s*"([^"]+)"', text, re.M)
        if not name:
            fail(f"{member}/Cargo.toml has no package name")
        if "version.workspace = true" not in text:
            fail(f"{member}/Cargo.toml does not inherit the workspace version")
        names.append(name.group(1))
    return names


def lock_versions():
    text = (ROOT / "Cargo.lock").read_text(encoding="utf-8")
    out = {}
    for chunk in text.split("[[package]]")[1:]:
        name = re.search(r'^name\s*=\s*"([^"]+)"', chunk, re.M)
        version = re.search(r'^version\s*=\s*"([^"]+)"', chunk, re.M)
        if name and version:
            out.setdefault(name.group(1), []).append(version.group(1))
    return out


def changelog_section(version):
    text = (ROOT / "CHANGELOG.md").read_text(encoding="utf-8")
    heading = re.search(rf"^## v?{re.escape(version)}\s*$", text, re.M)
    if not heading:
        fail(f"CHANGELOG.md has no ## {version} section")
    rest = text[heading.end():]
    next_heading = re.search(r"^## ", rest, re.M)
    body = (rest[: next_heading.start()] if next_heading else rest).strip()
    if not body:
        fail(f"CHANGELOG.md section for {version} is empty")
    subs = re.findall(r"^### (.+?)\s*$", body, re.M)
    if not subs:
        fail(f"CHANGELOG.md section for {version} has no Added, Changed or Fixed subsection")
    for sub in subs:
        if sub not in SECTIONS:
            fail(f"CHANGELOG.md section for {version} uses unknown subsection {sub}")
    if "](" in body:
        fail(f"CHANGELOG.md section for {version} contains a link")
    return body, subs


def container_digest():
    text = (ROOT / "src/crates/webstack-definition/src/lib.rs").read_text(encoding="utf-8")
    found = re.search(
        r'CONTAINER_IMAGE:\s*&str\s*=\s*"webmoat-container@sha256:([0-9a-f]{64})"', text
    )
    if not found:
        fail("container digest pin missing from webstack-definition")
    return found.group(1)


def check_spec_versions(version):
    checks = {
        "docs/specsheet/02-webmoat.md": [
            f"`version` prints `webmoat {version}`",
            f"webmoat.exe {version}",
        ],
        "docs/specsheet/03-gatehouse.md": [
            f"`version` prints `gatehouse {version}`",
            f'"version":"{version}"',
            f"gatehouse.exe {version}",
        ],
        "docs/specsheet/07-mcp-surface.md": [
            f'"version":"{version}"',
        ],
    }
    for rel, needles in checks.items():
        text = (ROOT / rel).read_text(encoding="utf-8")
        for needle in needles:
            if needle not in text:
                fail(f"{rel} missing version text {needle!r}")


def cmd_check(tag):
    version = version_from_tag(tag)
    if workspace_version() != version:
        fail(f"Cargo.toml workspace version {workspace_version()} does not match tag {tag}")
    ok(f"workspace version {version}")
    names = member_names()
    locked = lock_versions()
    for name in names:
        versions = locked.get(name)
        if not versions:
            fail(f"Cargo.lock has no package entry for {name}")
        for got in versions:
            if got != version:
                fail(f"Cargo.lock {name} version {got} does not match {version}")
    ok(f"Cargo.lock workspace members at {version} ({len(names)} crates)")
    body, subs = changelog_section(version)
    ok(f"CHANGELOG.md {version} section: {', '.join(subs)}")
    check_spec_versions(version)
    ok(f"spec version text at {version}")
    digest = container_digest()
    for path in sorted((ROOT / "e2e-smoke-tests").glob("*.sh")):
        for found in re.findall(
            r"webmoat-container@sha256:([0-9a-f]{64})", path.read_text(encoding="utf-8")
        ):
            if found != digest:
                fail(
                    f"{path.relative_to(ROOT)} container digest {found} differs from {digest}"
                )
    ok(f"container digest pin sha256:{digest}")


def cmd_check_container(image_id):
    expected = container_digest()
    if image_id != f"sha256:{expected}":
        fail(f"built container image {image_id} does not match pinned digest sha256:{expected}")
    ok(f"container image matches pinned digest {image_id}")


def linux_archive(version, dist):
    return dist / f"web-container-{version}-x86_64-linux-gnu.tar.gz"


def windows_archive(version, dist):
    return dist / f"web-container-{version}-x86_64-windows.zip"


def container_archive(version, dist):
    return dist / f"webmoat-container-{version}-x86_64-docker.tar"


def stage(version, dist):
    linux = dist / "linux-x64"
    windows = dist / "windows-x64"
    for name in ("webmoat", "gatehouse"):
        if not (linux / name).is_file():
            fail(f"missing {linux / name}")
    for name in ("webmoat.exe", "gatehouse.exe"):
        if not (windows / name).is_file():
            fail(f"missing {windows / name}")
    license_file = ROOT / "LICENSE"
    if not license_file.is_file():
        fail("missing LICENSE")
    container = container_archive(version, dist)
    if not container.is_file() or container.stat().st_size == 0:
        fail(f"missing or empty {container}")
    zip_path = windows_archive(version, dist)
    with zipfile.ZipFile(zip_path, "w", zipfile.ZIP_DEFLATED) as archive:
        for name in ("webmoat.exe", "gatehouse.exe"):
            archive.write(windows / name, name)
        archive.write(license_file, "LICENSE")
    tar_path = linux_archive(version, dist)
    with tarfile.open(tar_path, "w:gz") as archive:
        for name in ("webmoat", "gatehouse"):
            info = archive.gettarinfo(str(linux / name), arcname=name)
            info.mode = 0o755
            with (linux / name).open("rb") as handle:
                archive.addfile(info, handle)
        archive.add(license_file, arcname="LICENSE")
    ok(f"staged {zip_path.name} and {tar_path.name}")


def verify(version, dist):
    license_bytes = (ROOT / "LICENSE").read_bytes()
    zip_path = windows_archive(version, dist)
    tar_path = linux_archive(version, dist)
    container = container_archive(version, dist)
    for path in (zip_path, tar_path, container):
        if not path.is_file() or path.stat().st_size == 0:
            fail(f"missing or empty {path}")
    with zipfile.ZipFile(zip_path) as archive:
        names = sorted(archive.namelist())
        if names != ["LICENSE", "gatehouse.exe", "webmoat.exe"]:
            fail(f"{zip_path.name} members are {names}")
        for name in ("webmoat.exe", "gatehouse.exe"):
            if archive.read(name) != (dist / "windows-x64" / name).read_bytes():
                fail(f"{zip_path.name} {name} differs from the built binary")
        if archive.read("LICENSE") != license_bytes:
            fail(f"{zip_path.name} LICENSE differs from the repository file")
    with tarfile.open(tar_path, "r:gz") as archive:
        members = {member.name: member for member in archive.getmembers()}
        if sorted(members) != ["LICENSE", "gatehouse", "webmoat"]:
            fail(f"{tar_path.name} members are {sorted(members)}")
        for name in ("webmoat", "gatehouse"):
            if archive.extractfile(members[name]).read() != (dist / "linux-x64" / name).read_bytes():
                fail(f"{tar_path.name} {name} differs from the built binary")
            if not members[name].mode & 0o111:
                fail(f"{tar_path.name} {name} is not executable")
        if archive.extractfile(members["LICENSE"]).read() != license_bytes:
            fail(f"{tar_path.name} LICENSE differs from the repository file")
    for name in ("webmoat", "gatehouse"):
        binary = dist / "linux-x64" / name
        binary.chmod(0o755)
        result = subprocess.run([str(binary), "version"], capture_output=True, text=True)
        if result.returncode != 0 or result.stdout.strip() != f"{name} {version}":
            fail(
                f"{name} version answered {result.stdout.strip()!r} with exit {result.returncode}"
            )
    ok(f"verified release archives for {version}")


def notes(version):
    body, _ = changelog_section(version)
    digest = container_digest()
    changes = re.sub(r"^### ", "## ", body, flags=re.M)
    print(
        f"""# web-container v{version}

Web access for agents with prompt injection defense through a disposable Docker container.

## Assets

| file | contents |
| --- | --- |
| `web-container-{version}-x86_64-windows.zip` | `webmoat.exe`, `gatehouse.exe`, `LICENSE` |
| `web-container-{version}-x86_64-linux-gnu.tar.gz` | `webmoat`, `gatehouse` (Linux x86_64, glibc), `LICENSE` |
| `webmoat-container-{version}-x86_64-docker.tar` | container image archive for `docker load -i` |
| `RELEASE.md` | this release text |
| `SHA256SUMS` | checksums of the files above except itself |

## Install

Unpack the archive for the host, run `webmoat install` and `gatehouse install` from the unpacked folder (add `--no-autostart` for bridge-managed roots), then mint a client token with `gatehouse token mint --client <name>`. Load the container image with `docker load -i webmoat-container-{version}-x86_64-docker.tar`; the loaded image ID is `sha256:{digest}`, the digest pinned in the generated container definitions.

{changes}
"""
    )


def main():
    args = sys.argv[1:]
    if len(args) == 2 and args[0] == "check":
        cmd_check(args[1])
    elif len(args) == 2 and args[0] == "check-container":
        cmd_check_container(args[1])
    elif len(args) == 3 and args[0] == "stage":
        stage(args[1], Path(args[2]).resolve())
    elif len(args) == 3 and args[0] == "verify":
        verify(args[1], Path(args[2]).resolve())
    elif len(args) == 2 and args[0] == "notes":
        notes(args[1])
    else:
        fail(
            "usage: release.py check <tag> | check-container <image-id> | stage <version> <dist> | verify <version> <dist> | notes <version>"
        )


if __name__ == "__main__":
    main()
