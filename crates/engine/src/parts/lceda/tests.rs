use super::compact_to_vrml;

#[test]
fn a_compact_model_becomes_vrml_with_scaled_points_materials_and_face_groups() {
    let model = "v 2.54 0 0\n\
v 0 2.54 0\n\
v 0 0 2.54\n\
v 1.27 1.27 0\n\
newmtl red\n\
Kd 1 0 0\n\
Ks 0.5 0.5 0.5\n\
endmtl\n\
newmtl green\n\
Kd 0 1 0\n\
endmtl\n\
usemtl red\n\
f 1 2 3\n\
f 1 2 4\n\
usemtl green\n\
f -1 -2 -3\n";
    let vrml = compact_to_vrml(model, "the test model").expect("the compact model converts");
    assert!(vrml.starts_with("#VRML V2.0 utf8\n"));
    assert_eq!(vrml.matches("Shape {").count(), 2);
    assert!(vrml.contains("diffuseColor 1 0 0\n      specularColor 0.5 0.5 0.5\n"));
    assert!(vrml.contains("diffuseColor 0 1 0\n      specularColor 0 0 0\n"));
    assert!(vrml.contains("      point [\n        1 0 0,\n        0 1 0,\n        0 0 1,\n        0.5 0.5 0,\n      ]\n"));
    assert!(vrml.contains("      0, 1, 2, -1, 0, 1, 3, -1,\n"));
    assert!(vrml.contains("      point [\n        0.5 0.5 0,\n        0 0 1,\n        0 1 0,\n      ]\n"));
    assert!(vrml.contains("      0, 1, 2, -1,\n"));
    assert!(compact_to_vrml("v 0 0 0\nv 1 0 0\nv 0 1 0\nf 1 2 9\n", "the bad model").is_err());
    assert!(compact_to_vrml("v 0 0 0\nv 1 0 0\nv 0 1 0\nf 1 2\n", "the short model").is_err());
}
