"""Build a new portable HD-only directory without accessing a DOS installation."""
from pathlib import Path
import argparse, shutil, subprocess
from build_dataset import build

ROOT = Path(__file__).resolve().parents[1]
parser = argparse.ArgumentParser()
parser.add_argument("exe", type=Path)
parser.add_argument("output", type=Path)
parser.add_argument("portraits", type=Path, nargs="?")
parser.add_argument("sdl", type=Path)
parser.add_argument("--editor", type=Path, default=ROOT/"tools/editor/target/release/BMP2026Eddi.exe")
args = parser.parse_args()
for binary in (args.exe, args.exe.with_name("bmh.exe"), args.editor):
    if not binary.is_file():
        parser.error(f"Build missing executable first: {binary}")
out = args.output.resolve()
out.mkdir(parents=True, exist_ok=False)
hd = out / "assets/HD"
general = out / "assets/General"
general.mkdir(parents=True)
for path in (ROOT / "crates/bmp/hd-files.txt").read_text().splitlines():
    if path == "interface/trophies.webp":
        continue
    (hd/path).parent.mkdir(parents=True, exist_ok=True)
    shutil.copyfile(ROOT/"HD"/path, hd/path)
shutil.copytree(ROOT/"HD/sound", general/"sound")
(out/"data/texts").mkdir(parents=True)
for lang in ["en","it"]:
    shutil.copyfile(ROOT/f"translations/{lang}.po",out/f"data/texts/{lang}.po")
(out/"data/packages").mkdir()
packs = out/"data/packages"
for stem in ["bundesliga-26-27","england-2026","frankreich-2026","italien-2026","spanien-2026"]:
    shutil.copyfile(ROOT/f"data/packages/{stem}.bmpdata",packs/f"{stem}.bmpdata")
if args.portraits:
    build(ROOT/"docs/mod2026/data",ROOT/"HD",packs/"bundesliga-26-27.bmpdata","Bundesliga 26-27",args.portraits)
shutil.copyfile(args.exe,out/"bmp.exe")
shutil.copyfile(args.exe.with_name("bmh.exe"),out/"bmh.exe")
shutil.copyfile(args.editor,out/"BMP2026Eddi.exe")
(out/"docs/editor").mkdir(parents=True)
for name in ["README.md","interface.md","HANDBUCH.md"]:
    shutil.copyfile(ROOT/"tools/editor"/name,out/"docs/editor"/name)
shutil.copyfile(args.sdl/"SDL2.dll",out/"SDL2.dll")
shutil.copyfile(args.sdl/"SDL2-LICENSE.txt",out/"SDL2-LICENSE.txt")
shutil.copytree(ROOT/"windows-x64/Lizenzen",out/"Lizenzen")
shutil.copyfile(ROOT/"docs/START-2.0.txt",out/"Start.txt")
shutil.copytree(ROOT/"docs/qa",out/"docs/qa")
for name in ["CHANGES-2.0.md","BUILD-2.0.md"]:
    shutil.copyfile(ROOT/"docs"/name,out/"docs"/name)
for rel in ["tools/regression/ERGEBNIS.md", "tools/regression/README.md",
            "docs/mod2026/data/README.md", "docs/i18n/textbreiten-poc2.tsv"]:
    (out/rel).parent.mkdir(parents=True, exist_ok=True)
    shutil.copyfile(ROOT/rel, out/rel)
for name in ["CHANGELOG.md","LICENSE","interface.md","HD.md","DATAFORMAT.md","Stadien.md","Stadionformat.md","Wappen.md"]:
    shutil.copyfile(ROOT/name,out/name)
shutil.copyfile(ROOT/"tools/Classic verwalten.cmd",out/"Classic verwalten.cmd")
for doc in [out/"CHANGELOG.md",out/"docs/CHANGES-2.0.md",out/"docs/editor/HANDBUCH.md"]:
    text = doc.read_text("utf8").replace("../tools/editor/", "editor/").replace("tools/editor/HANDBUCH.md", "docs/editor/HANDBUCH.md")
    text = text.replace("../../docs/", "../")
    doc.write_text(text, "utf8")
subprocess.run([out/"bmp.exe","poc-assets","hd-index"],check=True)
subprocess.run([out/"bmp.exe","poc-scenes"],check=True)
for package in packs.glob("*.bmpdata"):
    subprocess.run([out/"bmp.exe","poc-check",package.stem],check=True)
