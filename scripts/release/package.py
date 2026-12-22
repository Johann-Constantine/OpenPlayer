"""Package the locked Windows release. Run from the repository root after Cargo."""
import hashlib
import io
import json
import os
from pathlib import Path
import re
import shutil
import subprocess
import sys
import tarfile
import tempfile
import traceback
import urllib.request
import zipfile

import pefile

ROOT = Path(__file__).resolve().parents[2]
os.chdir(ROOT)
DESKTOP = ROOT / "apps/desktop"
TOOLS = ROOT / "scripts/release"
TARGET = sys.argv[1]
if TARGET not in ("x86_64-pc-windows-gnu", "x86_64-pc-windows-msvc"):
    sys.exit("Expected Windows x64 target")
RELEASE = ROOT / "target" / TARGET / "release"
WORK = ROOT / "target/beta"
PREFLIGHT = sys.argv[2:] == ["--preflight"]
if sys.argv[2:] and not PREFLIGHT:
    sys.exit("Unknown packaging options")
NAME = "OpenPlayer-Beta-2"
VERSION = json.loads((DESKTOP / "tauri.conf.json").read_text("utf8"))["version"]
MPV = "https://github.com/shinchiro/mpv-winbuild-cmake/releases/download/20261210/mpv-dev-x86_64-20261210-git-afd386480c.7z"
SDK = "https://api.nuget.org/v3-flatcontainer/microsoft.web.webview2/1.0.3800.47/microsoft.web.webview2.1.0.3800.47.nupkg"
LOADER = "da8d2caad9341ca8c5a7c3deba217d7da50a7c24"
HEADERS = "2cd90f9d20df57eac214c148f3aed885372ddcfe"
TEXT = {"INSTALL-EN.txt", "INSTALL-TR.txt", "INSTALL-FA.txt", "KNOWN_ISSUES.md", "TESTING_GUIDE.md", "THIRD_PARTY_NOTICES.txt", "RELEASE_NOTES.md"}
BIN = {"openplayer.exe", "ffmpeg.exe", "vulkan-1.dll", "libmpv-2.dll", "WebView2Loader.dll"}


def check(ok, message):
    if not ok:
        sys.exit(message)


def run(*args, **kw):
    name = Path(args[0]).name
    if (os.environ.get("GITHUB_ACTIONS") == "true" and not os.environ.get("OPENPLAYER_SIGN_MODE")
            and name in {"node", "makensis.exe"}):
        # Only surface compiler diagnostics on unsigned jobs. URL queries may
        # contain temporary credentials, so omit URLs from check annotations.
        result = subprocess.run(args, stdout=subprocess.PIPE, stderr=subprocess.STDOUT,
                                encoding="utf8", errors="replace", **kw)
        print(result.stdout)
        if result.returncode:
            errors = [line for line in result.stdout.splitlines() if re.search(
                "error|fail|missing|could not|unsupported|not found", line, re.I)]
            message = re.sub(r"https?://\S+", "[URL]", " ".join(errors[-4:]))
            sys.exit(f"{name} exited with {result.returncode} {message}")
    else:
        subprocess.run(args, check=True, **kw)


def output(*args):
    return subprocess.check_output(args, encoding="utf8").strip()


def digest(path):
    with path.open("rb") as f:
        return hashlib.file_digest(f, "sha256").hexdigest()


def get(url, name, sha):
    WORK.mkdir(exist_ok=True, parents=True)
    path = WORK / name
    if not path.exists():
        urllib.request.urlretrieve(url, path)
    check(digest(path) == sha, f"Unexpected checksum for {name}")
    return path


def repo(name, pin):
    dest = WORK / name
    if not dest.exists():
        run("git", "clone", "--depth", "1", "--branch", "v1.4.321",
            f"https://github.com/KhronosGroup/Vulkan-{name}.git", dest)
    check(output("git", "-C", dest, "rev-parse", "HEAD") == pin, name)
    check(not output("git", "-C", dest, "status", "--porcelain"), f"Dirty {name}")
    return dest


