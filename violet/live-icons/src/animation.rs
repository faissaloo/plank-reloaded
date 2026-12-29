//! Named GLB clips. The returned transform for each mesh acts on its
//! already assembled rest vertices, before any host effects.
use anyhow::{Context, Result, bail, ensure};
use glam::{Mat4, Quat, Vec3, Vec4};
use gltf::animation::{Interpolation, Property, util::ReadOutputs};

#[derive(Default)]
pub struct Rig {
    nodes: Vec<Node>,
    parts: Vec<usize>,
    clips: Vec<Clip>,
}
struct Node {
    parent: Option<usize>,
    local: Mat4,
    inverse: Mat4,
    trs: Option<(Vec3, Quat, Vec3)>,
}
struct Clip {
    name: String,
    duration: f32,
    tracks: Vec<Track>,
}
struct Track {
    node: usize,
    property: Property,
    times: Vec<f32>,
    values: Vec<Vec4>,
    linear: bool,
}
impl Track {
    fn sample(&self, time: f32) -> Vec4 {
        let end = self.times.partition_point(|&x| x <= time);
        let start = end.saturating_sub(1);
        let a = self.values[start];
        if !self.linear || end == 0 || end == self.times.len() {
            return a;
        }
        let b = self.values[end];
        let u = (time - self.times[start]) / (self.times[end] - self.times[start]);
        if self.property == Property::Rotation {
            Vec4::from(Quat::from_vec4(a).slerp(Quat::from_vec4(b), u))
        } else {
            a.lerp(b, u)
        }
    }
}
impl Rig {
    pub(crate) fn node(&mut self, node: &gltf::Node, parent: Option<usize>, world: Mat4) {
        let trs = match node.transform() {
            gltf::scene::Transform::Matrix { .. } => None,
            gltf::scene::Transform::Decomposed {
                translation,
                rotation,
                scale,
            } => Some((scale.into(), Quat::from_array(rotation), translation.into())),
        };
        self.nodes.push(Node {
            parent,
            local: Mat4::from_cols_array_2d(&node.transform().matrix()),
            inverse: world.inverse(),
            trs,
        });
    }
    pub(crate) fn part(&mut self, index: usize) {
        self.parts.push(index)
    }
    pub(crate) fn load(
        &mut self,
        file: &gltf::Gltf,
        bin: &[u8],
        order: &std::collections::HashMap<usize, usize>,
    ) -> Result<()> {
        let mut total = 0;
        for anim in file.animations() {
            let Some(name) = anim.name().and_then(|s| s.strip_prefix("live.v1.")) else {
                continue;
            };
            ensure!(
                !name.is_empty()
                    && name.len() <= 64
                    && name.bytes().all(|c| c.is_ascii_lowercase() || c == b'-'),
                "bad event name"
            );
            ensure!(
                self.clips.len() < 32 && !self.has(name),
                "duplicate or excessive clips"
            );
            ensure!(
                self.nodes.iter().all(|n| n.inverse.is_finite()),
                "singular rest transform"
            );
            let mut clip = Clip {
                name: name.into(),
                duration: 0.,
                tracks: vec![],
            };
            for channel in anim.channels() {
                let target = channel.target();
                let node = *order
                    .get(&target.node().index())
                    .context("target outside default scene")?;
                let property = target.property();
                ensure!(
                    self.nodes[node].trs.is_some(),
                    "matrix node cannot be animated"
                );
                ensure!(
                    clip.tracks.len() < 128
                        && !clip
                            .tracks
                            .iter()
                            .any(|t| t.node == node && t.property == property),
                    "duplicate or excessive tracks"
                );
                let sampler = channel.sampler();
                let count = sampler.input().count();
                ensure!(
                    count > 0 && count <= 65536 - total && sampler.output().count() == count,
                    "invalid key count"
                );
                total += count;
                let linear = match sampler.interpolation() {
                    Interpolation::Linear => true,
                    Interpolation::Step => false,
                    _ => bail!("expected LINEAR or STEP"),
                };
                let reader = channel.reader(|_| Some(bin));
                let times: Vec<_> = reader.read_inputs().context("missing times")?.collect();
                ensure!(
                    times.len() == count
                        && times[0] == 0.
                        && times.windows(2).all(|w| w[0] < w[1])
                        && times[count - 1] <= 60.,
                    "invalid key times"
                );
                clip.duration = clip.duration.max(times[count - 1]);
                let values: Vec<Vec4> = match reader.read_outputs().context("missing keys")? {
                    ReadOutputs::Translations(v) | ReadOutputs::Scales(v) => {
                        v.map(|v| Vec3::from(v).extend(0.)).collect()
                    }
                    ReadOutputs::Rotations(v) => {
                        v.into_f32().map(|q| Vec4::from(q).normalize()).collect()
                    }
                    _ => bail!("morph tracks unsupported"),
                };
                ensure!(
                    values.len() == count && values.iter().all(|v| v.is_finite()),
                    "invalid animation values"
                );
                clip.tracks.push(Track {
                    node,
                    property,
                    times,
                    values,
                    linear,
                });
            }
            ensure!(clip.duration > 0., "empty clip");
            self.clips.push(clip);
        }
        Ok(())
    }
    pub fn clips(&self) -> impl Iterator<Item = (&str, f32)> {
        self.clips.iter().map(|c| (c.name.as_str(), c.duration))
    }
    pub fn has(&self, name: &str) -> bool {
        self.clips.iter().any(|c| c.name == name)
    }
    pub fn sample(&self, name: &str, progress: f32) -> Option<Vec<[f32; 16]>> {
        if !progress.is_finite() {
            return None;
        }
        let clip = self.clips.iter().find(|c| c.name == name)?;
        let time = progress.clamp(0., 1.) * clip.duration;
        let mut pose: Vec<_> = self.nodes.iter().map(|n| n.trs).collect();
        for track in &clip.tracks {
            let (s, r, t) = pose[track.node].as_mut()?;
            let value = track.sample(time);
            match track.property {
                Property::Translation => *t = value.truncate(),
                Property::Rotation => *r = Quat::from_vec4(value),
                Property::Scale => *s = value.truncate(),
                _ => return None,
            }
        }
        let mut world = Vec::with_capacity(pose.len());
        for (node, trs) in self.nodes.iter().zip(pose) {
            let local = trs.map_or(node.local, |(s, r, t)| {
                Mat4::from_scale_rotation_translation(s, r, t)
            });
            let matrix = node.parent.map_or(local, |i| world[i] * local);
            if !matrix.is_finite() {
                return None;
            }
            world.push(matrix);
        }
        Some(
            self.parts
                .iter()
                .map(|&i| (world[i] * self.nodes[i].inverse).to_cols_array())
                .collect(),
        )
    }
}

#[test]
fn step_holds_until_the_next_key() {
    let t = Track {
        node: 0,
        property: Property::Scale,
        times: vec![0., 0.5],
        values: vec![Vec4::ONE, Vec4::splat(2.)],
        linear: false,
    };
    assert_eq!(t.sample(0.499), Vec4::ONE);
    assert_eq!(t.sample(0.5), Vec4::splat(2.));
}
