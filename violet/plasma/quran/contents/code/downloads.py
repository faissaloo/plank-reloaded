# SPDX-License-Identifier: GPL-3.0-or-later
"""Local EveryAyah recordings. Never expose a partial MP3 to the player."""
import http.client
import os
from pathlib import Path
import tempfile
from urllib.request import urlopen

import mutagen
from mutagen.mp3 import MP3

RECITERS = [('Mishary Rashid Alafasy','Alafasy_128kbps'),
            ('Mahmoud Khalil Al-Husary','Husary_128kbps'),
            ('Abdul Basit Abdus Samad','Abdul_Basit_Murattal_192kbps')]
ROOT = Path(os.environ.get('XDG_DATA_HOME',Path.home()/'.local/share'))/'violet-quran/audio'


def key(reciter,row):
    return f'{RECITERS[reciter][1]}/{row[0]:03d}{row[1]:03d}.mp3'


def url(reciter,row):
    return 'https://everyayah.com/data/'+key(reciter,row)


def local(reciter,row):
    return ROOT/key(reciter,row)


def save(reciter,row,cancel):
    path = local(reciter,row)
    if path.is_file():
        return
    path.parent.mkdir(parents=True,exist_ok=True)
    with tempfile.TemporaryDirectory(dir=path.parent) as tmp:
        file = Path(tmp)/path.name
        with urlopen(url(reciter,row),timeout=15) as response, file.open('wb') as out:
            if response.status!=200:
                raise OSError('Request failed')
            while chunk:=response.read(65536):
                if cancel.is_set():
                    return
                out.write(chunk)
            if out.tell()!=int(response.headers.get('Content-Length',out.tell())):
                raise OSError('Incomplete audio')
        if MP3(file).info.length<=0:
            raise OSError('Invalid audio')
        if not cancel.is_set():
            file.replace(path)


def download(reciter,rows,cancel,notify):
    done = 0
    try:
        for row in rows:
            if cancel.is_set():
                break
            save(reciter,row,cancel)
            if cancel.is_set():
                break
            done+=1
            if done%5==0 or len(rows)<10:
                notify(done,'')
        notify(done,'Cancelled' if cancel.is_set() else 'Saved')
    except (OSError,ValueError,http.client.HTTPException,mutagen.MutagenError):
        notify(done,'Download failed · retry')
