"""Build event-time offsets from the local time zone database, including DST."""
from datetime import datetime, timezone
from pathlib import Path
from zoneinfo import ZoneInfo, available_timezones
import json
import os

home = Path(os.getenv("XDG_DATA_HOME", Path.home()/".local/share"))
target = home/"plasma/plasmoids/org.violet.worldclock/contents/ui/zones.js"
year = datetime.now(timezone.utc).year
start = int(datetime(year-2, 1, 1, tzinfo=timezone.utc).timestamp())
end = int(datetime(year+12, 1, 1, tzinfo=timezone.utc).timestamp())
data = {}
for zone in sorted(available_timezones()):
    tz = ZoneInfo(zone)

    def offset(t):
        return int(datetime.fromtimestamp(t, tz).utcoffset().total_seconds())

    rows = [start, offset(start)]
    for t in range(start, end, 3*86400):
        hi = min(t+3*86400, end)
        if offset(hi) == rows[-1]:
            continue
        lo = t
        while hi-lo > 1:
            mid = (hi+lo)//2
            if offset(mid) == rows[-1]:
                lo = mid
            else:
                hi = mid
        rows.extend((hi, offset(hi)))
    data[zone] = rows
target.write_text("var until = %d\nvar offsets = %s\n" % (end, json.dumps(data, separators=(",", ":"))))
print(len(data), "time zones indexed through", year+11)
