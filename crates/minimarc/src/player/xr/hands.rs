//! The user's hands, as the headset has their shape and how they are bent.

use super::*;

pub(super) const JOINTS: usize = 26;
pub(super) type Joints = [Pose; JOINTS];

#[cfg_attr(not(target_os = "android"), allow(dead_code))]
pub(super) struct Vertex {
    pub(super) position: Vec3,
    pub(super) normal: Vec3,
    /// What it moves with, and how much with each.
    pub(super) joints: [usize; 4],
    pub(super) weights: [f32; 4],
}

pub(super) struct Mesh {
    /// Where the joints are for `vertices`.
    pub(super) rest: Joints,
    pub(super) vertices: Vec<Vertex>,
    pub(super) indices: Vec<u16>,
}

impl Mesh {
    /// Where each vertex is and faces, with the joints at `joints`.
    pub(super) fn bend(&self, joints: &Joints) -> Vec<[Vec3; 2]> {
        let bend = |vertex: &Vertex| {
            let (mut at, mut normal) = (Vec3::ZERO, Vec3::ZERO);
            for (joint, weight) in vertex.joints.into_iter().zip(vertex.weights) {
                let (Some(rest), Some(now)) = (self.rest.get(joint), joints.get(joint)) else {
                    continue;
                };
                at += weight * now.at(rest.find(vertex.position));
                normal += weight * (now.rotation * (rest.rotation.inverse() * vertex.normal));
            }
            [at, normal.normalize_or(Vec3::Y)]
        };
        self.vertices.iter().map(bend).collect()
    }
}

#[cfg(test)]
#[path = "../../tests/hands_tests.rs"]
mod tests;
