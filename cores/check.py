import re
import subprocess
import sys

path = sys.argv[1]
supported = {"R_ARM_NONE", "R_ARM_ABS32", "R_ARM_GLOB_DAT", "R_ARM_JUMP_SLOT", "R_ARM_RELATIVE", "R_ARM_TLS_DTPMOD32", "R_ARM_TLS_DTPOFF32"}
relocs = subprocess.run(["readelf", "-rW", path], capture_output=True, text=True, check=True).stdout
types = {line.split()[2] for line in relocs.splitlines() if " R_ARM_" in line}
header = subprocess.run(["readelf", "-h", path], capture_output=True, text=True, check=True).stdout
attributes = subprocess.run(["readelf", "-A", path], capture_output=True, text=True, check=True).stdout
errors = []
if types - supported:
    errors.append(f"unsupported relocation types {sorted(types - supported)}")
if "soft-float ABI" not in header or "Tag_ABI_VFP_args" in attributes:
    errors.append("hard-float calling convention, the TV uses soft-float")
symbols = subprocess.run(["readelf", "--dyn-syms", "-W", path], capture_output=True, text=True, check=True).stdout
# The symbols of glibc have a version, and the player gives the gl and egl functions.
undefined = [f[7] for f in map(str.split, symbols.splitlines()) if len(f) > 7 and f[6] == "UND" and f[4] == "GLOBAL" and "@" not in f[7]]
if unknown := [name for name in undefined if not re.match(r"e?gl[A-Z]", name)]:
    errors.append(f"undefined symbols {unknown}")
if "retro_run" not in symbols:
    errors.append("retro_run is not exported")
if errors:
    sys.exit(f"{path}: " + "; ".join(errors))
print(f"{path}: ok, relocations {sorted(types)}")
