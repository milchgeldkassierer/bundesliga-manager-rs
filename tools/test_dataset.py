"""Exercise the portable loader in a temporary game directory, without modifying saves."""
import argparse
import json
from pathlib import Path
import shutil
import subprocess
import tempfile
import zipfile


def variant(source, target, change):
    with zipfile.ZipFile(source) as archive:
        files = {path: archive.read(path) for path in archive.namelist()}
    docs = {key: json.loads(data) for key, data in files.items() if key.endswith(".json")}
    manifest = docs["manifest.json"]
    manifest.update(id=target.stem, name="Test Campionato", stadiums=None)
    files.pop("Stadien.zip", None)
    profile = docs["competitions.json"]
    profile.update(country="IT", association="ITA")
    profile["leagues"][0].pop("victory", None)
    profile["nationalCup"].pop("victory", None)
    for league, suffix in zip(profile["leagues"], "ABC"):
        league.update(name="Serie " + suffix, shortName="SERIE " + suffix, icon="SERIE " + suffix)
    profile["nationalCup"].update(name="Coppa Italia", shortName="COPPA", icon="COPPA\nITALIA")
    # Swap the associations in the fixture, preserving the identities by index.
    countries = docs["coefficients.json"]
    countries[0].update(code="ITA", name="ITALIA")
    next(c for c in countries[1:] if c["code"] == "ITA").update(code="GER", name="GERMANIA")
    for team in docs["foreign.json"]:
        if team["country"] == "ITA":
            team["country"] = "GER"
    docs["kits.json"][0]["home"]["shirt"] = "012345"
    change(docs)
    with zipfile.ZipFile(target, "x", zipfile.ZIP_DEFLATED) as archive:
        for path, data in files.items():
            archive.writestr(path, json.dumps(docs[path]) if path in docs else data)


def test(game, source):
    with tempfile.TemporaryDirectory() as tmp:
        root = Path(tmp)
        exe = root / game.name
        shutil.copyfile(game, exe)
        for lib in game.parent.glob("*.dll"):
            shutil.copyfile(lib, root / lib.name)
        shutil.copytree(game.parent / "assets/General", root / "assets/General")
        shutil.copytree(game.parent / "assets/HD", root / "assets/HD")
        packs = root / "data/packages"
        packs.mkdir(parents=True)
        for field, change in [
            ("ok", lambda d: None),
            ("legacy", lambda d: [d["manifest.json"].pop(k, None) for k in ("dataFormatVersion", "minBmpVersion")]),
            ("minBmpVersion", lambda d: d["manifest.json"].update(minBmpVersion="99.0.0")),
            ("minBmpVersion", lambda d: d["manifest.json"].update(minBmpVersion="2.0")),
            ("dataFormatVersion", lambda d: d["manifest.json"].update(dataFormatVersion="1.99")),
            ("dataFormatVersion", lambda d: d["manifest.json"].update(dataFormatVersion=1.0)),
            ("kits.json", lambda d: d["kits.json"][1]["away"].update(shorts="XX")),
            ("coefficients.json", lambda d: d["coefficients.json"][1].update(code="ITA")),
            ("foreign.json", lambda d: d["foreign.json"][0].update(country="XYZ")),
            ("competitions.json", lambda d: d["competitions.json"]["leagues"][0].update(teamCount=19)),
            ("squad", lambda d: d["squads.json"][2].update(slot=17)),
            ("startYear", lambda d: d["competitions.json"].update(startYear=2027)),
        ]:
            target = packs / "fixture.bmpdata"
            variant(source, target, change)
            run = subprocess.run([exe, "poc-check", target.stem], capture_output=True, timeout=60)
            if field in ("ok","legacy"):
                assert run.returncode == 0, run.stderr
                result = json.loads(run.stdout)
                assert result["association"] == "ITALIA" and result["shirt0"] == [1, 35, 69], result
                assert result["leagues"] == ["Serie A", "Serie B", "Serie C"], result
                assert result["cup"] == "Coppa Italia" and not result["stadiums"], result
            else:
                assert run.returncode and field.encode() in run.stderr, (field, run.stderr)
            assert not (root / "saves").exists()
            target.unlink()
            print("passed", field)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("exe", type=Path)
    parser.add_argument("source", type=Path)
    args = parser.parse_args()
    test(args.exe.resolve(), args.source)
