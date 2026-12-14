#!/usr/bin/env python3
"""Package the Linux builds of a release.

usage: scripts/package-linux.py <version>

Reads dist/lumora-linux-{x86_64,aarch64,riscv64} (scripts/build-linux.sh)
and writes into dist/v<version>/:
  lumora_<version>_ubuntu24.04_{amd64,arm64,riscv64}.deb
  lumora-<version>-linux-{x86_64,aarch64,riscv64}.tar.gz

The tag v<version> must exist: README, LICENSE and notices are taken from
it, and the tar.gz entries carry its commit time, so the same binaries
always give the same files. The icon is packaging/icon-512.png. Needs only Python 3 (no dpkg).
"""
import gzip, io, os, subprocess, sys, tarfile

root = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
if len(sys.argv) != 2:
    sys.exit(__doc__)
version = sys.argv[1]
tag = f"v{version}"
out = os.path.join(root, "dist", tag)
os.makedirs(out, exist_ok=True)

git = lambda *a: subprocess.run(["git", "-C", root, *a], check=True, capture_output=True).stdout
show = lambda p: git("show", f"{tag}:{p}")
mtime = int(git("log", "-1", "--format=%ct", tag))
icon = open(os.path.join(root, "packaging", "icon-512.png"), "rb").read()
binary = lambda arch: open(os.path.join(root, "dist", f"lumora-linux-{arch}"), "rb").read()

desktop = b"""[Desktop Entry]
Type=Application
Name=Lumora
Comment=GPU-accelerated terminal emulator
Exec=lumora
Icon=lumora
Terminal=false
Categories=System;TerminalEmulator;
"""

# ---- Ubuntu .deb (ar archive of control.tar.gz and data.tar.gz) ---------------

def targz(entries):
    """entries: list of (path, bytes, mode). Directories are implied."""
    raw = io.BytesIO()
    with tarfile.open(fileobj=raw, mode="w", format=tarfile.GNU_FORMAT) as t:
        dirs = set()
        for path, _, _ in entries:
            parts = path.split("/")[1:-1]
            for i in range(1, len(parts) + 1):
                dirs.add("./" + "/".join(parts[:i]))
        for d in sorted(dirs):
            ti = tarfile.TarInfo(d); ti.type = tarfile.DIRTYPE; ti.mode = 0o755
            ti.uname = ti.gname = "root"; t.addfile(ti)
        for path, data, mode in entries:
            ti = tarfile.TarInfo(path); ti.size = len(data); ti.mode = mode
            ti.uname = ti.gname = "root"; t.addfile(ti, io.BytesIO(data))
    buf = io.BytesIO()
    with gzip.GzipFile(fileobj=buf, mode="wb", mtime=0) as g:
        g.write(raw.getvalue())
    return buf.getvalue()

def ar(members):
    o = bytearray(b"!<arch>\n")
    for name, data in members:
        o += f"{name:<16}{0:<12}{0:<6}{0:<6}{'100644':<8}{len(data):<10}`\n".encode()
        o += data
        if len(data) % 2:
            o += b"\n"
    return bytes(o)

for deb_arch, arch in {"amd64": "x86_64", "arm64": "aarch64", "riscv64": "riscv64"}.items():
    data_entries = [
        ("./usr/bin/lumora", binary(arch), 0o755),
        ("./usr/share/applications/lumora.desktop", desktop, 0o644),
        ("./usr/share/icons/hicolor/512x512/apps/lumora.png", icon, 0o644),
        ("./usr/share/doc/lumora/copyright", show("LICENSE"), 0o644),
        ("./usr/share/doc/lumora/THIRD-PARTY-NOTICES.md", show("THIRD-PARTY-NOTICES.md"), 0o644),
    ]
    size_kb = sum((len(d) + 1023) // 1024 for _, d, _ in data_entries)
    control = f"""Package: lumora
Version: {version}
Section: utils
Priority: optional
Architecture: {deb_arch}
Maintainer: Lumora Project
Installed-Size: {size_kb}
Depends: libc6 (>= 2.39), libgcc-s1, libx11-6, libxcb1, libxkbcommon0, libwayland-client0, fonts-dejavu-core
Recommends: libvulkan1, mesa-vulkan-drivers, fonts-noto-cjk, fonts-noto-color-emoji
Homepage: https://gitea.janga.net/janga/Lumora
Description: GPU-accelerated terminal emulator
 Lumora provides tabs and split panes, terminal graphics, a CPU fallback,
 and a Linux framebuffer mode. Menus, preferences and the manual are
 available in English, Chinese, Japanese, Vietnamese and Korean.
"""
    deb = ar([
        ("debian-binary", b"2.0\n"),
        ("control.tar.gz", targz([("./control", control.encode(), 0o644)])),
        ("data.tar.gz", targz(data_entries)),
    ])
    path = os.path.join(out, f"lumora_{version}_ubuntu24.04_{deb_arch}.deb")
    open(path, "wb").write(deb)
    print("built", path)

# ---- tar.gz for other distributions, with install.sh ------------------------

install_sh = rb'''#!/bin/sh
# Install Lumora for this user (default ~/.local) or for everyone:
#   ./install.sh                 -> ~/.local/bin/lumora
#   sudo ./install.sh /usr/local -> /usr/local/bin/lumora
set -e
PREFIX="${1:-$HOME/.local}"
here=$(cd "$(dirname "$0")" && pwd)
mkdir -p "$PREFIX/bin" "$PREFIX/share/applications" "$PREFIX/share/icons/hicolor/512x512/apps"
cp "$here/lumora" "$PREFIX/bin/lumora"
chmod 755 "$PREFIX/bin/lumora"
cp "$here/lumora.png" "$PREFIX/share/icons/hicolor/512x512/apps/lumora.png"
sed "s|^Exec=lumora|Exec=$PREFIX/bin/lumora|" "$here/lumora.desktop" > "$PREFIX/share/applications/lumora.desktop"
echo "Lumora installed: $PREFIX/bin/lumora"
case ":$PATH:" in *":$PREFIX/bin:"*) ;; *) echo "Add $PREFIX/bin to PATH to run 'lumora' from a shell." ;; esac
'''

for arch in ("x86_64", "aarch64", "riscv64"):
    top = f"lumora-{version}-linux-{arch}"
    files = [
        ("lumora", binary(arch), 0o755),
        ("install.sh", install_sh, 0o755),
        ("lumora.desktop", desktop, 0o644),
        ("lumora.png", icon, 0o644),
        ("README.md", show("README.md"), 0o644),
        ("LICENSE", show("LICENSE"), 0o644),
        ("THIRD-PARTY-NOTICES.md", show("THIRD-PARTY-NOTICES.md"), 0o644),
    ]
    raw = io.BytesIO()
    with tarfile.open(fileobj=raw, mode="w") as t:
        d = tarfile.TarInfo(top); d.type = tarfile.DIRTYPE; d.mode = 0o755; d.mtime = mtime; t.addfile(d)
        for name, data, mode in files:
            ti = tarfile.TarInfo(f"{top}/{name}"); ti.size = len(data); ti.mode = mode; ti.mtime = mtime
            ti.uname = ti.gname = "root"
            t.addfile(ti, io.BytesIO(data))
    path = os.path.join(out, f"{top}.tar.gz")
    with open(path, "wb") as f, gzip.GzipFile(fileobj=f, mode="wb", mtime=0, filename="") as g:
        g.write(raw.getvalue())
    print("built", path)
