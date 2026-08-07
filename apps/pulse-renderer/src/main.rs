use std::io::Write;

use pulse_renderer::{
    RendererSnapshot, load_vrm_scene, mesh::build_mesh_geometry, plan_gpu_resources,
};
use tokio::io::{self, AsyncBufReadExt, BufReader};

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut arguments = std::env::args_os().skip(1);
    let command = arguments.next();
    if command.as_deref() == Some(std::ffi::OsStr::new("--window")) {
        pulse_renderer::graphics::run_window()?;
        return Ok(());
    }
    if command.as_deref() == Some(std::ffi::OsStr::new("--offscreen-check")) {
        let frame = pollster::block_on(pulse_renderer::graphics::render_offscreen(256, 256))?;
        write_json_line(&serde_json::json!({
            "type": "offscreen_check_completed",
            "width": frame.width,
            "height": frame.height,
            "colored_pixels": frame.colored_pixels,
        }))?;
        return Ok(());
    }
    if command.as_deref() == Some(std::ffi::OsStr::new("--model")) {
        let model_path = arguments.next().ok_or("--model requires a path")?;
        let bytes = std::fs::read(model_path)?;
        let scene = load_vrm_scene(&bytes)?;
        let resources = plan_gpu_resources(&bytes)?;
        let geometry = build_mesh_geometry(&bytes)?;
        let vertex_count = geometry
            .meshes
            .iter()
            .map(|primitive| primitive.positions.len())
            .sum::<usize>();
        let index_count = geometry
            .meshes
            .iter()
            .map(|primitive| primitive.indices.len())
            .sum::<usize>();
        let skinned_meshes = geometry
            .meshes
            .iter()
            .filter(|primitive| !primitive.joints.is_empty())
            .count();
        let loaded = serde_json::json!({
            "type": "model_loaded",
            "metadata": scene.metadata,
            "scene": {
                "nodes": scene.nodes.len(),
                "meshes": scene.meshes.len(),
                "materials": scene.materials.len(),
                "textures": scene.textures.len(),
                "humanoid_bones": scene.humanoid_bones.len(),
                "expressions": scene.expressions.len(),
                "accessors": resources.accessors.len(),
                "embedded_images": resources.images.len(),
                "binary_bytes": resources.binary_byte_length,
            },
            "geometry": {
                "draw_calls": geometry.draw_count,
                "decoded_vertices": vertex_count,
                "decoded_triangles": index_count / 3,
                "skinned_meshes": skinned_meshes,
            },
        });
        write_json_line(&loaded)?;
    }

    let stdin = io::stdin();
    let mut lines = BufReader::new(stdin).lines();
    let mut snapshot = RendererSnapshot {
        visible: true,
        ..RendererSnapshot::default()
    };

    while let Some(line) = lines.next_line().await? {
        if line.trim().is_empty() {
            continue;
        }
        if let Err(error) = snapshot.apply_json(&line) {
            eprintln!("{error}");
            continue;
        }
        write_json_line(&snapshot)?;
    }
    Ok(())
}

fn write_json_line(value: &impl serde::Serialize) -> Result<(), Box<dyn std::error::Error>> {
    let output = serde_json::to_string(value)?;
    std::io::stdout().write_all(output.as_bytes())?;
    std::io::stdout().write_all(b"\n")?;
    std::io::stdout().flush()?;
    Ok(())
}