def build_loader(headers, loader):
    prefix = WORK / "include-root"
    run("cmake", "-S", headers, "-B", WORK / "hb", "-A", "x64",
        f"-DCMAKE_INSTALL_PREFIX={prefix}", "-DVULKAN_HEADERS_ENABLE_TESTS=OFF",
        "-DVULKAN_HEADERS_ENABLE_MODULE=OFF")
    run("cmake", "--install", WORK / "hb")
    run("cmake", "-S", loader, "-B", WORK / "lb", "-A", "x64",
        f"-DCMAKE_PREFIX_PATH={prefix}", "-DBUILD_TESTS=OFF",
        "-DBUILD_DLL_VERSIONINFO=1.4.321.0", "-DCMAKE_MSVC_RUNTIME_LIBRARY=MultiThreaded")
    run("cmake", "--build", WORK / "lb", "--config", "Release", "--parallel", "3")
    shutil.copyfile(WORK / "lb/loader/Release/vulkan-1.dll", WORK / "vulkan-1.dll")


def windows_installer_tools(stage):
    # Tauri's default Windows NSIS zip contains only x86 targets. Pair its
    # compiler with the matching Debian-built Windows x64 stubs and plug-ins.
    tools = get("https://github.com/tauri-apps/binary-releases/releases/download/nsis-3.13/nsis-3.13.zip",
                "nsis-3.13.zip", "ba63dffc4410ee89193e1cb5a41989991bd77c61068da17e3156d136b7b0b3d8")
    common = get("https://deb.debian.org/debian/pool/main/n/nsis/nsis-common_3.13-1_all.deb",
                 "nsis-common_3.13-1_all.deb", "5d66cf54a09214dd7874a038a94af42894066d1fb136d662619528b0c7ed1c8c")
    with zipfile.ZipFile(tools) as compiler:
        compiler.extractall(stage)
    root = stage / "nsis-3.13"
    # Locate data.tar.xz in the verified ar container without requiring dpkg.
    with common.open("rb") as package:
        check(package.read(8) == b"!<arch>\n", "NSIS package format")
        while header := package.read(60):
            length = int(header[48:58])
            if header[:16].strip().rstrip(b"/") == b"data.tar.xz":
                break
            package.seek(length + length % 2, 1)
        else:
            sys.exit("Missing NSIS target data")
        payload = io.BytesIO(package.read(length))
    with tarfile.open(fileobj=payload, mode="r:xz") as files:
        for entry in files:
            relative = entry.name.removeprefix("./usr/share/nsis/")
            if entry.isfile() and re.fullmatch(
                r"(?:Stubs/[a-z0-9_]+-amd64-unicode|Plugins/amd64-unicode/[a-zA-Z0-9]+\.dll)", relative
            ):
                destination = root / relative
                destination.parent.mkdir(parents=True, exist_ok=True)
                destination.write_bytes(files.extractfile(entry).read())
    for name in ("makensis.exe", "Stubs/zlib-amd64-unicode", "Plugins/amd64-unicode/nsDialogs.dll",
                 "Plugins/amd64-unicode/System.dll"):
        check((root / name).is_file(), f"NSIS compiler or x64 target unavailable: {name}")
    os.environ["NSIS_PATH"] = str(root)
    os.environ["NSISDIR"] = str(root)
    if os.name == "nt":
        # Verify the target before spending time building the player.
        script = stage / "compiler-check.nsi"
        script.write_text('Target amd64-unicode\nUnicode true\nSetCompressor zlib\n'
                          'OutFile "compiler-check.exe"\nSection\nnsDialogs::Create 1018\nSectionEnd\n',
                          encoding="utf-8")
        run(root / "makensis.exe", "-V2", script, cwd=stage)
        with pefile.PE(str(stage / "compiler-check.exe"), fast_load=True) as probe:
            check(probe.FILE_HEADER.Machine == 0x8664, "NSIS did not produce an x64 installer")


