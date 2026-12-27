"""Build a standalone bmp-data/2 archive from an editable data directory."""
import argparse
import json
from pathlib import Path
import re
import subprocess
import zipfile


def portrait_assets(source):
    """Import the optional numbered manager series from a folder or ZIP."""
    from io import BytesIO
    from PIL import Image
    if source.is_dir():
        items = {p.name: p.read_bytes() for p in source.glob("*.png")}
    else:
        with zipfile.ZipFile(source) as archive:
            items = {p: archive.read(p) for p in archive.namelist() if p.endswith(".png")}
    result = {}
    for path, data in sorted(items.items()):
        match = re.fullmatch(r"(\d\d)-.+[.]png", Path(path).name)
        if not match:
            continue
        slot = int(match[1])
        if slot != len(result) + 5 or slot > 30:
            raise ValueError(f"Expected contiguous portrait slots 05–30, got {path}")
        with Image.open(BytesIO(data)) as original:
            if original.width != original.height:
                raise ValueError(f"Expected square portrait: {path}")
            img = original.convert("RGB")
            img.thumbnail((621, 621), Image.Resampling.LANCZOS)
            encoded = BytesIO()
            img.save(encoded, "WEBP", quality=92, method=6)
            result[f"managers/{slot:02}.webp"] = encoded.getvalue()
    if not result:
        raise ValueError("No numbered portraits starting with 05- found")
    return result


def build(source, art, output, name, portraits=None):
    package_id = "mod2026" if output.stem == "bundesliga-26-27" else output.stem
    if output.suffix != ".bmpdata" or not re.fullmatch("[a-z0-9-]{1,40}", package_id):
        raise ValueError("Expected <id>.bmpdata")
    if not name.strip() or len(name) > 64:
        raise ValueError("Expected a display name of 1 to 64 characters")

    def read(key):
        return json.loads((source / (key + ".json")).read_text(encoding="utf-8-sig"))

    profile = read("competitions")
    clubs = read("clubs")
    if profile["formatVersion"] == 2:
        # Membership follows the slot ranges. Never move a club independently
        # of its squad, badge, stadium or kit.
        for club in clubs:
            club.pop("league", None)
    year = profile["startYear"]
    old_key = f"table_{year-1}_{year % 100:02d}"
    for club in clubs:
        if old_key in club:
            if "previousTable" in club:
                raise ValueError("Conflicting previous tables")
            club["previousTable"] = club.pop(old_key)
    datasets = dict(competitions=profile, clubs=clubs, squads=read("squads"),
                    foreign=read("foreign"), kits=read("kits"), coefficients=read("coefficients"))
    stadiums = art / "Stadien.zip"
    manifest = dict(format="bmp-data", version=2, dataFormatVersion="1.0", minBmpVersion="2.0.0", id=package_id, name=name, source="dataset",
                    crests="Wappen.zip", stadiums=stadiums.name if stadiums.is_file() else None,
                    presentation="presentation/pre-match.json")
    manifest["enabled"] = True
    manifest.update({key: key + ".json" for key in datasets})
    entries = {"manifest.json": manifest, manifest["presentation"]: read("pre-match")}
    if portraits:
        extra = portrait_assets(portraits)
        manifest["managerPortraits"] = list(extra)
        entries.update(extra)
    entries.update({manifest[key]: value for key, value in datasets.items()})
    for key in ["crests", "stadiums"]:
        if manifest[key]:
            entries[manifest[key]] = (art / manifest[key]).read_bytes()
    style = entries[manifest["presentation"]]
    if style["version"] == 2:
        for trophy in ("league", "cup", "champions", "conference", "europa"):
            path = f"presentation/trophies/{trophy}.webp"
            entries[path] = (art / path).read_bytes()
    elif style["version"] == 1:
        entries["presentation/trophies.webp"] = (art / "interface/trophies.webp").read_bytes()
    else:
        raise ValueError("Invalid presentation version")
    if style.get("flagSvg") is not None:
        if style["flagSvg"] != "presentation/flag.svg":
            raise ValueError("Expected presentation/flag.svg")
        entries["presentation/flag.svg"] = (art / "presentation/flag.svg").read_bytes()
        for license_file in (art / "presentation").glob("LICENSE*.txt"):
            entries["presentation/" + license_file.name] = license_file.read_bytes()
    output.parent.mkdir(parents=True, exist_ok=True)
    with zipfile.ZipFile(output, "x") as archive:
        for path, data in entries.items():
            raw = data if isinstance(data, bytes) else json.dumps(
                data, ensure_ascii=False, indent=2, allow_nan=False).encode("utf-8")
            archive.writestr(zipfile.ZipInfo(path), raw, compress_type=zipfile.ZIP_DEFLATED)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("source", type=Path)
    parser.add_argument("art", type=Path)
    parser.add_argument("output", type=Path)
    parser.add_argument("--name", required=True)
    parser.add_argument("--portraits", type=Path, help="ZIP or folder with 05-*.png through 30-*.png")
    parser.add_argument("--check", type=Path, help="Game executable beside data/packages")
    args = parser.parse_args()
    if args.check and args.output.resolve().parent != args.check.resolve().parent / "data/packages":
        parser.error("--check requires output in the game's data/packages directory")
    build(args.source, args.art, args.output, args.name, args.portraits)
    if args.check:
        result = subprocess.run([args.check.resolve(), "poc-check", args.output.stem],
                                capture_output=True)
        if result.returncode:
            parser.error(result.stderr.decode("utf8", errors="replace") or "Package validation failed")
