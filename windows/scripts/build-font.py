"""Builds src/assets/ng-sans.woff2: the interface's typeface on every platform, Mona Sans (SIL OFL 1.1) with its
weight (200-900) and width (75-125) axes. "Mona" is a reserved font name and a compressed copy is a modified
version, so the family is renamed NG Sans. Its tabular figures keep the plain zero: theirs is slashed, which reads
as code in a clock or a channel number.

    python -m pip install fonttools brotli
    python scripts/build-font.py <MonaSans[wdth,wght].ttf>

From https://github.com/google/fonts/tree/main/ofl/monasans.
"""

import sys
from pathlib import Path

from fontTools.ttLib import TTFont


def main(src: Path, out: Path):
    font = TTFont(src)
    names = font['name']
    for record in list(names.names):
        if record.nameID in (1, 3, 4, 6, 16):
            names.setName('NGSans' if record.nameID == 6 else 'NG Sans', record.nameID, record.platformID, record.platEncID, record.langID)
    gsub = font['GSUB'].table
    tabular = {i for f in gsub.FeatureList.FeatureRecord if f.FeatureTag == 'tnum' for i in f.Feature.LookupListIndex}
    for index in tabular:
        for subtable in gsub.LookupList.Lookup[index].SubTable:
            getattr(subtable, 'ExtSubTable', subtable).mapping.pop('zero', None)
    font.flavor = 'woff2'
    font.save(out)
    print(f'{out}: {len(font.getBestCmap())} characters, {out.stat().st_size // 1024} KB')


if __name__ == '__main__':
    main(Path(sys.argv[1]), Path(__file__).resolve().parent.parent / 'src' / 'assets' / 'ng-sans.woff2')
