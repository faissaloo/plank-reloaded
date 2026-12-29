# Violet World Clock

This Plasma 5.27 applet uses the KDE time engine, Qt Quick Controls 2 and the Plasma digital clock's time zone model. Install into your account from this directory.

```sh
kpackagetool5 -t Plasma/Applet -i worldclock
python3 city-index.py
plasmawindowed org.violet.worldclock
```

The optional indexing step uses the host's libgweather-4-common Locations.xml. Repeat after upgrading the package or the applet. Without that index the time zone picker still works. Add **Violet World Clock** from the Plasma widget browser. Windowed mode uses a separate configuration.

The seven starting cities are London, Dubai, Jakarta, Kuala Lumpur, Algiers, Montreal and Melbourne. Use **+** to search cities or **Custom** to pair any name with an available time zone. **Edit** lets you reorder, remove or reset cities. Keep at least one. Each instance saves its own list. London remains the reference for offsets and day labels even if its row is removed. The system time zone database handles seasonal changes.
