"""Write a self-contained Live Icons v1 test case. Python 3, standard library."""
import json
import math
from pathlib import Path
import struct

data = bytearray()
views, accessors, meshes, nodes = [], [], [], []
clips = []


def accessor(kind, rows):
    rows = list(rows)
    chunk = b"".join(struct.pack("<" + "f"*len(row), *row) for row in rows)
    views.append(dict(buffer=0, byteOffset=len(data), byteLength=len(chunk)))
    data.extend(chunk)
    accessors.append(dict(bufferView=len(views)-1, type=kind, count=len(rows),
                          componentType=5126, min=list(map(min, zip(*rows))),
                          max=list(map(max, zip(*rows)))))
    return len(accessors)-1


def box(name, dimensions, center, material):
    w, h, d = [v / 2 for v in dimensions]
    corners = [(x,y,z) for z in (-d,d) for y in (-h,h) for x in (-w,w)]
    faces = [(0,2,3,1),(4,5,7,6),(0,1,5,4),(2,6,7,3),(0,4,6,2),(1,3,7,5)]
    positions = accessor("VEC3", (corners[i] for a,b,c,e in faces for i in (a,b,c,a,c,e)))
    nodes.append(dict(name=name, translation=center, mesh=len(meshes)))
    meshes.append(dict(primitives=[dict(attributes=dict(POSITION=positions),material=material)]))


box("Case", [.78,.36,.38], [0,-.14,0], 0)
nodes.append(dict(name="Hinge", translation=[0,.04,-.19], children=[2,3]))
box("Lid", [.78,.09,.38], [0,.045,.19], 1)
box("Clasp", [.15,.09,.03], [0,0,.395], 2)
for event, keys in [
    ("hover", [(0,0),(.25,-25)]),
    ("launch", [(0,0),(.32,-65),(.55,-65),(.88,0)])]:
    times = accessor("SCALAR", ([t] for t,_ in keys))
    angles = [math.radians(deg)/2 for _,deg in keys]
    rotations = accessor("VEC4", ([math.sin(a),0,0,math.cos(a)] for a in angles))
    clips.append(dict(name="live.v1."+event, samplers=[dict(input=times,output=rotations)],
                      channels=[dict(sampler=0,target=dict(node=1,path="rotation"))]))

doc = dict(asset=dict(version="2.0"), scene=0, scenes=[dict(nodes=[0,1])],
           nodes=nodes, meshes=meshes, animations=clips, accessors=accessors,
           buffers=[dict(byteLength=len(data))], bufferViews=views,
           materials=[dict(pbrMetallicRoughness=dict(baseColorFactor=color+[1],metallicFactor=0))
                      for color in [[.12,.05,.29],[.32,.09,.74],[.82,.49,.16]]])
header = json.dumps(doc, separators=(",",":")).encode()
header += b" "*(-len(header)%4)
Path(__file__).with_suffix(".glb").write_bytes(
    struct.pack("<4sIII4s", b"glTF", 2, 28+len(header)+len(data), len(header), b"JSON")
    + header + struct.pack("<I4s", len(data), b"BIN\0") + data)
