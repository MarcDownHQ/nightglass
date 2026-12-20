import os
import re
import struct
import subprocess
import sys
import xml.etree.ElementTree as ET
import zipfile
from pathlib import Path


def require(condition, message):
    if not condition:
        raise SystemExit(message)


def output(*args):
    return subprocess.check_output(args, text=True)


def check_pages(data, name):
    offset = struct.unpack_from("<Q", data, 32)[0]
    size, count = struct.unpack_from("<HH", data, 54)
    loads = [offset + i * size for i in range(count) if struct.unpack_from("<I", data, offset + i * size)[0] == 1]
    require(loads and all(struct.unpack_from("<Q", data, start + 48)[0] >= 16384 for start in loads), f"Check 16 KB alignment in {name}")


root = Path(__file__).resolve().parents[2]
bundle = sys.argv[1]
tool = ["java", "-cp", os.environ["BUNDLETOOL_CLASSPATH"], "com.android.tools.build.bundletool.BundleToolMain"]
subprocess.run([*tool, "validate", "--bundle", bundle], check=True)
manifest = ET.fromstring(output(*tool, "dump", "manifest", "--bundle", bundle))
android = "{http://schemas.android.com/apk/res/android}"
require(manifest.get("package") == "dev.marcdown.nightglass", "Unexpected package")
features = {item.get(android + "name"): item.get(android + "required", "true") for item in manifest.findall("uses-feature")}
require(features.get("android.software.leanback") == "true", "TV must be required")
require(features.get("android.hardware.touchscreen") == "false", "Touchscreen must be optional")
require(any(c.get(android + "name") == "android.intent.category.LEANBACK_LAUNCHER" for c in manifest.iter("category")), "Missing TV launcher")
require(all(p.get(android + "name") != "android.permission.REQUEST_INSTALL_PACKAGES" for p in manifest), "Unexpected installer permission")
with zipfile.ZipFile(bundle) as archive:
    for abi in ("arm64-v8a", "armeabi-v7a"):
        require(f"base/lib/{abi}/libnightglass_lib.so" in archive.namelist(), f"Missing {abi}")
    for name in archive.namelist():
        if name.startswith("base/lib/arm64-v8a/") and name.endswith(".so"):
            check_pages(archive.read(name), name)
workflow = (root / ".github/workflows/android.yml").read_text()
pin = re.search(r"^  RELEASE_CERT: ([0-9a-f]{64})$", workflow, re.M)[1]
certs = output("keytool", "-J-Duser.language=en", "-printcert", "-jarfile", bundle)
signers = [value.replace(":", "").lower() for value in re.findall(r"SHA256:\s*([0-9A-Fa-f:]+)", certs)]
require(signers == [pin], "Unexpected Play signer")
print("Verified Android TV bundle", manifest.get(android + "versionName"), manifest.get(android + "versionCode"))
