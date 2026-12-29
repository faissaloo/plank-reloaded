"""Sample Natural Earth 1:110m land polygons into a small dot map for the dial."""
import json
import sys
from pathlib import Path
from PIL import Image, ImageDraw

mask = Image.new("1", (3600, 1800))
draw = ImageDraw.Draw(mask)
for feature in json.loads(Path(sys.argv[1]).read_text())["features"]:
    geometry = feature["geometry"]
    polygons = geometry["coordinates"]
    if geometry["type"] == "Polygon":
        polygons = [polygons]
    for polygon in polygons:
        for i, ring in enumerate(polygon):
            draw.polygon([((lon+180)*10,(90-lat)*10) for lon,lat in ring], fill=i==0)
land = []
for lat in range(-88,90,2):
    land.extend([lon for lon in range(-180,180,2) if mask.getpixel(((lon+180)*10,(90-lat)*10))])
    land.append(181)
Path("worldclock/contents/ui/land.js").write_text(
    "// Made with Natural Earth. Longitudes on 2 degree parallels, south to north.\nvar dots = "
    + json.dumps(land,separators=(",",":")) + "\n")
