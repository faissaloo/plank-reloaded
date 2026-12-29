# Live Icons v1

**Draft 1 · 29 December 2026**

This open interoperability proposal defines how a host finds a 3D application icon and drives its moving parts. It can be implemented independently of Violet, Rust, KDE and any particular rendering API. The specification text is offered under CC0-1.0. Implementations and artwork carry their own licences.

## Discovery

1. Take the icon name from the desktop entry, then its desktop ID without the final `.desktop`. Ignore empty names, path components containing a slash, `.` and `..`.
2. Try the selected theme and then `hicolor`. Within each theme try the user data root first, followed by the system data roots in order. Follow XDG base directory defaults. Within each root try candidate names in order.
3. Resolve `icons/THEME/scalable/apps/NAME.glb` relative to each root. The first regular file wins. Aliases may use relative symlinks.
4. Absent or unreadable assets must leave ordinary static icon lookup available. Publishers should ship a normal icon with the same name. A model never specifies a command to execute.

## Asset and camera

Use glTF 2.0 binary with one embedded buffer, an explicit default scene, triangle primitives, finite positions, and a tree of nodes. Use base colour factors and optional embedded PNG or JPEG base colour textures with matching UVs. Use double-sided faces or consistent outward winding. Authors should assume a transparent background. Assets must contain no external references, scripts, skins, morph targets or required extensions.

Use a right-handed frame with +Y up and an orthographic camera looking along −Z. The square viewport spans −0.5 to +0.5 on both axes. Keep animated geometry inside that square and within ±1 in depth. Leave breathing room for the host's own transformations. The rest scene must be useful without motion. At least one named v1 clip opts into this framing. Unmarked GLBs are legacy models and hosts may fit them to their own viewport.

## Event contract

A clip's glTF animation name is `live.v1.EVENT`. Event names are case sensitive, 1–64 lowercase ASCII letters or hyphens. Each name appears once. Hosts ignore unknown events and unsupported versions. This draft assigns two events.

| Animation name | Input | Behaviour |
| --- | --- | --- |
| `live.v1.hover` | Pointer or keyboard focus | Drive from 0 at rest to 1 at full engagement. Hold while engaged. Reverse as focus leaves. |
| `live.v1.launch` | Application launch | Play once from 0 to 1. The first and last poses should match rest. A fresh launch may restart the clip. |

The host may rescale time to synchronize effects. Launch takes priority over hover. Resume the current hover state afterwards. Hosts may suppress motion for accessibility, device limits or user preference. A missing event leaves the rest pose or the host's ordinary response available. Icons cannot initiate events or request a continuous update loop.

For each channel, use one translation, rotation or scale track per target property. A target must belong to the default scene and use TRS rather than a matrix. Each rest transform must be invertible. Track times are seconds starting at zero, finite and strictly increasing. The clip duration is the last time across all channels, greater than zero and at most 60 seconds. Use STEP or LINEAR interpolation, with shortest-path spherical interpolation of unit quaternions for linear rotation. At normalized progress `p`, sample at `clamp(p,0,1) × duration`. Hold the final value for shorter tracks. Preserve the rest values of unanimated properties. Apply node transforms in hierarchy order before host transforms.

## Portable limits

Stay within 32 MiB per file, 4,096 scene nodes, 128 primitives, 500,000 vertices, 1,500,000 indices per primitive and 16,777,216 decoded texels summed across primitives. Allow up to 32 event clips, 128 tracks per clip and 65,536 total keys. Hosts should bound allocations and reject unsupported content safely. The reference loader is for trusted local assets.

## Interoperability check

Generate [case.glb](examples/case.glb) using [case.py](examples/case.py) with Python 3. Its base is stationary. Halfway through hover, the lid and clasp must rotate −12.5° about the X axis of a hinge at (0, 0.04, −0.19). At the end of the 880 ms launch both return to rest. See the [reference test](tests/animation.rs). Changes that alter these semantics require a new version prefix. Additional events should be proposed with a trigger, duration policy, reduced-motion behaviour and a test asset.
