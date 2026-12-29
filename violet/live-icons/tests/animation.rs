use glam::{Mat4, Vec3};
use live_icons::load;
#[test]
fn hinge_moves_lid_and_clasp_but_not_base() {
    let model = load("examples/case.glb".as_ref()).unwrap();
    assert_eq!(model.meshes.len(), 3);
    assert_eq!(
        model.rig.clips().collect::<Vec<_>>(),
        [("hover", 0.25), ("launch", 0.88)]
    );
    let pivot = Vec3::new(0., 0.04, -0.19);
    for (event, phase, degrees) in [
        ("hover", 0.5, -12.5_f32),
        ("hover", 2., -25.),
        ("launch", 1., 0.),
    ] {
        let transforms = model.rig.sample(event, phase).unwrap();
        for (mesh, m) in model.meshes.iter().zip(transforms) {
            let p = Vec3::from_slice(&mesh.vertices[0]);
            let result = Mat4::from_cols_array(&m).transform_point3(p);
            let expected = if mesh.color[0] == 0.12 {
                p
            } else {
                pivot + Mat4::from_rotation_x(degrees.to_radians()).transform_vector3(p - pivot)
            };
            assert!(result.distance(expected) < 0.00001);
        }
    }
    assert!(model.rig.sample("unavailable", 0.).is_none());
    assert!(model.rig.sample("hover", f32::NAN).is_none());
}
