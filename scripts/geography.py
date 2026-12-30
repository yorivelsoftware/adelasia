"""Rebuild offline assets from GeoNames IT.zip, cities15000.zip, localized.tsv
(ISO country code + tab + Italian name) and Natural Earth ne_50m_land.zip
(saved as land.zip). Run from the repository with the input directory as argument.
"""
import json
import math
from pathlib import Path
import struct
import sys
import zipfile

src = Path(sys.argv[1])
assets = Path('src-tauri/assets')
countries = dict(line.split('\t') for line in (Path('scripts/localized.tsv')).read_text().splitlines())
rows = []
for dataset in ['IT','cities15000']:
    with zipfile.ZipFile(src/(dataset+'.zip')) as archive:
        for line in archive.open(dataset+'.txt'):
            fields = line.decode().split('\t')
            name, code = fields[1], fields[8]
            if dataset == 'IT':
                if fields[7] != 'ADM3':
                    continue
                country = fields[11] + ', Italia' if fields[11] else 'Italia'
            elif code == 'IT':
                continue
            else:
                country = countries.get(code, code)
            aliases = [a for a in fields[3].split(',') if a and a != name and a.isalpha() and a.isascii()][:3]
            rows.append((int(fields[14]), [name,country,float(fields[4]),float(fields[5]),aliases]))
with (assets/'cities.jsonl').open('w') as f:
    for _, row in sorted(rows, reverse=True):
        f.write(json.dumps(row,ensure_ascii=False,separators=(',',':'))+'\n')
print(len(rows), 'places')
# Rasterize polygons, preserving holes, as longitude intervals per latitude.
# At runtime the renderer samples the hemisphere through the inverse projection.
width, height = 16384, 8192
scanlines = [[] for _ in range(height)]
with zipfile.ZipFile(src/'land.zip') as archive:
    shp = archive.read('ne_50m_land.shp')
pos = 100
while pos < len(shp):
    size = struct.unpack_from('>i', shp, pos+4)[0]*2
    pos += 8
    parts, total = struct.unpack_from('<ii',shp,pos+36)
    indices = [*struct.unpack_from(f'<{parts}i',shp,pos+44),total]
    coords = [((x+180)*width/360,(90-y)*height/180) for x,y in
              struct.iter_unpack('<dd', shp[pos+44+4*parts:pos+size])]
    for start,end in zip(indices, indices[1:]):
        for (x,y),(xx,yy) in zip(coords[start:end-1],coords[start+1:end]):
            for row in range(math.ceil(min(y,yy)-.5), math.ceil(max(y,yy)-.5)):
                scanlines[row].append(round(x+(row+.5-y)*(xx-x)/(yy-y)))
    pos += size
with (assets/'land.bin').open('wb') as f:
    f.write(struct.pack('<HH',width,height))
    for line in scanlines:
        assert len(line)%2==0
        f.write(struct.pack(f'<{len(line)+1}H',len(line),*sorted(line)))
