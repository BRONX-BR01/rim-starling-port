//! Rigs de modelo (formato proprio do Rim) e a conversao para `ModelPart`.
//!
//! Cada rig e uma lista de partes ordenada (pai antes do filho). `pivot` e relativo ao pivo do pai,
//! `origin` dos cubos e relativo ao pivo da propria parte, `rotation` em graus, `uv` e o canto da
//! textura (formato de caixa do Minecraft). Unidades: texels (16 por bloco), +y para baixo.

use mod_api::{CubeListBuilder, LayerDefinition, MeshDefinition, ModelPart, PartId, PartPose};
use std::collections::HashMap;

pub struct Cube {
    pub origin: [f32; 3],
    pub size: [f32; 3],
    pub uv: [i32; 2],
}

pub struct Part {
    pub name: &'static str,
    pub parent: &'static str,
    pub pivot: [f32; 3],
    pub rotation: [f32; 3],
    pub cubes: &'static [Cube],
}

pub struct Rig {
    pub texture: [u32; 2],
    pub detail: f32,
    pub parts: &'static [Part],
}

pub struct KaijuStats {
    pub id: &'static str,
    pub width: f32,
    pub height: f32,
    pub model_scale: f32,
    pub health: f32,
    pub speed: f32,
    pub damage: f32,
    pub armor: f32,
    pub category: &'static str,
}

pub struct JaegerStats {
    pub id: &'static str,
    pub mark: u32,
    pub health: f32,
    pub armor: f32,
    pub speed: f32,
    pub punch: f32,
    pub max_energy: f32,
    pub width: f32,
    pub height: f32,
    pub model_scale: f32,
    pub reactor_color: u32,
}

impl Rig {
    /// Monta a arvore de partes e assa o modelo. Partes sem pai conhecido ficam sob a raiz.
    pub fn bake(&self) -> ModelPart {
        let mut mesh = MeshDefinition::new();
        let mut ids: HashMap<&str, PartId> = HashMap::new();
        ids.insert("root", mesh.root());
        for part in self.parts {
            let parent = ids.get(part.parent).copied().unwrap_or_else(|| mesh.root());
            let mut cubes = CubeListBuilder::create();
            for c in part.cubes {
                cubes = cubes.tex_offs(c.uv[0], c.uv[1]).add_box(c.origin, c.size);
            }
            let pose = PartPose::offset_and_rotation(
                part.pivot[0],
                part.pivot[1],
                part.pivot[2],
                part.rotation[0].to_radians(),
                part.rotation[1].to_radians(),
                part.rotation[2].to_radians(),
            );
            let id = mesh.add_or_replace_child(parent, part.name, cubes, pose);
            ids.insert(part.name, id);
        }
        LayerDefinition::create(mesh, self.texture[0], self.texture[1]).bake_root()
    }

    /// Assa so a parte `name` e o que pende dela, com a parte no lugar da raiz (`resetPose` e
    /// `setPos(0, 0, 0)`: fica a rotacao de descanso). Para o pedaco cortado (`GiantLimbEntity`).
    pub fn bake_from(&self, name: &str) -> Option<ModelPart> {
        self.parts.iter().find(|p| p.name == name)?;
        let mut mesh = MeshDefinition::new();
        let mut ids: HashMap<&str, PartId> = HashMap::new();
        for part in self.parts {
            let top = part.name == name;
            let parent = if top { mesh.root() } else if let Some(id) = ids.get(part.parent) { *id } else { continue };
            let mut cubes = CubeListBuilder::create();
            for c in part.cubes {
                cubes = cubes.tex_offs(c.uv[0], c.uv[1]).add_box(c.origin, c.size);
            }
            let pivot = if top { [0.0; 3] } else { part.pivot };
            let pose = PartPose::offset_and_rotation(
                pivot[0],
                pivot[1],
                pivot[2],
                part.rotation[0].to_radians(),
                part.rotation[1].to_radians(),
                part.rotation[2].to_radians(),
            );
            let id = mesh.add_or_replace_child(parent, part.name, cubes, pose);
            ids.insert(part.name, id);
        }
        Some(LayerDefinition::create(mesh, self.texture[0], self.texture[1]).bake_root())
    }
}

/// Acha uma parte pelo nome em toda a arvore.
pub fn find_mut<'a>(root: &'a mut ModelPart, name: &str) -> Option<&'a mut ModelPart> {
    if root.get_child(name).is_some() {
        return root.get_child_mut(name);
    }
    for (_, child) in root.children_mut() {
        if let Some(found) = find_mut(child, name) {
            return Some(found);
        }
    }
    None
}
