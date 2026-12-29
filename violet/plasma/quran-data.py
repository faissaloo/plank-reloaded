#!/usr/bin/python3
# SPDX-License-Identifier: GPL-3.0-or-later
"""Fetch the publisher's unmodified text, translation, notes and matching font."""
import csv
import io
import json
from pathlib import Path
import sqlite3
import sys
import subprocess
import zipfile


def fetch(path):
    return subprocess.check_output(["curl", "-fsSL", "--max-time", "45", "--retry", "2",
                                    "https://quranenc.com/"+path])


def prepare(folder):
    folder.mkdir(parents=True, exist_ok=True)
    meta = json.loads(fetch('api/v1/translations/list/en'))['translations']
    edition = next(t for t in meta if t['key']=='english_saheeh')
    names = json.loads(fetch('api/v1/translations/sowar_names/en'))
    with zipfile.ZipFile(io.BytesIO(fetch('downloads/assets/Hafs_20.zip'))) as z:
        text = z.read('Quran_text.csv').decode('utf-8-sig')
        font = z.read('Hafs_20.ttf')
    with zipfile.ZipFile(io.BytesIO(fetch('downloads/sqlite/english_saheeh.zip'))) as z:
        db = sqlite3.connect(':memory:')
        db.deserialize(z.read('english_saheeh.sqlite'))
    db.execute('PRAGMA trusted_schema=OFF')
    translations = db.execute('SELECT sura,aya,translation,footnotes FROM translations ORDER BY sura,aya')
    verses, chapters = [], []
    for row, (s,a,en,notes) in zip(csv.DictReader(io.StringIO(text)),translations,strict=True):
        ar = row['uthmani']
        if (int(row['id']),int(row['sura']),int(row['aya'])) != (len(verses)+1,s,a) or not (ar and en):
            raise ValueError('QuranEnc verse mismatch')
        if a == 1:
            chapters.append([names[str(s)],len(verses)])
        if s != len(chapters) or a != len(verses)-chapters[-1][1]+1:
            raise ValueError('Nonsequential verse')
        verses.append([s,a,ar,en,notes or ''])
    if (len(verses),len(chapters)) != (6236,114):
        raise ValueError('Unexpected QuranEnc edition')
    (folder/'Hafs_20.ttf').write_bytes(font)
    (folder/'book.json').write_text(json.dumps(dict(chapters=chapters,verses=verses,
        version=edition['version'],title=edition['title']), ensure_ascii=False), encoding='utf8')
    print(len(chapters),'chapters,',len(verses),'verses,',edition['title'],edition['version'])


if __name__ == '__main__':
    prepare(Path(sys.argv[1]))
