// Gerado a partir de assets/rim/rigs/kaiju/kaiju_parasite.json do jar. Nao editar a mao.
use crate::rig::{Cube, Part, Rig};

pub static KAIJU_PARASITE: Rig = Rig {
    texture: [256, 64],
    detail: 2.0,
    parts: &[
        Part { name: "body", parent: "root", pivot: [0.0, 14.0, 0.0], rotation: [0.0, 0.0, 0.0], cubes: &[
            Cube { origin: [-11.0, -7.0, -8.0], size: [22.0, 11.0, 16.0], uv: [0, 0] },
        ] },
        Part { name: "shell_front", parent: "body", pivot: [0.0, -6.0, -7.0], rotation: [28.0, 0.0, 0.0], cubes: &[
            Cube { origin: [-10.0, 0.0, -13.0], size: [20.0, 9.0, 14.0], uv: [76, 0] },
        ] },
        Part { name: "shell_back", parent: "body", pivot: [0.0, -6.0, 7.0], rotation: [-28.0, 0.0, 0.0], cubes: &[
            Cube { origin: [-10.0, 0.0, -1.0], size: [20.0, 9.0, 14.0], uv: [144, 0] },
        ] },
        Part { name: "head", parent: "body", pivot: [0.0, 2.0, -19.0], rotation: [8.0, 0.0, 0.0], cubes: &[
            Cube { origin: [-6.0, -4.0, -5.0], size: [12.0, 8.0, 6.0], uv: [212, 0] },
            Cube { origin: [-5.0, -3.5, -5.6], size: [3.0, 3.0, 1.0], uv: [40, 51] },
            Cube { origin: [2.0, -3.5, -5.6], size: [3.0, 3.0, 1.0], uv: [48, 51] },
            Cube { origin: [-1.0, -4.0, -5.8], size: [2.0, 2.0, 1.0], uv: [120, 51] },
            Cube { origin: [-6.0, -0.2, -5.4], size: [2.0, 2.0, 1.0], uv: [126, 51] },
            Cube { origin: [4.0, -0.2, -5.4], size: [2.0, 2.0, 1.0], uv: [132, 51] },
        ] },
        Part { name: "brow", parent: "head", pivot: [0.0, -4.5, -3.0], rotation: [-12.0, 0.0, 0.0], cubes: &[
            Cube { origin: [-5.5, -1.5, -2.5], size: [11.0, 3.0, 5.0], uv: [128, 40] },
        ] },
        Part { name: "snout", parent: "head", pivot: [0.0, 1.5, -6.0], rotation: [12.0, 0.0, 0.0], cubes: &[
            Cube { origin: [-2.5, -2.5, -2.0], size: [5.0, 5.0, 4.0], uv: [110, 40] },
        ] },
        Part { name: "right_tusk", parent: "head", pivot: [-2.2, 3.0, -6.0], rotation: [-24.0, 0.0, 8.0], cubes: &[
            Cube { origin: [-1.5, 0.0, -1.5], size: [3.0, 4.0, 3.0], uv: [192, 40] },
        ] },
        Part { name: "right_tusk_mid", parent: "right_tusk", pivot: [0.0, 3.5, 0.0], rotation: [55.0, 0.0, -8.0], cubes: &[
            Cube { origin: [-1.0, 0.0, -1.0], size: [2.0, 3.0, 2.0], uv: [24, 51] },
        ] },
        Part { name: "right_tusk_tip", parent: "right_tusk_mid", pivot: [0.0, 2.5, 0.0], rotation: [225.0, 0.0, 0.0], cubes: &[
            Cube { origin: [0.0, -3.0, -1.0], size: [0.0, 3.0, 3.0], uv: [12, 51] },
        ] },
        Part { name: "right_tusk_tip_x", parent: "right_tusk_tip", pivot: [0.0, 0.0, 0.0], rotation: [-11.31, 0.0, 0.0], cubes: &[
            Cube { origin: [-1.0, -3.0, 0.0], size: [2.0, 3.0, 0.0], uv: [150, 51] },
        ] },
        Part { name: "right_palp", parent: "head", pivot: [-1.0, 3.5, -6.5], rotation: [160.0, 0.0, 10.0], cubes: &[
            Cube { origin: [0.0, -4.0, -1.0], size: [0.0, 4.0, 3.0], uv: [216, 40] },
        ] },
        Part { name: "right_leg1", parent: "body", pivot: [-9.0, 3.0, -12.0], rotation: [0.0, 46.0, 0.0], cubes: &[
        ] },
        Part { name: "right_leg1_femur", parent: "right_leg1", pivot: [0.0, -1.5, -4.0], rotation: [-20.556, 0.0, 0.0], cubes: &[
            Cube { origin: [-1.5, -1.5, -5.0], size: [3.0, 3.0, 10.0], uv: [0, 27] },
        ] },
        Part { name: "right_leg1_shin", parent: "right_leg1", pivot: [0.0, -3.0, -8.0], rotation: [0.0, 0.0, 0.0], cubes: &[
        ] },
        Part { name: "right_leg1_shin_mass", parent: "right_leg1_shin", pivot: [0.0, 4.0, -2.0], rotation: [63.435, 0.0, 0.0], cubes: &[
            Cube { origin: [-1.0, -1.0, -5.0], size: [2.0, 2.0, 10.0], uv: [52, 27] },
        ] },
        Part { name: "right_leg1_foot", parent: "right_leg1_shin", pivot: [0.0, 8.0, -4.0], rotation: [0.0, 0.0, 0.0], cubes: &[
            Cube { origin: [-1.0, -1.0, -1.0], size: [2.0, 2.0, 2.0], uv: [56, 51] },
        ] },
        Part { name: "right_leg1_claw", parent: "right_leg1_foot", pivot: [0.0, 0.5, -0.5], rotation: [180.0, 0.0, 0.0], cubes: &[
            Cube { origin: [0.0, -4.0, -1.5], size: [0.0, 4.0, 4.0], uv: [160, 40] },
        ] },
        Part { name: "right_leg1_claw_x", parent: "right_leg1_claw", pivot: [0.0, 0.0, 0.0], rotation: [-8.531, 0.0, 0.0], cubes: &[
            Cube { origin: [-1.5, -3.0, 0.0], size: [3.0, 3.0, 0.0], uv: [138, 51] },
        ] },
        Part { name: "right_leg1_pincer", parent: "right_leg1_foot", pivot: [0.0, -0.5, -1.5], rotation: [130.0, 0.0, 0.0], cubes: &[
            Cube { origin: [0.0, -4.0, -1.0], size: [0.0, 4.0, 4.0], uv: [168, 40] },
        ] },
        Part { name: "right_leg1_pincer_x", parent: "right_leg1_pincer", pivot: [0.0, 0.0, 0.0], rotation: [-16.699, 0.0, 0.0], cubes: &[
            Cube { origin: [-1.0, -3.0, 0.0], size: [2.0, 3.0, 0.0], uv: [154, 51] },
        ] },
        Part { name: "right_leg2", parent: "body", pivot: [-9.0, 3.0, -4.0], rotation: [0.0, 76.0, 0.0], cubes: &[
        ] },
        Part { name: "right_leg2_femur", parent: "right_leg2", pivot: [0.0, -1.5, -3.5], rotation: [-23.199, 0.0, 0.0], cubes: &[
            Cube { origin: [-1.0, -1.0, -4.5], size: [2.0, 2.0, 9.0], uv: [100, 27] },
        ] },
        Part { name: "right_leg2_shin", parent: "right_leg2", pivot: [0.0, -3.0, -7.0], rotation: [0.0, 0.0, 0.0], cubes: &[
        ] },
        Part { name: "right_leg2_shin_mass", parent: "right_leg2_shin", pivot: [0.0, 3.5, -1.5], rotation: [66.801, 0.0, 0.0], cubes: &[
            Cube { origin: [-1.0, -1.0, -4.5], size: [2.0, 2.0, 9.0], uv: [122, 27] },
        ] },
        Part { name: "right_leg2_foot", parent: "right_leg2_shin", pivot: [0.0, 7.0, -3.0], rotation: [0.0, 0.0, 0.0], cubes: &[
            Cube { origin: [-1.0, -1.0, -1.0], size: [2.0, 2.0, 2.0], uv: [64, 51] },
        ] },
        Part { name: "right_leg2_claw", parent: "right_leg2_foot", pivot: [0.0, 0.5, -0.5], rotation: [180.0, 0.0, 0.0], cubes: &[
            Cube { origin: [0.0, -4.0, -1.0], size: [0.0, 4.0, 3.0], uv: [222, 40] },
        ] },
        Part { name: "right_leg2_claw_x", parent: "right_leg2_claw", pivot: [0.0, 0.0, 0.0], rotation: [-8.531, 0.0, 0.0], cubes: &[
            Cube { origin: [-1.0, -3.0, 0.0], size: [2.0, 3.0, 0.0], uv: [158, 51] },
        ] },
        Part { name: "right_leg3", parent: "body", pivot: [-9.0, 3.0, 4.0], rotation: [0.0, 104.0, 0.0], cubes: &[
        ] },
        Part { name: "right_leg3_femur", parent: "right_leg3", pivot: [0.0, -1.5, -3.5], rotation: [-23.199, 0.0, 0.0], cubes: &[
            Cube { origin: [-1.0, -1.0, -4.5], size: [2.0, 2.0, 9.0], uv: [144, 27] },
        ] },
        Part { name: "right_leg3_shin", parent: "right_leg3", pivot: [0.0, -3.0, -7.0], rotation: [0.0, 0.0, 0.0], cubes: &[
        ] },
        Part { name: "right_leg3_shin_mass", parent: "right_leg3_shin", pivot: [0.0, 3.5, -1.5], rotation: [66.801, 0.0, 0.0], cubes: &[
            Cube { origin: [-1.0, -1.0, -4.5], size: [2.0, 2.0, 9.0], uv: [166, 27] },
        ] },
        Part { name: "right_leg3_foot", parent: "right_leg3_shin", pivot: [0.0, 7.0, -3.0], rotation: [0.0, 0.0, 0.0], cubes: &[
            Cube { origin: [-1.0, -1.0, -1.0], size: [2.0, 2.0, 2.0], uv: [72, 51] },
        ] },
        Part { name: "right_leg3_claw", parent: "right_leg3_foot", pivot: [0.0, 0.5, -0.5], rotation: [180.0, 0.0, 0.0], cubes: &[
            Cube { origin: [0.0, -4.0, -1.0], size: [0.0, 4.0, 3.0], uv: [228, 40] },
        ] },
        Part { name: "right_leg3_claw_x", parent: "right_leg3_claw", pivot: [0.0, 0.0, 0.0], rotation: [-8.531, 0.0, 0.0], cubes: &[
            Cube { origin: [-1.0, -3.0, 0.0], size: [2.0, 3.0, 0.0], uv: [162, 51] },
        ] },
        Part { name: "right_leg4", parent: "body", pivot: [-9.0, 3.0, 12.0], rotation: [0.0, 134.0, 0.0], cubes: &[
        ] },
        Part { name: "right_leg4_femur", parent: "right_leg4", pivot: [0.0, -1.5, -3.5], rotation: [-23.199, 0.0, 0.0], cubes: &[
            Cube { origin: [-1.0, -1.0, -4.5], size: [2.0, 2.0, 9.0], uv: [188, 27] },
        ] },
        Part { name: "right_leg4_shin", parent: "right_leg4", pivot: [0.0, -3.0, -7.0], rotation: [0.0, 0.0, 0.0], cubes: &[
        ] },
        Part { name: "right_leg4_shin_mass", parent: "right_leg4_shin", pivot: [0.0, 3.5, -1.5], rotation: [66.801, 0.0, 0.0], cubes: &[
            Cube { origin: [-1.0, -1.0, -4.5], size: [2.0, 2.0, 9.0], uv: [210, 27] },
        ] },
        Part { name: "right_leg4_foot", parent: "right_leg4_shin", pivot: [0.0, 7.0, -3.0], rotation: [0.0, 0.0, 0.0], cubes: &[
            Cube { origin: [-1.0, -1.0, -1.0], size: [2.0, 2.0, 2.0], uv: [80, 51] },
        ] },
        Part { name: "right_leg4_claw", parent: "right_leg4_foot", pivot: [0.0, 0.5, -0.5], rotation: [180.0, 0.0, 0.0], cubes: &[
            Cube { origin: [0.0, -4.0, -1.0], size: [0.0, 4.0, 3.0], uv: [234, 40] },
        ] },
        Part { name: "right_leg4_claw_x", parent: "right_leg4_claw", pivot: [0.0, 0.0, 0.0], rotation: [-8.531, 0.0, 0.0], cubes: &[
            Cube { origin: [-1.0, -3.0, 0.0], size: [2.0, 3.0, 0.0], uv: [166, 51] },
        ] },
        Part { name: "left_tusk", parent: "head", pivot: [2.2, 3.0, -6.0], rotation: [-24.0, 0.0, -8.0], cubes: &[
            Cube { origin: [-1.5, 0.0, -1.5], size: [3.0, 4.0, 3.0], uv: [204, 40] },
        ] },
        Part { name: "left_tusk_mid", parent: "left_tusk", pivot: [0.0, 3.5, 0.0], rotation: [55.0, 0.0, 8.0], cubes: &[
            Cube { origin: [-1.0, 0.0, -1.0], size: [2.0, 3.0, 2.0], uv: [32, 51] },
        ] },
        Part { name: "left_tusk_tip", parent: "left_tusk_mid", pivot: [0.0, 2.5, 0.0], rotation: [225.0, 0.0, 0.0], cubes: &[
            Cube { origin: [0.0, -3.0, -1.0], size: [0.0, 3.0, 3.0], uv: [18, 51] },
        ] },
        Part { name: "left_tusk_tip_x", parent: "left_tusk_tip", pivot: [0.0, 0.0, 0.0], rotation: [-11.31, 0.0, 0.0], cubes: &[
            Cube { origin: [-1.0, -3.0, 0.0], size: [2.0, 3.0, 0.0], uv: [170, 51] },
        ] },
        Part { name: "left_palp", parent: "head", pivot: [1.0, 3.5, -6.5], rotation: [160.0, 0.0, -10.0], cubes: &[
            Cube { origin: [0.0, -4.0, -1.0], size: [0.0, 4.0, 3.0], uv: [240, 40] },
        ] },
        Part { name: "left_leg1", parent: "body", pivot: [9.0, 3.0, -12.0], rotation: [0.0, -46.0, 0.0], cubes: &[
        ] },
        Part { name: "left_leg1_femur", parent: "left_leg1", pivot: [0.0, -1.5, -4.0], rotation: [-20.556, 0.0, 0.0], cubes: &[
            Cube { origin: [-1.5, -1.5, -5.0], size: [3.0, 3.0, 10.0], uv: [26, 27] },
        ] },
        Part { name: "left_leg1_shin", parent: "left_leg1", pivot: [0.0, -3.0, -8.0], rotation: [0.0, 0.0, 0.0], cubes: &[
        ] },
        Part { name: "left_leg1_shin_mass", parent: "left_leg1_shin", pivot: [0.0, 4.0, -2.0], rotation: [63.435, 0.0, 0.0], cubes: &[
            Cube { origin: [-1.0, -1.0, -5.0], size: [2.0, 2.0, 10.0], uv: [76, 27] },
        ] },
        Part { name: "left_leg1_foot", parent: "left_leg1_shin", pivot: [0.0, 8.0, -4.0], rotation: [0.0, 0.0, 0.0], cubes: &[
            Cube { origin: [-1.0, -1.0, -1.0], size: [2.0, 2.0, 2.0], uv: [88, 51] },
        ] },
        Part { name: "left_leg1_claw", parent: "left_leg1_foot", pivot: [0.0, 0.5, -0.5], rotation: [180.0, 0.0, 0.0], cubes: &[
            Cube { origin: [0.0, -4.0, -1.5], size: [0.0, 4.0, 4.0], uv: [176, 40] },
        ] },
        Part { name: "left_leg1_claw_x", parent: "left_leg1_claw", pivot: [0.0, 0.0, 0.0], rotation: [-8.531, 0.0, 0.0], cubes: &[
            Cube { origin: [-1.5, -3.0, 0.0], size: [3.0, 3.0, 0.0], uv: [144, 51] },
        ] },
        Part { name: "left_leg1_pincer", parent: "left_leg1_foot", pivot: [0.0, -0.5, -1.5], rotation: [130.0, 0.0, 0.0], cubes: &[
            Cube { origin: [0.0, -4.0, -1.0], size: [0.0, 4.0, 4.0], uv: [184, 40] },
        ] },
        Part { name: "left_leg1_pincer_x", parent: "left_leg1_pincer", pivot: [0.0, 0.0, 0.0], rotation: [-16.699, 0.0, 0.0], cubes: &[
            Cube { origin: [-1.0, -3.0, 0.0], size: [2.0, 3.0, 0.0], uv: [174, 51] },
        ] },
        Part { name: "left_leg2", parent: "body", pivot: [9.0, 3.0, -4.0], rotation: [0.0, -76.0, 0.0], cubes: &[
        ] },
        Part { name: "left_leg2_femur", parent: "left_leg2", pivot: [0.0, -1.5, -3.5], rotation: [-23.199, 0.0, 0.0], cubes: &[
            Cube { origin: [-1.0, -1.0, -4.5], size: [2.0, 2.0, 9.0], uv: [232, 27] },
        ] },
        Part { name: "left_leg2_shin", parent: "left_leg2", pivot: [0.0, -3.0, -7.0], rotation: [0.0, 0.0, 0.0], cubes: &[
        ] },
        Part { name: "left_leg2_shin_mass", parent: "left_leg2_shin", pivot: [0.0, 3.5, -1.5], rotation: [66.801, 0.0, 0.0], cubes: &[
            Cube { origin: [-1.0, -1.0, -4.5], size: [2.0, 2.0, 9.0], uv: [0, 40] },
        ] },
        Part { name: "left_leg2_foot", parent: "left_leg2_shin", pivot: [0.0, 7.0, -3.0], rotation: [0.0, 0.0, 0.0], cubes: &[
            Cube { origin: [-1.0, -1.0, -1.0], size: [2.0, 2.0, 2.0], uv: [96, 51] },
        ] },
        Part { name: "left_leg2_claw", parent: "left_leg2_foot", pivot: [0.0, 0.5, -0.5], rotation: [180.0, 0.0, 0.0], cubes: &[
            Cube { origin: [0.0, -4.0, -1.0], size: [0.0, 4.0, 3.0], uv: [246, 40] },
        ] },
        Part { name: "left_leg2_claw_x", parent: "left_leg2_claw", pivot: [0.0, 0.0, 0.0], rotation: [-8.531, 0.0, 0.0], cubes: &[
            Cube { origin: [-1.0, -3.0, 0.0], size: [2.0, 3.0, 0.0], uv: [178, 51] },
        ] },
        Part { name: "left_leg3", parent: "body", pivot: [9.0, 3.0, 4.0], rotation: [0.0, -104.0, 0.0], cubes: &[
        ] },
        Part { name: "left_leg3_femur", parent: "left_leg3", pivot: [0.0, -1.5, -3.5], rotation: [-23.199, 0.0, 0.0], cubes: &[
            Cube { origin: [-1.0, -1.0, -4.5], size: [2.0, 2.0, 9.0], uv: [22, 40] },
        ] },
        Part { name: "left_leg3_shin", parent: "left_leg3", pivot: [0.0, -3.0, -7.0], rotation: [0.0, 0.0, 0.0], cubes: &[
        ] },
        Part { name: "left_leg3_shin_mass", parent: "left_leg3_shin", pivot: [0.0, 3.5, -1.5], rotation: [66.801, 0.0, 0.0], cubes: &[
            Cube { origin: [-1.0, -1.0, -4.5], size: [2.0, 2.0, 9.0], uv: [44, 40] },
        ] },
        Part { name: "left_leg3_foot", parent: "left_leg3_shin", pivot: [0.0, 7.0, -3.0], rotation: [0.0, 0.0, 0.0], cubes: &[
            Cube { origin: [-1.0, -1.0, -1.0], size: [2.0, 2.0, 2.0], uv: [104, 51] },
        ] },
        Part { name: "left_leg3_claw", parent: "left_leg3_foot", pivot: [0.0, 0.5, -0.5], rotation: [180.0, 0.0, 0.0], cubes: &[
            Cube { origin: [0.0, -4.0, -1.0], size: [0.0, 4.0, 3.0], uv: [0, 51] },
        ] },
        Part { name: "left_leg3_claw_x", parent: "left_leg3_claw", pivot: [0.0, 0.0, 0.0], rotation: [-8.531, 0.0, 0.0], cubes: &[
            Cube { origin: [-1.0, -3.0, 0.0], size: [2.0, 3.0, 0.0], uv: [182, 51] },
        ] },
        Part { name: "left_leg4", parent: "body", pivot: [9.0, 3.0, 12.0], rotation: [0.0, -134.0, 0.0], cubes: &[
        ] },
        Part { name: "left_leg4_femur", parent: "left_leg4", pivot: [0.0, -1.5, -3.5], rotation: [-23.199, 0.0, 0.0], cubes: &[
            Cube { origin: [-1.0, -1.0, -4.5], size: [2.0, 2.0, 9.0], uv: [66, 40] },
        ] },
        Part { name: "left_leg4_shin", parent: "left_leg4", pivot: [0.0, -3.0, -7.0], rotation: [0.0, 0.0, 0.0], cubes: &[
        ] },
        Part { name: "left_leg4_shin_mass", parent: "left_leg4_shin", pivot: [0.0, 3.5, -1.5], rotation: [66.801, 0.0, 0.0], cubes: &[
            Cube { origin: [-1.0, -1.0, -4.5], size: [2.0, 2.0, 9.0], uv: [88, 40] },
        ] },
        Part { name: "left_leg4_foot", parent: "left_leg4_shin", pivot: [0.0, 7.0, -3.0], rotation: [0.0, 0.0, 0.0], cubes: &[
            Cube { origin: [-1.0, -1.0, -1.0], size: [2.0, 2.0, 2.0], uv: [112, 51] },
        ] },
        Part { name: "left_leg4_claw", parent: "left_leg4_foot", pivot: [0.0, 0.5, -0.5], rotation: [180.0, 0.0, 0.0], cubes: &[
            Cube { origin: [0.0, -4.0, -1.0], size: [0.0, 4.0, 3.0], uv: [6, 51] },
        ] },
        Part { name: "left_leg4_claw_x", parent: "left_leg4_claw", pivot: [0.0, 0.0, 0.0], rotation: [-8.531, 0.0, 0.0], cubes: &[
            Cube { origin: [-1.0, -3.0, 0.0], size: [2.0, 3.0, 0.0], uv: [186, 51] },
        ] },
    ],
};
