"""Index the host's libgweather cities for an installed Plasma widget."""
import json
import os
from pathlib import Path
import xml.etree.ElementTree as ET

home = Path(os.getenv("XDG_DATA_HOME", Path.home()/".local/share"))
target = home/"plasma/plasmoids/org.violet.worldclock/contents/ui/directory.js"
source = Path("/usr/share/libgweather-4/Locations.xml")
cities = []


def visit(node, region=(), zone=None):
    name = node.findtext("_name") or node.findtext("name")
    zone = node.findtext("tz-hint") or zone
    if node.tag in ("country", "state"):
        region += (name,)
    if node.tag == "city" and name and zone:
        if zone == "America/Godthab":
            zone = "America/Nuuk"
        if (Path("/usr/share/zoneinfo")/zone).is_file():
            cities.append((name, zone, ", ".join(reversed(region)), *map(float, node.findtext("coordinates", "").split())))
    for child in node:
        if child.tag in ("region", "country", "state", "city"):
            visit(child, region, zone)


visit(ET.parse(source).getroot())
target.write_text("// Derived locally from libgweather Locations.xml\nvar places = "
                  + json.dumps(sorted(cities), separators=(",", ":")) + "\n")
print(len(cities), "cities indexed")
