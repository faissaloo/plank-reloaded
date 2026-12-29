# Violet World Clock

This Plasma 5.27 applet uses the KDE time engine, Qt Quick Controls 2 and the Plasma digital clock's time zone model. Install into your account from this directory.

```sh
kpackagetool5 -t Plasma/Applet -i worldclock
python3 city-index.py
python3 zone-index.py
plasmawindowed org.violet.worldclock
```

The optional indexing step uses the host's libgweather-4-common Locations.xml. Repeat after upgrading the package or the applet. Without that index the time zone picker still works. Add **Violet World Clock** from the Plasma widget browser. Windowed mode uses a separate configuration.

The seven starting cities are London, Dubai, Jakarta, Kuala Lumpur, Algiers, Montreal and Melbourne. Use **Gear → Edit cities → Add city** to search cities or **Custom** to pair any name with an available time zone. **Gear → Edit cities** lets you reorder, remove or reset cities. Keep at least one. Each instance saves its own list. London remains the reference for offsets and day labels even if its row is removed. The system time zone database handles seasonal changes.

## Reading the dial

The 24-hour scale places noon at the top. The gold pointer follows the featured city and white dots mark the others. The gold half runs from 06 to 18 and the violet half from 18 to 06. These are clock hours, independent of seasonal sunrise times. Select a smaller clock to feature it. Known coordinates get a location marker. Custom names without coordinates use the zone offset to orient the globe without placing a marker.

