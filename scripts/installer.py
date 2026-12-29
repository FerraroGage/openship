"""Puts the finished plain setup inside our own installer (the folder installer/).
    python scripts/installer.py <version> <plain setup.exe> <result.exe> [target]
It reads how much the setup writes from the script that Tauri made for it, so the progress is the real one."""
import os, pathlib, re, shutil, subprocess, sys

top = pathlib.Path(__file__).resolve().parent.parent
version, plain, result, *target = sys.argv[1:]
plain, result = pathlib.Path(plain).resolve(), pathlib.Path(result).resolve()
# <target>/release/bundle/nsis/x.exe was made from <target>/release/nsis/x64/installer.nsi
made = plain.parents[2] / "nsis" / "x64" / "installer.nsi"
text = made.read_text("utf-8-sig")
kb = int(re.search(r'^!define ESTIMATEDSIZE "(\d+)"', text, re.M)[1])
got = re.search(r'^!define VERSION "(.+)"', text, re.M)[1]
if got != version:
    sys.exit(f"The setup is version {got}, not {version}.")

env = {**os.environ, "OPENSHIP_SETUP": str(plain), "OPENSHIP_SIZE": str(kb), "OPENSHIP_VERSION": version}
# From its own folder, so that installer/.cargo/config.toml counts.
subprocess.run(["cargo", "build", "--release", "--locked", *(["--target", *target] if target else [])], cwd=top / "installer", env=env, check=True)
shutil.copyfile(top.joinpath("installer/target", *target, "release/openship-setup.exe"), result)
print(f"{result.name}: {result.stat().st_size / 1e6:.1f} MB, {(result.stat().st_size - plain.stat().st_size) / 1e6:.1f} MB more than the plain setup. It writes {kb / 1024:.0f} MB.")
