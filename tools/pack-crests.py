"""python tools/pack-crests.py ../SVG_Logos"""
from pathlib import Path
import json
import sys
import zipfile

root = Path(__file__).resolve().parents[1]
src = Path(sys.argv[1])
docs = root / 'docs/mod2026/data'
clubs = [club for file in ('clubs', 'foreign')
         for club in json.loads((docs / (file+'.json')).read_text(encoding='utf8'))]
sources = json.loads(next(src.glob('*.json')).read_text(encoding='utf-8-sig'))
sources = {int(row['id']): row for row in sources}
files = {}
rows = []
for slot, club in enumerate(clubs):
    meta = sources[slot]
    if club['slot'] != slot or club['name'] != meta['name']:
        raise ValueError(f'Unexpected club at slot {slot}')
    candidates = [p for p in src.glob(f'{slot:03}_*') if p.suffix in ('.svg', '.png')]
    path, = candidates
    name = f'clubs/{slot:03}{path.suffix}'
    files[name] = path.read_bytes()
    rows.append(dict(id=slot, name=club['name'], file=name, source=meta.get('sourceUrl')))
if len(rows) != 200:
    raise ValueError('Expected 200 clubs')
manifest = dict(format='bmp-crests', version=1, clubs=rows)
files['info.json'] = json.dumps(manifest, ensure_ascii=False, indent=2).encode()
with zipfile.ZipFile(root / 'HD' / 'Wappen.zip', 'w') as archive:
    for name, data in files.items():
        archive.writestr(zipfile.ZipInfo(name), data, zipfile.ZIP_DEFLATED, 9)
