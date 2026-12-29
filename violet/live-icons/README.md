# Live icons

See the [Live Icons v1 draft](SPEC.md) for the format, event contract and interoperability example.

This crate provides a shared icon lookup convention and a CPU-side glTF loader. A client calls `live_icons::find(theme, &[icon_name, application_id])` and passes the resolved path to `live_icons::read`. It receives triangle meshes with positions, UVs, indices, base colour and optional RGBA texture. The client controls the pose, animation and graphics API. Ordinary KDE clients continue to resolve their existing icons.

## Install a model

Build the workspace as described in the [dock README](../README.md). Use a trusted self-contained GLB and the name from the desktop entry's Icon field without a suffix.

```sh
live-icon check terminal.glb
live-icon install Violet utilities-terminal terminal.glb
live-icon lookup Violet utilities-terminal
```

Install validates the model and replaces that name in `$XDG_DATA_HOME/icons/Violet/scalable/apps`, falling back to ~/.local/share for the data root. A lookup tries the requested theme, then hicolor. Each theme searches user data before XDG_DATA_DIRS, normally /usr/local/share and /usr/share. Relative symbolic links can supply aliases. Violet Dock defaults to Violet and honours LIVE_ICON_THEME. Restart it to load replacement models.

## Asset profile

Use glTF 2.0 binary, a default scene of triangles, positive Y up and a camera looking along negative Z. Node transforms are applied at load time. Use embedded PNG or JPEG base-colour textures with matching UVs or untextured base-colour factors. External textures are unsupported. Name glTF animations `live.v1.hover` and `live.v1.launch` to animate individual components. Violet plays the clips alongside its ordinary launch and hover effects. The profile supports rigid node translation, rotation and scale with LINEAR and STEP interpolation. Skinning and morph targets are outside v1.

Use `live_icons::load(path)` to get both meshes and a rig. Each matrix returned by `rig.sample("hover", 0.5)` applies to the corresponding mesh's assembled vertices. Use column-major order. Run `live-icon check examples/case.glb` to list clips and durations. The checker exercises the reference loader and does not certify all glTF requirements.

The loader fits unmarked third-party models inside a unit frame. Violet's own projected Cycles textures use the original camera framing. Limits are 32 MiB per file, 4,096 nodes, 128 primitives, 500,000 vertices and 16 megapixels of decoded textures. Install models from trusted sources. The live format is an extension used by participating clients.
