# SPDX-License-Identifier: GPL-3.0-or-later
"""A child process owned by one widget. No audio until explicitly requested."""
import json
import os
from pathlib import Path
import sys
import gi

gi.require_version('Gst','1.0')
from gi.repository import GLib, Gst
sys.path.insert(0,str(Path(__file__).resolve().parent))
from passages import Search

RECITERS = [('Mishary Rashid Alafasy','Alafasy_128kbps'),
            ('Mahmoud Khalil Al-Husary','Husary_128kbps'),
            ('Abdul Basit Abdus Samad','Abdul_Basit_Murattal_192kbps')]


def url(reciter, row):
    return f'https://everyayah.com/data/{RECITERS[reciter][1]}/{row[0]:03d}{row[1]:03d}.mp3'


def send(**fields):
    print(json.dumps(fields),flush=True)


class Player:
    def __init__(self, book, sink=None):
        self.book = book
        self.search = Search(book)
        self.sink = sink
        self.index = self.mode = self.reciter = 0
        self.volume = 0.5
        self.status = 'Stopped'
        self.pipe = None

    def state(self):
        def ms(value):
            return max(0,value[1]//Gst.MSECOND) if value[0] else 0
        send(status=self.status, pos=ms(self.pipe.query_position(Gst.Format.TIME)) if self.pipe else 0,
             duration=ms(self.pipe.query_duration(Gst.Format.TIME)) if self.pipe else 0)
        return True

    def select(self, index, play=False):
        if not 0 <= index < len(self.book['verses']):
            return
        self.stop()
        self.index = index
        send(index=index, row=self.book['verses'][index])
        if play:
            self.start()
        else:
            self.state()

    def stop(self):
        if self.pipe:
            bus = self.pipe.get_bus()
            bus.remove_signal_watch()
            bus.disconnect(self.handler)
            self.pipe.set_state(Gst.State.NULL)
            self.pipe = None
        self.status = 'Stopped'

    def start(self):
        if self.pipe is None:
            p = self.pipe = Gst.ElementFactory.make('playbin')
            if self.sink:
                p.set_property('audio-sink',self.sink)
            p.set_property('uri',url(self.reciter,self.book['verses'][self.index]))
            p.set_property('volume',self.volume)
            bus = p.get_bus()
            bus.add_signal_watch()
            self.handler = bus.connect('message',self.message)
        self.status = 'Loading'
        self.pipe.set_state(Gst.State.PLAYING)
        self.state()

    def message(self, bus, msg):
        if msg.type == Gst.MessageType.ERROR:
            self.stop()
            self.status = 'Unavailable · retry'
            self.state()
        elif msg.type == Gst.MessageType.EOS:
            self.stop()
            if self.mode == 1:
                self.start()
            elif self.mode == 0 and self.index+1<len(self.book['verses']):
                self.select(self.index+1,True)
            else:
                self.state()
        elif (msg.type == Gst.MessageType.STATE_CHANGED and msg.src == self.pipe and
              msg.parse_state_changed()[1] == Gst.State.PLAYING and self.status=='Loading'):
            self.status = 'Playing'
            self.state()

    def command(self, action, value):
        playing = self.status in ('Playing','Loading')
        if action == 'init':
            index,self.reciter,self.mode,volume = json.loads(value)
            self.volume = volume/100
            send(chapters=self.book['chapters'], version=self.book['version'], title=self.book['title'],
                 reciters=[r[0] for r in RECITERS], count=len(self.book['verses']))
            self.select(index if 0<=index<len(self.book['verses']) else self.book['chapters'][8][1])
        elif action == 'search':
            send(query=value, results=self.search.find(value))
        elif action == 'select':
            self.select(int(value),playing)
        elif action == 'step':
            self.select(self.index+int(value),playing)
        elif action == 'mode':
            self.mode = int(value)
        elif action == 'reciter':
            self.reciter = int(value)
            self.select(self.index,playing)
        elif action == 'volume':
            self.volume = max(0,min(100,int(value)))/100
            if self.pipe:
                self.pipe.set_property('volume',self.volume)
        elif action == 'stop':
            self.stop()
            self.state()
        elif action == 'toggle':
            if playing:
                self.pipe.set_state(Gst.State.PAUSED)
                self.status = 'Paused'
                self.state()
            else:
                self.start()
        elif action == 'seek' and self.pipe:
            self.pipe.seek_simple(Gst.Format.TIME,Gst.SeekFlags.FLUSH,int(value)*Gst.MSECOND)


if __name__ == '__main__':
    Gst.init(None)
    player = Player(json.loads(Path(__file__).with_name('book.json').read_text()))
    loop = GLib.MainLoop()
    pending = bytearray()
    def receive(fd, condition):
        data = os.read(fd,65536)
        if not data:
            loop.quit()
            return False
        pending.extend(data)
        while b'\n' in pending:
            line,_,rest = pending.partition(b'\n')
            pending[:] = rest
            player.command(*json.loads(line))
        return True
    GLib.io_add_watch(0, GLib.PRIORITY_DEFAULT, GLib.IO_IN|GLib.IO_HUP, receive)
    GLib.timeout_add(300,lambda: player.state() if player.pipe else True)
    loop.run()
    player.stop()