def texts(folder):
    for path in sorted(folder.iterdir()):
        if path.is_file() and path.name.upper().startswith(("LICENSE", "COPYING", "NOTICE", "LICENCE")):
            yield path.read_text("utf8", errors="replace")


def notices(sdk, headers, loader):
    yield Path("THIRD_PARTY_NOTICES.md").read_text("utf8")
    yield "Source revision " + output("git", "rev-parse", "HEAD")
    yield Path("LICENSE").read_text("utf8")
    for path in sorted(Path("crates/playback/shaders").iterdir()):
        if path.is_file():
            yield path.name + "\n" + path.read_text("utf8")
    for path in [loader / "LICENSE.txt", headers / "LICENSE.md",
                 headers / "LICENSES/MIT.txt", headers / "LICENSES/Apache-2.0.txt"]:
        yield path.read_text("utf8")
    yield (loader / "loader/cJSON.c").read_text("utf8").split("*/")[0] + "*/"
    for name in ["LICENSE.txt", "NOTICE.txt"]:
        yield sdk.read(name).decode("utf-8-sig")
    ui = DESKTOP / "ui"
    for name, info in json.loads((ui / "package-lock.json").read_text("utf8"))["packages"].items():
        if name and (not info.get("dev") or name == "node_modules/tailwindcss"):
            yield f"{name[13:]} {info['version']} {info.get('license', '')}"
            yield from texts(ui / name)
    crates = Path(os.getenv("CARGO_HOME", Path.home() / ".cargo")) / "registry/src"
    tree = output("cargo", "tree", "--locked", "--offline", "-p", "openplayer",
                  "--target", TARGET, "--features", "distribution", "--edges", "normal",
                  "--prefix", "none", "--format", "{p} {l}")
    for row in sorted(set(tree.replace(" (*)", "").splitlines())):
        name, version, *_ = row.split()
        if name.startswith("openplayer"):
            continue
        yield row
        folder = next(crates.glob(f"*/{name}-{version[1:]}"))
        yield from texts(folder)


def validate(path):
    pe = pefile.PE(str(path), fast_load=True)
    try:
        check(pe.FILE_HEADER.Machine == 0x8664, f"Wrong architecture {path}")
        pe.parse_data_directories(directories=[1, 2, 13])
        deps = {entry.dll.decode().lower() for attr in ("DIRECTORY_ENTRY_IMPORT", "DIRECTORY_ENTRY_DELAY_IMPORT")
                for entry in getattr(pe, attr, [])}
        system = set("""advapi32 avicap32 avrt bcrypt bcryptprimitives cfgmgr32 comctl32 combase
            comdlg32 crypt32 d2d1 d3d11 d3d12 dcomp dwmapi dwrite dxcore dxgi gdi32 imm32 msimg32
            iphlpapi kernel32 kernelbase ktmw32 msvcrt ntdll normaliz ole32 oleaut32 opengl32
            propsys rpcrt4 secur32 setupapi shcore shell32 shlwapi user32 userenv uxtheme
            version winmm wldap32 ws2_32 wintrust winhttp wininet psapi dbghelp cryptbase
            wsock32 winspool powrprof dnsapi ncrypt oleacc urlmon ucrtbase wtsapi32""".split())
        unknown = {d for d in deps if not d.startswith(("api-ms-win-", "ext-ms-win-"))
                   and d.removesuffix(".dll") not in system and d not in {n.lower() for n in BIN}}
        check(not unknown, f"Review dependencies for {path.name}: {unknown}")
        if path.suffix == ".exe" and path.name != "ffmpeg.exe":
            meta = pe.FileInfo[0][0].StringTable[0].entries
            check(meta[b"ProductName"] == b"OpenPlayer" and meta[b"ProductVersion"].decode() == VERSION,
                  f"Incorrect version metadata {path}")
        print(path.name, digest(path), sorted(deps))
    finally:
        pe.close()