The dotted globe uses [Natural Earth land polygons at 1:110m](https://www.naturalearthdata.com/downloads/110m-physical-vectors/110m-land/). Regenerate the samples from this directory with `python3 map-points.py /path/to/ne_110m_land.geojson` and Pillow. The finished clock works offline.

## Prayer times

Select a city and click the Azan countdown below the dial. The gear on either the clock or the Azan page opens settings. Choose the madhhab, angle method, optional desktop alerts, schedule detail, Hijri adjustment or coordinates. Prayer times follow the city clocks’ 24-hour format and include seconds. Zahiri and MWL are the defaults. See [calculation behaviour and source credits](worldclock/AZAN.md). Run `python3 zone-index.py` after time zone database updates. The generated index covers the previous two years, the current year and eleven subsequent years. Run `node test-prayer.cjs` and `node test-clock.cjs` for the regression checks.

## Violet Stereo

Plasma 5.27 desktop player with a local GStreamer service, an MPRIS interface and a Qt 5 D-Bus bridge. Build with g++, qtbase5-dev, qtbase5-dev-tools and qtdeclarative5-dev. Runtime dependencies on Ubuntu include python3-gi, python3-dbus, python3-mutagen, gir1.2-gstreamer-1.0, gstreamer1.0-plugins-base, gstreamer1.0-plugins-good, gstreamer1.0-libav and qml-module-qtquick-dialogs.

Run `./install-music.sh` from this directory and place **Violet Stereo** on the desktop. The widget activates one session service on demand. Playback starts stopped, shuffle is initially on and the library defaults to the XDG Music folder. Preferences live in `$XDG_CONFIG_HOME/violet-stereo.json` (normally under ~/.config). The queue lasts for the session. The installer leaves other players and startup entries alone.

* Open the gear for Classic, Compact or Album view. Toggle album art, the spectrum, single-line rows and remaining time independently. Artwork comes from local cover files or embedded pictures. The player caches embedded pictures under the XDG cache directory.
* Choose a music folder in settings or restore the XDG default. ↻ rescans all subfolders. **Check duplicates** uses ffmpeg and python3-numpy to compare decoded recordings with matching artist, album, title and duration. It prefers FLAC over WAV and saves the index in the configuration directory as `violet-stereo-duplicates.json`. **Show all copies** reveals hidden tracks. No music files are modified.
* Search by artist, album, title or path. Faint text previews the next completion. Tab cycles through matching titles, artists and albums. Shift+Tab goes back. Enter plays the exact title or first result. Click a row to play, or + to enqueue. Find centres the current track.
* Click the counter to toggle elapsed and remaining time. Drag the seek bar to jump. The loop button beside Next marks a start, sets an end and then clears the loop on the third click.
* The speaker icon toggles mute. The balance icon centres the stereo image. Crossing arrows shuffle without replacement. The repeat icon cycles through off, all and one.
* EQ has ten adjustable bands, a bypass and five presets. The spectrum uses the audio stream.
* KDE media controls operate the player through MPRIS. The audio service runs outside Plasma so a shell reload keeps playback intact.

Run `dbus-run-session -- /usr/bin/python3 -B test-stereo.py` for a silent test using temporary WAV files, isolated configuration and a fake audio sink.

## Violet Audio

Run `./install-audio.sh` and place **Violet Audio** on the desktop. It uses the Qt 5 build tools listed above, PipeWire with pactl, BlueZ, python3-dbus, python3-gi and a systemd user session. The installer picks up the active Bluetooth headphones and a local speaker if available. Settings live in the XDG configuration directory as `violet-audio.json`.

Use the gear to select the default output and input, preferred paired Bluetooth device, wired headphone port and fallback output. Wired detection defaults to headphone and headset ports. Select a specific output for an unrecognised USB headset or turn detection off. **Speakers** switches to the fallback while leaving Bluetooth connected. **Disconnect** releases the headphones. **Headphones** reconnects as needed. Automatic return to Bluetooth can be turned off.

The default policy keeps a separate fallback at 0% while headphones are active and zeros the output when switching away. You can also pause MPRIS players on the switch or keep system volume. The service remains active while the widget is closed. On a shared headphone and speaker sink, the service responds after PipeWire reports the port change, so a brief sound is possible. Applications pinned to specific devices may ignore the default.

Run `/usr/bin/python3 -B test-audio.py` for isolated policy checks. To stop the guard, run `systemctl --user disable --now violet-audio.service`.

## Violet Monitor

Run `./install-monitor.sh` and add **Violet Monitor** from the Plasma 5 widget browser. Use the same Qt 5 build tools as Stereo. Runtime requirements are Linux, Python 3 and Plasma Quick Controls. Install python3-dbus for NetworkManager VPN detection, iputils-ping for optional gateway timing and plasma-systemmonitor for **Tasks ↗**. The sampler runs as the desktop user while the widget is open.

The top graph shows system CPU load, RAM use excluding available memory and GPU load where supported. On Intel systems with RC6 counters, **GPU awake** measures time outside RC6 sleep. The small bars show logical CPU loads. **Top CPU** counts 100% per logical CPU. **Top RAM** sorts by resident memory, which can include shared pages. Missing readings show a dash. The first rate reading needs two samples.

The lower graph shows receive and transmit rates on a shared automatic scale. The gear changes the interface, rate units and sample interval. Automatic selection prioritises the lowest-metric IPv4 default route. Both graphs retain 60 samples. **Network** shows interface counter totals, gateway, NetworkManager VPN status and IPv4 neighbours already in the ARP cache. Tunnel interface names provide an additional hint. This is a passive view, so it can miss devices and VPNs. Gateway ping is off by default and uses the selected IPv4 gateway when enabled.

Run `/usr/bin/python3 -B test-monitor.py` to check route selection, loss of an adapter, rate calculations and GPU sleep accounting.

## Violet Qur’an

Run `./install-quran.sh` from this directory, then add **Violet Qur’an** from the Plasma 5 widget browser. Use the Qt 5 build tools listed under Stereo, curl, Python 3.11 or later with SQLite, python3-gi, python3-mutagen, gir1.2-gstreamer-1.0 and the GStreamer base, good and libav plugins. The installer downloads the text and font before copying the package. Run it again to refresh the edition.

The first launch opens At-Tawbah 9:1 in reading mode. The widget remembers the last verse without starting audio. Use the top arrows or chapter list to change chapters. Type a verse number and press Enter to jump. Escape cancels the edit. The number after the slash is the chapter limit. The bottom controls move between verses, play, pause, stop and seek. The reader measures the complete verse and, when enabled, its English translation together. Both shrink to fit. Use **↗** for a larger reading window. Settings control the reciter, volume, continuous playback, verse repeat, single-verse playback, maximum Arabic size and English translation.

**Search** accepts an Arabic or English passage, a chapter name or a reference such as `2:255`. It ignores vowel marks, letter case and punctuation, allows small spelling errors, and can match phrases spanning adjacent verses in a chapter. It lists up to 60 results. Use the arrow keys and Enter or click a result. Selection changes the audio only if playback is active. Text lookup stays local.

### Text and recitation

The installer checks all 6,236 chapter and verse pairs against the [QuranEnc data](https://quranenc.com/en/home/api/). The Arabic uses the King Fahd Glorious Quran Printing Complex Hafs v20 text and matching font. The [English translation](https://quranenc.com/en/browse/english_saheeh/9) is issued by Noor International Center, edition key `english_saheeh`. Settings show the installed version. The reader hides numeric footnote references and the redundant leading verse number. Bracketed translation words remain visible. Text and font files are fetched for local use and remain subject to the source terms.

The default reciter is Abdul Basit Abdus Samad (Murattal). Mishary Rashid Alafasy and Mahmoud Khalil Al-Husary are also available. In settings, **Save chapter** downloads the current chapter for the selected reciter. **Save all chapters** asks for confirmation before downloading the full recitation, which can take several GB. Cancelling keeps completed verses. Start the same download again to skip saved verses.

The widget stores validated MP3s under `$XDG_DATA_HOME/violet-quran/audio` (normally `~/.local/share/violet-quran/audio`), separate from the widget code. Playback uses local files first and streams missing verses from [EveryAyah](https://everyayah.com/data/). **Offline only** stops any current stream and prevents playback from fetching missing audio. Explicit downloads still work. The repository contains no recordings. Each applet has its own playback process that exits when the widget closes.

After installation, run `/usr/bin/python3 -B test-quran.py` for offline checks. Add `--stream` to exercise all three reciters, automatic advance, pause, repeat, the final verse and offline playback with a silent test sink. The download check uses a temporary directory.

## Violet Codex

Run `./install-codex.sh` with the Qt 5 build tools listed under Stereo, then add **Violet Codex** in Plasma 5. It uses Python 3 with SQLite on Linux. The gear controls the refresh interval and whether names appear.

The widget shows each local thread whose latest turn is in progress and whose writer still holds its file lock. Each row includes a short ID and the elapsed turn time. Amber indicates three minutes without a recorded item update. A long command or a request for input can both produce a quiet interval.

Click a row to open that thread in KDE’s default terminal. The default command is `codex resume` and the widget supplies the saved working directory with `--cd`. If the directory is missing, it uses your home directory. In settings, enter a custom command such as `codex --profile work resume` and press Save. Custom commands start in the saved directory. The full thread ID is always appended as a separate argument. Quote arguments containing spaces. Shell pipelines and redirections are not evaluated.

Enable **Show idle and closed threads** for local history. Idle threads still have a writer but no active turn. Closed threads have no live writer. Inactive rows show time since the last update and appear below active rows, newest first. Use **Show more threads** for older entries. Archived threads stay hidden.

The reader uses Linux `/proc/locks` and the Codex CLI 0.180 local formats under `CODEX_HOME` (default `~/.codex`). It opens `state_5.sqlite` and `thread_history_1.sqlite` read-only and queries metadata only. Remote sessions and versions using other storage formats may be unavailable.
