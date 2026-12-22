"""Collect private review materials separately from the player. This is not GPL clearance."""
import base64
import hashlib
import io
import json
import os
from pathlib import Path
import re
import subprocess
import tarfile
import tomllib
import urllib.request
import zipfile


ROOT = Path(__file__).resolve().parents[2]
os.chdir(ROOT)
WORK = ROOT / "target/beta"
OUT = WORK / "out"
CACHE = WORK / "source-cache"
CACHE.mkdir(exist_ok=True)
META = json.loads((OUT / "MANIFEST.json").read_text("utf8"))
TARGET = META["target"]
REV = META["revision"]
if not re.fullmatch("[0-9a-f]{40}", REV) or TARGET not in (
    "x86_64-pc-windows-msvc", "x86_64-pc-windows-gnu"
):
    raise ValueError("Invalid build manifest")
if subprocess.run(["git", "diff", "--ignore-all-space", "--quiet", REV, "--",
                            "Cargo.lock", "Cargo.toml", "apps", "crates"]).returncode:
    raise ValueError("Generate using an unmodified build tree")
OUTPUT = OUT / "OpenPlayer-Beta-2-Source-Materials.zip"
MEDIA = [
    ("mpv-player/mpv", "afd386480c27e8556e9fdef503a9ca82ab754d4f", "afd386480c"),
    ("FFmpeg/FFmpeg", "a08586ab61540afbf523538f6896af8969a22483", "a08586ab6"),
    ("haasn/libplacebo", "bd819969bc5de677e9ed01bba984d8799a7ea04e", "bd81996"),
    ("shinchiro/mpv-winbuild-cmake", "75033c1e5b207aee88d0c44a5839331ba64dfb5d", "75033c1e5b207aee88d0c44a5839331ba64dfb5d"),
]


def get(url, key):
    path = CACHE / key
    if path.exists():
        return path.read_bytes()
    with urllib.request.urlopen(url, timeout=90) as response:
        data = response.read(64 * 1024 * 1024)
    path.write_bytes(data)
    return data


def collect(z):
    z.writestr("README.txt", f"""OpenPlayer 0.2.0 Beta 2, private source review, {REV}
Start in OpenPlayer.tar.gz with docs/RELEASE_ENGINEERING.md. The build manifest
and notices identify the packaged products. Never extract third-party archives
over source trees or run setup scripts without review.
Media versions and build recipes are included. The libplacebo version string
reports v7.414.0 (v7.387.0-254-gbd81996-dirty). Its base commit is included.
The build recipe substitutes glad and fast_float. The complete local diff and
exact transitive codec revisions cannot be inferred from the release alone.
recipe-inputs.tsv lists upstream build definitions, including optional targets.
They are not evidence that all those libraries were linked. Reconcile those
inputs with the actual build log, patches, license and distribution obligations
or rebuild from fully pinned sources before any external redistribution.
Rust normal dependencies and runtime npm tarballs are checked against the
lockfiles. Platform tools, OS, SDK, build-only dependencies and separately
installed optional components are not vendored. This is an incomplete
corresponding-source audit, not a redistribution offer or legal clearance.
""")
    for name in ["MANIFEST.json", "THIRD_PARTY_NOTICES.txt"]:
        z.write(OUT / name, name)
    for name, repo, rev in [
        ("OpenPlayer", ROOT, REV),
        ("Vulkan-Loader", WORK / "Loader", "da8d2caad9341ca8c5a7c3deba217d7da50a7c24"),
        ("Vulkan-Headers", WORK / "Headers", "2cd90f9d20df57eac214c148f3aed885372ddcfe"),
    ]:
        z.writestr(name + ".tar.gz", subprocess.check_output(
            ["git", "-C", repo, "archive", "--format=tar.gz", "--prefix=" + name + "/", rev]))
    inventory = ["recipe\tupstream\trevision in recipe"]
    for repo, rev, ref in MEDIA:
        key = repo.split("/")[1] + "-" + ref + ".tar.gz"
        archive = get(f"https://codeload.github.com/{repo}/tar.gz/{ref}", key)
        with tarfile.open(fileobj=io.BytesIO(archive), mode="r:gz") as tf:
            if tf.pax_headers.get("comment") != rev:
                raise ValueError("Verify upstream commit " + repo)
            if repo.startswith("shinchiro/"):
                for item in tf:
                    if item.isfile() and re.fullmatch("[^/]+/packages/[^/]+[.]cmake", item.name):
                        text = tf.extractfile(item).read().decode("utf8")
                        project = Path(item.name).stem
                        upstream = re.search(r"(?m)^\s*(?:GIT_REPOSITORY|URL)\s+([^\s]+)", text)
                        tag = re.search(r"(?m)^\s*(?:GIT_TAG|URL_HASH)\s+([^\s]+)", text)
                        inventory.append("\t".join([project, upstream[1] if upstream else "see recipe",
                                                    tag[1] if tag else "review required"]))
        z.writestr("media/" + key, archive)
    z.writestr("recipe-inputs.tsv", "\n".join(inventory) + "\n")
    tree = subprocess.check_output([
        "cargo", "tree", "--locked", "--offline", "-p", "openplayer", "--target", TARGET,
        "--features", "distribution", "--edges", "normal", "--prefix", "none", "--format", "{p} {l}"
    ]).decode().replace(" (*)", "")
    registry = Path(os.getenv("CARGO_HOME", Path.home() / ".cargo")) / "registry/cache"
    checks = {(p["name"], p["version"]): p["checksum"]
              for p in tomllib.loads(Path("Cargo.lock").read_text("utf8"))["package"] if "checksum" in p}
    rows = sorted({line for line in tree.splitlines() if not line.startswith("openplayer")})
    z.writestr("rust-runtime.txt", "\n".join(rows) + "\n")
    for row in rows:
        name, version, *_ = row.split()
        key = f"{name}-{version[1:]}.crate"
        data = next(registry.glob("*/" + key)).read_bytes()
        if hashlib.sha256(data).hexdigest() != checks[name, version[1:]]:
            raise ValueError(key)
        z.writestr("rust/" + key, data)
    packages = json.loads(Path("apps/desktop/ui/package-lock.json").read_text("utf8"))["packages"]
    for folder, p in packages.items():
        if not folder or (p.get("dev") and folder != "node_modules/tailwindcss"):
            continue
        url = p["resolved"]
        if not url.startswith("https://registry.npmjs.org/"):
            raise ValueError("Review registry")
        key = url.split("/")[-1]
        data = get(url, key)
        if "sha512-" + base64.b64encode(hashlib.sha512(data).digest()).decode() != p["integrity"]:
            raise ValueError(key)
        z.writestr("frontend/" + key, data)
    print(len(rows), "Rust archives,", len(inventory) - 1, "recipe definitions")


if OUTPUT.exists():
    raise SystemExit("Keep prior review material outside staging.")
temporary = CACHE / "in-progress.zip"
with zipfile.ZipFile(temporary, "w") as package:
    collect(package)
with zipfile.ZipFile(temporary) as package:
    if package.testzip() is not None:
        raise SystemExit("Archive verification failed")
temporary.rename(OUTPUT)
with (OUT / "SHA256SUMS.txt").open("ab") as manifest, OUTPUT.open("rb") as data:
    digest = hashlib.file_digest(data, "sha256").hexdigest()
    manifest.write(f"{digest}  {OUTPUT.name}\n".encode())
print(OUTPUT.name, digest)
