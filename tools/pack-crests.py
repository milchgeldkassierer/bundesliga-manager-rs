"""Build the optional HD/Wappen.zip from local NNN_name.svg or NNN.png files."""
import argparse
import json
from pathlib import Path
import zipfile


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("directory", type=Path)
    args = parser.parse_args()
    root = Path(__file__).resolve().parents[1]
    docs = root / "docs/mod2026/data"
    clubs = {
        club["slot"]: club["name"]
        for file in ("clubs", "foreign")
        for club in json.loads((docs / (file + ".json")).read_text(encoding="utf8"))
    }
    manifest = args.directory / "manifest.json"
    sources = {}
    if manifest.exists():
        for entry in json.loads(manifest.read_text(encoding="utf-8-sig")):
            sources[int(entry["id"])] = entry

    files = {}
    rows = []
    used = set()
    for path in sorted(args.directory.iterdir()):
        if path.suffix.lower() not in (".svg", ".png") or not path.is_file():
            continue
        prefix = path.stem.split("_", 1)[0]
        if len(prefix) != 3 or not prefix.isdigit():
            parser.error(f"Expected a three-digit club ID in {path.name}")
        slot = int(prefix)
        if slot not in clubs or slot in used:
            parser.error(f"Unknown or duplicate club ID in {path.name}")
        used.add(slot)
        meta = sources.get(slot, {})
        if meta and meta["name"] != clubs[slot]:
            parser.error(f"Unexpected club at slot {slot}")
        if path.stat().st_size > 2 << 20:
            parser.error(f"File too large: {path.name}")
        name = f"clubs/{slot:03}{path.suffix.lower()}"
        files[name] = path.read_bytes()
        rows.append(dict(id=slot, name=clubs[slot], file=name, source=meta.get("sourceUrl")))
    if not rows or sum(map(len, files.values())) > 32 << 20:
        parser.error("Expected between 1 and 200 crests totalling at most 32 MiB")
    info = dict(format="bmp-crests", version=1, clubs=rows)
    files["info.json"] = json.dumps(info, ensure_ascii=False, indent=2).encode()
    output = root / "HD/Wappen.zip"
    with zipfile.ZipFile(output, "w") as archive:
        for name, data in files.items():
            archive.writestr(zipfile.ZipInfo(name), data, zipfile.ZIP_DEFLATED, 9)
    print(f"{output} ({len(rows)} clubs)")


if __name__ == "__main__":
    main()
