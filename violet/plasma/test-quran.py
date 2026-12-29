"""Run after installing. Online tests decode to a silent GStreamer sink only."""
import json
import os
from pathlib import Path
import sys
import time
from unittest.mock import patch

sys.path.insert(0,str(Path(__file__).parent/'quran/contents/code'))
import recitation as player
from recitation import Gst, GLib
from passages import Search

data = Path(os.environ.get('XDG_DATA_HOME',Path.home()/'.local/share'))
book = json.loads((data/'plasma/plasmoids/org.violet.quran/contents/code/book.json').read_text())
search = Search(book)
assert book['chapters'][8][1]==1235
assert len(book['verses'])==6236 and book['verses'][-1][:2]==[114,6]
for text,ref in [('9:1','9:1'),('٢:٢٥٥','2:255'),('straight paht','1:6'),
                 ('entirly merciful','1:1'),('براءة من الله','9:1'),
                 ('الحمد لله رب العالمين','1:2'),('At Tawbah','9:1')]:
    assert search.find(text)[0]['ref']==ref, text
for bad in ['9:130','0:1','115:1','2:0','   ']:
    assert not search.find(bad)
Gst.init(None)
sink=Gst.ElementFactory.make('fakesink')
assert sink is not None
sink.set_property('sync',True)
p=player.Player(book,sink)
events=[]
def wait(until):
    deadline=time.monotonic()+20
    while not until():
        GLib.MainContext.default().iteration(False)
        assert time.monotonic()<deadline, (p.status,p.index)
        time.sleep(.002)

with patch.object(player,'send',side_effect=lambda **event:events.append(event)):
    p.command('init','[1235,2,0,50,false]')
    assert p.pipe is None and events[-2]['row'][:2]==[9,1]
    p.command('step','-1')
    assert events[-2]['row'][:2]==[8,75]
    p.command('step','1')
    assert events[-2]['row'][:2]==[9,1]
    print('All text, search, chapter and verse checks passed')
    if '--stream' in sys.argv:
        try:
            p.command('toggle','')
            wait(lambda:p.status=='Playing')
            wait(lambda:p.pipe.query_position(Gst.Format.TIME)[1]>200*Gst.MSECOND)
            p.command('toggle','')
            assert p.status=='Paused'
            p.command('toggle','')
            wait(lambda:p.status=='Playing')
            wait(lambda:p.index==1236)
            assert book['verses'][p.index][:2]==[9,2]
            wait(lambda:p.status=='Playing')
            p.command('stop','')
            sink.set_property('sync',False)
            p.command('mode','1')
            p.command('select','0')
            for n in range(len(player.RECITERS)):
                p.command('reciter',str(n))
                p.command('toggle','')
                wait(lambda:p.status=='Playing')
                pipe=p.pipe
                wait(lambda:p.pipe is not pipe)
                assert p.index==0
                p.command('mode','2')
                wait(lambda:p.pipe is None)
                assert p.status=='Stopped'
                p.command('mode','1')
            p.command('mode','0')
            p.command('select','6235')
            p.command('toggle','')
            wait(lambda:p.pipe is None)
            assert p.status=='Stopped' and p.index==6235
            print('Silent streams, pause/resume, automatic advance, repeat, single verse and end passed')
        finally:
            p.stop()

    import downloads
    import tempfile
    import threading
    with tempfile.TemporaryDirectory() as folder, patch.object(downloads,'ROOT',Path(folder)):
        p.command('init','[1235,2,2,50,true]')
        assert player.RECITERS[p.reciter][0].startswith("Abdul Basit")
        p.command('toggle','')
        assert p.pipe is None and p.status=='Not saved'
        cancel=threading.Event()
        cancel.set()
        progress=[]
        with patch.object(downloads,'urlopen',side_effect=AssertionError):
            downloads.download(2,book['verses'][:1],cancel,lambda *args:progress.append(args))
        assert progress==[(0,'Cancelled')]
        if '--stream' in sys.argv:
            # Download a short three-verse chapter. Verify resuming needs no connection.
            p.command('select',str(book['chapters'][107][1]))
            p.command('download','chapter')
            wait(lambda:p.cancel is None)
            assert events[-1]['download']['message']=='Saved', events[-1]
            assert len(list(Path(folder).rglob('*.mp3')))==3
            with patch.object(downloads,'urlopen',side_effect=AssertionError):
                p.command('download','chapter')
                wait(lambda:p.cancel is None)
                assert events[-1]['download']['message']=='Saved'
                sink.set_property('sync',True)
                p.command('toggle','')
                wait(lambda:p.status=='Playing')
                assert p.pipe.get_property('current-uri').startswith('file:')
                p.command('stop','')
                p.command('reciter','0')
                p.command('toggle','')
                assert p.status=='Not saved'
            print("Local chapter, resume, offline playback and separate reciters passed")