def sign(path):
    if os.environ.get("OPENPLAYER_SIGN_MODE"):
        script = TOOLS / "sign.ps1"
        os.environ["OPENPLAYER_SIGN_SCRIPT"] = str(script)
        run("powershell.exe", "-NoProfile", "-NonInteractive", "-File", script, path)


def main(staging):
    APP = staging / "app"
    OUT = staging / "out"
    SETUP = OUT / f"{NAME}-Setup-x64.exe"
    PORTABLE = OUT / f"{NAME}-Portable-x64.zip"
    os.environ.pop("OPENPLAYER_SIGN_SCRIPT", None)
    for directory in [APP, OUT]:
        directory.mkdir(parents=True, exist_ok=True)
        check(not any(directory.iterdir()), f"Use an empty staging directory: {directory}")
    ui = DESKTOP / "ui/dist/assets"
    js = "".join(p.read_text("utf8") for p in ui.glob("*.js"))
    check("Watch Together" in js and not re.search("render_external|2600th", js), "Check distribution UI")
    loader = repo("Loader", LOADER)
    headers = repo("Headers", HEADERS)
    if TARGET.endswith("msvc"):
        build_loader(headers, loader)
    shutil.copyfile(WORK / "vulkan-1.dll", APP / "vulkan-1.dll")
    archive = get(MPV, "mpv-windows.7z", "9f7cb0c52e4e1297aa5ab2e33fe59273b81646a8d93b9361042d8d4c875d3af5")
    run(shutil.which("7z") or "7za", "e", archive, "libmpv-2.dll", f"-o{APP}", "-y")
    check(digest(APP / "libmpv-2.dll") == "0cdea144d82472c0fa7b74e6184d30cbea123d2bcad9f4f8dec9bded4fccb62a", "libmpv")
    ff = get(MPV.rsplit("/", 1)[0] + "/ffmpeg-x86_64-git-a08586ab6.7z", "ffmpeg.7z",
             "88538a10a86184e29afbeae821af0939fef3bcbd4e704c018876a3c2d24a8cee")
    run(shutil.which("7z") or "7za", "e", ff, "ffmpeg.exe", f"-o{APP}", "-y")
    check(digest(APP / "ffmpeg.exe") == "deb13419085b6467d2dc8893313acb50b4dcbad79b1528ae53c9ae9f811d9e51", "ffmpeg")
    sdk = get(SDK, "sdk.zip", "56c9f26bdd07916a2d1949fb58a5c7e434dfa1173577dca879206050c4e718db")
    with zipfile.ZipFile(sdk) as z:
        web = APP / "WebView2Loader.dll"
        web.write_bytes(z.read("build/native/x64/WebView2Loader.dll"))
        check(digest(web) == "86545b66cdb0603bc26b626fb9ad610cb6e71f28d468f5ea66df23b03dda96d5", "WebView2")
        (OUT / "THIRD_PARTY_NOTICES.txt").write_text("\n\n".join(notices(z, headers, loader)), "utf8")
    guide = Path("docs/WINDOWS_INSTALLATION.md").read_text("utf8").split("\n## ")
    for lang, body in zip(["EN", "TR", "FA"], guide[1:], strict=True):
        (OUT / f"INSTALL-{lang}.txt").write_text(guide[0][2:] + body, "utf-8-sig")
    shutil.copyfile("docs/RELEASE_NOTES.md", OUT / "RELEASE_NOTES.md")
    shutil.copyfile("docs/BETA_2_KNOWN_ISSUES.md", OUT / "KNOWN_ISSUES.md")
    shutil.copyfile("docs/BETA_2_TESTING.md", OUT / "TESTING_GUIDE.md")
    for name in TEXT:
        shutil.copyfile(OUT / name, APP / name)
    if PREFLIGHT:
        for name in sorted(BIN - {"openplayer.exe"}):
            validate(APP / name)
        print("Verified media, loader, WebView2 and license inventory")
        return
    exe = RELEASE / "openplayer.exe"
    embedded = exe.read_bytes()
    check(b"localhost:1420" not in embedded, "Build with development URL disabled")
    for asset in ui.glob("*.js"):
        check(asset.name.encode() in embedded, "Executable and UI assets differ")
    sign(exe)
    shutil.copyfile(exe, APP / exe.name)
    check({p.name for p in APP.iterdir()} == TEXT | BIN, "Unexpected package contents")
    for name in sorted(BIN):
        validate(APP / name)
    resources = {str(APP / name): name for name in sorted(TEXT | BIN - {exe.name})}
    if TARGET.endswith("gnu"):  # Tauri collects this file automatically on GNU
        check(digest(RELEASE / web.name) == digest(web), "Unexpected Tauri loader")
        del resources[str(web)]
    config = WORK / "resources.json"
    config.write_text(json.dumps({"bundle": {"resources": resources}}), "utf8")
    run("node", TOOLS / "node_modules/@tauri-apps/cli/tauri.js", "bundle", "--target", TARGET,
        "--features", "distribution", "--no-sign", "--no-binary-patching", "--ci", "-c", config, cwd=DESKTOP)
    script = (RELEASE / "nsis/x64/installer.nsi").read_text("utf-8-sig")
    entries = re.findall(r'File "/oname=([^"]+)"', script)
    check(sorted(entries) == sorted(TEXT | BIN), f"Unexpected installer files {entries}")
    for name in TEXT | BIN:
        check('Delete "${dir}\\' + name + '"' in script, f"Missing uninstall rule for {name}")
    shutil.copyfile(RELEASE / f"bundle/nsis/OpenPlayer_{VERSION}_x64-setup.exe", SETUP)
    sign(SETUP)
    validate(SETUP)
    with zipfile.ZipFile(PORTABLE, "w", zipfile.ZIP_DEFLATED) as z:
        for name in sorted(TEXT | BIN):
            z.write(APP / name, f"{NAME}/{name}")
    with zipfile.ZipFile(PORTABLE) as z:
        check(z.testzip() is None, "Corrupt ZIP")
        for name in TEXT | BIN:
            check(hashlib.sha256(z.read(f"{NAME}/{name}")).hexdigest() == digest(APP / name), name)
    (OUT / "MANIFEST.json").write_text(json.dumps({
        "revision": output("git", "rev-parse", "HEAD"), "target": TARGET, "version": VERSION,
        "signing": os.environ.get("OPENPLAYER_SIGN_MODE") or "unsigned",
        "payload": {p.name: {"bytes": p.stat().st_size, "sha256": digest(p)} for p in sorted(APP.iterdir())}
    }, indent=2), "utf8")
    sums = "".join(f"{digest(path)}  {path.name}\n" for path in sorted(OUT.iterdir()))
    (OUT / "SHA256SUMS.txt").write_bytes(sums.encode())
    print(sums)


if __name__ == "__main__":
    try:
        with tempfile.TemporaryDirectory() as temporary:
            if TARGET.endswith("msvc"):
                windows_installer_tools(Path(temporary))
            main(Path(temporary) if PREFLIGHT else WORK)
    except (Exception, SystemExit) as error:
        if os.environ.get("GITHUB_ACTIONS") == "true":
            # Give reviewers a useful check annotation even if logs are inaccessible.
            # Include only our validation messages, never child commands or signed URLs.
            frames = [f for f in traceback.extract_tb(error.__traceback__) if Path(f.filename).resolve() == Path(__file__).resolve()]
            site = next((f for f in reversed(frames) if f.name not in ("check", "run", "output")), frames[-1])
            detail = str(error) if isinstance(error, SystemExit) else type(error).__name__
            if isinstance(error, subprocess.CalledProcessError):
                detail = f"{Path(str(error.cmd[0])).name} exited with {error.returncode}"
            detail = detail[:512].replace("%", "%25").replace("\r", "%0D").replace("\n", "%0A")
            print(f"::error file=scripts/release/package.py,line={site.lineno}::{site.name} - {detail}", flush=True)
        raise
