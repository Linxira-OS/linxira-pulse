use pulse_protocol::RendererEvent;
use serde::{Deserialize, Serialize};
use thiserror::Error;

#[cfg(feature = "graphics")]
pub mod graphics;
pub mod mesh;

const GLB_HEADER_LENGTH: usize = 12;
const GLB_CHUNK_HEADER_LENGTH: usize = 8;
const GLB_MAGIC: &[u8; 4] = b"glTF";
const GLB_JSON_CHUNK: u32 = 0x4E4F_534A;
const GLB_BINARY_CHUNK: u32 = 0x004E_4942;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct VrmMetadata {
    pub spec_version: String,
    pub name: Option<String>,
    pub authors: Vec<String>,
    pub generator: Option<String>,
    pub commercial_usage: Option<String>,
    pub allow_redistribution: Option<bool>,
    pub modification: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct VrmSceneManifest {
    pub metadata: VrmMetadata,
    pub nodes: Vec<NodeManifest>,
    pub meshes: Vec<MeshManifest>,
    pub materials: Vec<MaterialManifest>,
    pub textures: Vec<TextureManifest>,
    pub humanoid_bones: Vec<HumanoidBoneBinding>,
    pub expressions: Vec<ExpressionManifest>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct NodeManifest {
    pub name: Option<String>,
    pub mesh: Option<usize>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MeshManifest {
    pub name: Option<String>,
    pub primitives: Vec<PrimitiveManifest>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PrimitiveManifest {
    pub position_accessor: usize,
    pub normal_accessor: Option<usize>,
    pub texture_coordinate_accessor: Option<usize>,
    pub joint_accessor: Option<usize>,
    pub weight_accessor: Option<usize>,
    pub index_accessor: Option<usize>,
    pub material: Option<usize>,
    pub morph_target_count: usize,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct MaterialManifest {
    pub name: Option<String>,
    pub base_color_texture: Option<usize>,
    pub base_color_factor: [f64; 4],
    pub alpha_mode: String,
    pub double_sided: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TextureManifest {
    pub name: Option<String>,
    pub source: Option<usize>,
    pub sampler: Option<usize>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct HumanoidBoneBinding {
    pub bone: String,
    pub node: usize,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ExpressionManifest {
    pub name: String,
    pub is_binary: bool,
    pub morph_target_binds: Vec<MorphTargetBinding>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct MorphTargetBinding {
    pub node: usize,
    pub index: usize,
    pub weight: f64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct GpuResourcePlan {
    pub binary_byte_length: usize,
    pub accessors: Vec<AccessorUpload>,
    pub images: Vec<EmbeddedImage>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AccessorUpload {
    pub accessor: usize,
    pub byte_offset: usize,
    pub byte_length: usize,
    pub byte_stride: usize,
    pub count: usize,
    pub component_type: u32,
    pub element_type: String,
    pub normalized: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct EmbeddedImage {
    pub image: usize,
    pub mime_type: String,
    pub byte_offset: usize,
    pub byte_length: usize,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct RendererSnapshot {
    pub visible: bool,
    pub emotion: Option<String>,
    pub emotion_intensity: f32,
    pub gaze_x: f32,
    pub gaze_y: f32,
    pub motion: Option<String>,
    pub expression: Option<String>,
    pub expression_weight: f32,
    pub speech_level: f32,
    pub active_utterance_id: Option<String>,
}

#[derive(Debug, Error)]
pub enum RendererError {
    #[error("renderer event JSON is invalid: {0}")]
    InvalidEvent(#[from] serde_json::Error),
    #[error("model is not a complete GLB container")]
    TruncatedGlb,
    #[error("model does not use the GLB magic header")]
    InvalidGlbMagic,
    #[error("unsupported GLB version {0}")]
    UnsupportedGlbVersion(u32),
    #[error("GLB does not contain a JSON chunk")]
    MissingJsonChunk,
    #[error("GLB JSON does not declare the VRMC_vrm extension")]
    MissingVrmExtension,
    #[error("VRM spec version is missing or unsupported")]
    UnsupportedVrmVersion,
    #[error("model is missing required {0}")]
    MissingField(&'static str),
    #[error("{kind} index {index} is outside the available count {count}")]
    InvalidIndex {
        kind: &'static str,
        index: usize,
        count: usize,
    },
    #[error("{0} must be finite and between 0 and 1")]
    InvalidUnitValue(&'static str),
    #[error("GLB does not contain an embedded binary chunk")]
    MissingBinaryChunk,
    #[error("unsupported model feature: {0}")]
    UnsupportedFeature(&'static str),
    #[error("{0} byte range is outside the embedded binary buffer")]
    InvalidByteRange(&'static str),
}

/// Inspects a GLB model and returns its public VRM 1.0 metadata.
///
/// The model location is intentionally not accepted or returned, so callers can
/// keep machine-specific paths inside the credential boundary.
///
/// # Errors
///
/// Returns an error for malformed GLB containers, invalid JSON or models that
/// do not declare a supported VRM 1.0 extension.
pub fn inspect_vrm_glb(bytes: &[u8]) -> Result<VrmMetadata, RendererError> {
    let parsed = parse_glb(bytes)?;
    inspect_vrm_document(&parsed.document)
}

/// Builds the validated scene manifest consumed by graphics backends.
///
/// # Errors
///
/// Returns an error when the GLB/VRM document is malformed, a required mesh
/// attribute is missing, or any node, accessor, material or texture reference
/// points outside its corresponding array.
pub fn load_vrm_scene(bytes: &[u8]) -> Result<VrmSceneManifest, RendererError> {
    let parsed = parse_glb(bytes)?;
    let document = parsed.document;
    let metadata = inspect_vrm_document(&document)?;
    let accessor_count = json_array(&document, "accessors").len();
    let image_count = json_array(&document, "images").len();
    let sampler_count = json_array(&document, "samplers").len();
    let material_values = json_array(&document, "materials");
    let texture_values = json_array(&document, "textures");
    let mesh_values = json_array(&document, "meshes");
    let node_values = json_array(&document, "nodes");

    let textures = texture_values
        .iter()
        .map(|texture| {
            let source = optional_index(texture, "source")?;
            validate_optional_index("image", source, image_count)?;
            let sampler = optional_index(texture, "sampler")?;
            validate_optional_index("sampler", sampler, sampler_count)?;
            Ok(TextureManifest {
                name: json_string(texture, "name"),
                source,
                sampler,
            })
        })
        .collect::<Result<Vec<_>, RendererError>>()?;

    let materials = material_values
        .iter()
        .map(|material| parse_material(material, texture_values.len()))
        .collect::<Result<Vec<_>, RendererError>>()?;
    let meshes = mesh_values
        .iter()
        .map(|mesh| parse_mesh(mesh, accessor_count, material_values.len()))
        .collect::<Result<Vec<_>, RendererError>>()?;
    let nodes = node_values
        .iter()
        .map(|node| {
            let mesh = optional_index(node, "mesh")?;
            validate_optional_index("mesh", mesh, mesh_values.len())?;
            Ok(NodeManifest {
                name: json_string(node, "name"),
                mesh,
            })
        })
        .collect::<Result<Vec<_>, RendererError>>()?;
    let vrm = document
        .pointer("/extensions/VRMC_vrm")
        .ok_or(RendererError::MissingVrmExtension)?;
    let humanoid_bones = parse_humanoid(vrm, node_values.len())?;
    let expressions = parse_expressions(vrm, &nodes, &meshes)?;

    Ok(VrmSceneManifest {
        metadata,
        nodes,
        meshes,
        materials,
        textures,
        humanoid_bones,
        expressions,
    })
}

/// Produces validated byte ranges for GPU buffer and texture uploads.
///
/// # Errors
///
/// Returns an error for unsupported external resources, sparse accessors,
/// unknown data formats, invalid strides or ranges outside the GLB binary chunk.
pub fn plan_gpu_resources(bytes: &[u8]) -> Result<GpuResourcePlan, RendererError> {
    let parsed = parse_glb(bytes)?;
    inspect_vrm_document(&parsed.document)?;
    let binary = parsed.binary.ok_or(RendererError::MissingBinaryChunk)?;
    let buffer_views = json_array(&parsed.document, "bufferViews");
    let accessors = json_array(&parsed.document, "accessors")
        .iter()
        .enumerate()
        .map(|(index, accessor)| plan_accessor(index, accessor, buffer_views, binary.len()))
        .collect::<Result<Vec<_>, RendererError>>()?;
    let images = json_array(&parsed.document, "images")
        .iter()
        .enumerate()
        .map(|(index, image)| plan_image(index, image, buffer_views, binary.len()))
        .collect::<Result<Vec<_>, RendererError>>()?;
    Ok(GpuResourcePlan {
        binary_byte_length: binary.len(),
        accessors,
        images,
    })
}

pub(crate) struct ParsedGlb<'a> {
    pub(crate) document: serde_json::Value,
    pub(crate) binary: Option<&'a [u8]>,
}

pub(crate) fn parse_glb(bytes: &[u8]) -> Result<ParsedGlb<'_>, RendererError> {
    if bytes.len() < GLB_HEADER_LENGTH {
        return Err(RendererError::TruncatedGlb);
    }
    if &bytes[..4] != GLB_MAGIC {
        return Err(RendererError::InvalidGlbMagic);
    }
    let version = read_u32(bytes, 4)?;
    if version != 2 {
        return Err(RendererError::UnsupportedGlbVersion(version));
    }
    let declared_length =
        usize::try_from(read_u32(bytes, 8)?).map_err(|_| RendererError::TruncatedGlb)?;
    if declared_length > bytes.len() || declared_length < GLB_HEADER_LENGTH {
        return Err(RendererError::TruncatedGlb);
    }

    let mut offset = GLB_HEADER_LENGTH;
    let mut document = None;
    let mut binary = None;
    while offset < declared_length {
        if offset + GLB_CHUNK_HEADER_LENGTH > declared_length {
            return Err(RendererError::TruncatedGlb);
        }
        let chunk_length =
            usize::try_from(read_u32(bytes, offset)?).map_err(|_| RendererError::TruncatedGlb)?;
        let chunk_type = read_u32(bytes, offset + 4)?;
        let content_start = offset + GLB_CHUNK_HEADER_LENGTH;
        let content_end = content_start
            .checked_add(chunk_length)
            .filter(|end| *end <= declared_length)
            .ok_or(RendererError::TruncatedGlb)?;
        if chunk_type == GLB_JSON_CHUNK {
            let json_bytes = &bytes[content_start..content_end];
            let trimmed_length = json_bytes
                .iter()
                .rposition(|byte| !matches!(byte, b' ' | 0))
                .map_or(0, |index| index + 1);
            document = Some(serde_json::from_slice(&json_bytes[..trimmed_length])?);
        } else if chunk_type == GLB_BINARY_CHUNK {
            binary = Some(&bytes[content_start..content_end]);
        }
        offset = content_end;
    }
    let document = document.ok_or(RendererError::MissingJsonChunk)?;
    Ok(ParsedGlb { document, binary })
}

fn plan_accessor(
    index: usize,
    accessor: &serde_json::Value,
    buffer_views: &[serde_json::Value],
    binary_length: usize,
) -> Result<AccessorUpload, RendererError> {
    if accessor.get("sparse").is_some() {
        return Err(RendererError::UnsupportedFeature("sparse accessor"));
    }
    let view_index = required_index(accessor, "bufferView", "accessor buffer view")?;
    validate_index("buffer view", view_index, buffer_views.len())?;
    let view = &buffer_views[view_index];
    validate_embedded_buffer(view)?;
    let view_offset = optional_usize(view, "byteOffset")?.unwrap_or(0);
    let view_length = required_usize(view, "byteLength", "buffer view byte length")?;
    validate_byte_range("buffer view", view_offset, view_length, binary_length)?;
    let accessor_offset = optional_usize(accessor, "byteOffset")?.unwrap_or(0);
    let count = required_usize(accessor, "count", "accessor count")?;
    let component_type = accessor
        .get("componentType")
        .and_then(serde_json::Value::as_u64)
        .and_then(|value| u32::try_from(value).ok())
        .ok_or(RendererError::MissingField("accessor component type"))?;
    let component_size = match component_type {
        5120 | 5121 => 1,
        5122 | 5123 => 2,
        5125 | 5126 => 4,
        _ => return Err(RendererError::UnsupportedFeature("accessor component type")),
    };
    let element_type = accessor
        .get("type")
        .and_then(serde_json::Value::as_str)
        .ok_or(RendererError::MissingField("accessor element type"))?;
    let component_count = match element_type {
        "SCALAR" => 1,
        "VEC2" => 2,
        "VEC3" => 3,
        "VEC4" | "MAT2" => 4,
        "MAT3" => 9,
        "MAT4" => 16,
        _ => return Err(RendererError::UnsupportedFeature("accessor element type")),
    };
    let element_size = component_size * component_count;
    let byte_stride = optional_usize(view, "byteStride")?.unwrap_or(element_size);
    if byte_stride < element_size {
        return Err(RendererError::InvalidByteRange("accessor stride"));
    }
    let byte_length = if count == 0 {
        0
    } else {
        byte_stride
            .checked_mul(count - 1)
            .and_then(|length| length.checked_add(element_size))
            .ok_or(RendererError::InvalidByteRange("accessor"))?
    };
    let byte_offset = view_offset
        .checked_add(accessor_offset)
        .ok_or(RendererError::InvalidByteRange("accessor"))?;
    let view_end = view_offset
        .checked_add(view_length)
        .ok_or(RendererError::InvalidByteRange("buffer view"))?;
    let accessor_end = byte_offset
        .checked_add(byte_length)
        .ok_or(RendererError::InvalidByteRange("accessor"))?;
    if accessor_end > view_end {
        return Err(RendererError::InvalidByteRange("accessor"));
    }
    validate_byte_range("accessor", byte_offset, byte_length, binary_length)?;
    Ok(AccessorUpload {
        accessor: index,
        byte_offset,
        byte_length,
        byte_stride,
        count,
        component_type,
        element_type: element_type.into(),
        normalized: accessor
            .get("normalized")
            .and_then(serde_json::Value::as_bool)
            .unwrap_or(false),
    })
}

fn plan_image(
    index: usize,
    image: &serde_json::Value,
    buffer_views: &[serde_json::Value],
    binary_length: usize,
) -> Result<EmbeddedImage, RendererError> {
    if image.get("uri").is_some() {
        return Err(RendererError::UnsupportedFeature("external image URI"));
    }
    let view_index = required_index(image, "bufferView", "image buffer view")?;
    validate_index("buffer view", view_index, buffer_views.len())?;
    let view = &buffer_views[view_index];
    validate_embedded_buffer(view)?;
    let byte_offset = optional_usize(view, "byteOffset")?.unwrap_or(0);
    let byte_length = required_usize(view, "byteLength", "image byte length")?;
    validate_byte_range("image", byte_offset, byte_length, binary_length)?;
    let mime_type = image
        .get("mimeType")
        .and_then(serde_json::Value::as_str)
        .filter(|mime| matches!(*mime, "image/png" | "image/jpeg"))
        .ok_or(RendererError::UnsupportedFeature("embedded image type"))?;
    Ok(EmbeddedImage {
        image: index,
        mime_type: mime_type.into(),
        byte_offset,
        byte_length,
    })
}

fn validate_embedded_buffer(view: &serde_json::Value) -> Result<(), RendererError> {
    let buffer = optional_usize(view, "buffer")?.unwrap_or(0);
    if buffer == 0 {
        Ok(())
    } else {
        Err(RendererError::UnsupportedFeature("external buffer"))
    }
}

fn validate_byte_range(
    kind: &'static str,
    offset: usize,
    length: usize,
    available: usize,
) -> Result<(), RendererError> {
    if offset
        .checked_add(length)
        .is_some_and(|end| end <= available)
    {
        Ok(())
    } else {
        Err(RendererError::InvalidByteRange(kind))
    }
}

fn inspect_vrm_document(document: &serde_json::Value) -> Result<VrmMetadata, RendererError> {
    let vrm = document
        .pointer("/extensions/VRMC_vrm")
        .ok_or(RendererError::MissingVrmExtension)?;
    let spec_version = vrm
        .get("specVersion")
        .and_then(serde_json::Value::as_str)
        .filter(|version| version.starts_with("1."))
        .ok_or(RendererError::UnsupportedVrmVersion)?;
    let meta = vrm.get("meta").unwrap_or(&serde_json::Value::Null);
    let authors = meta
        .get("authors")
        .and_then(serde_json::Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(serde_json::Value::as_str)
        .map(str::to_owned)
        .collect();
    Ok(VrmMetadata {
        spec_version: spec_version.to_owned(),
        name: json_string(meta, "name"),
        authors,
        generator: document
            .pointer("/asset/generator")
            .and_then(serde_json::Value::as_str)
            .map(str::to_owned),
        commercial_usage: json_string(meta, "commercialUsage"),
        allow_redistribution: meta
            .get("allowRedistribution")
            .and_then(serde_json::Value::as_bool),
        modification: json_string(meta, "modification"),
    })
}

fn parse_material(
    material: &serde_json::Value,
    texture_count: usize,
) -> Result<MaterialManifest, RendererError> {
    let base_color_texture = material
        .pointer("/pbrMetallicRoughness/baseColorTexture/index")
        .map(value_index)
        .transpose()?;
    validate_optional_index("texture", base_color_texture, texture_count)?;
    let mut base_color_factor = [1.0; 4];
    if let Some(values) = material
        .pointer("/pbrMetallicRoughness/baseColorFactor")
        .and_then(serde_json::Value::as_array)
        .filter(|values| values.len() == 4)
    {
        for (target, value) in base_color_factor.iter_mut().zip(values) {
            *target = value.as_f64().unwrap_or(1.0);
            validate_unit_value("base color factor", *target)?;
        }
    }
    Ok(MaterialManifest {
        name: json_string(material, "name"),
        base_color_texture,
        base_color_factor,
        alpha_mode: json_string(material, "alphaMode").unwrap_or_else(|| "OPAQUE".into()),
        double_sided: material
            .get("doubleSided")
            .and_then(serde_json::Value::as_bool)
            .unwrap_or(false),
    })
}

fn parse_mesh(
    mesh: &serde_json::Value,
    accessor_count: usize,
    material_count: usize,
) -> Result<MeshManifest, RendererError> {
    let primitive_values = mesh
        .get("primitives")
        .and_then(serde_json::Value::as_array)
        .ok_or(RendererError::MissingField("mesh primitives"))?;
    let primitives = primitive_values
        .iter()
        .map(|primitive| {
            let position_accessor = primitive
                .pointer("/attributes/POSITION")
                .ok_or(RendererError::MissingField("POSITION accessor"))
                .and_then(value_index)?;
            validate_index("accessor", position_accessor, accessor_count)?;
            let normal_accessor = optional_pointer_index(primitive, "/attributes/NORMAL")?;
            let texture_coordinate_accessor =
                optional_pointer_index(primitive, "/attributes/TEXCOORD_0")?;
            let joint_accessor = optional_pointer_index(primitive, "/attributes/JOINTS_0")?;
            let weight_accessor = optional_pointer_index(primitive, "/attributes/WEIGHTS_0")?;
            let index_accessor = optional_index(primitive, "indices")?;
            for accessor in [
                normal_accessor,
                texture_coordinate_accessor,
                joint_accessor,
                weight_accessor,
                index_accessor,
            ] {
                validate_optional_index("accessor", accessor, accessor_count)?;
            }
            let material = optional_index(primitive, "material")?;
            validate_optional_index("material", material, material_count)?;
            Ok(PrimitiveManifest {
                position_accessor,
                normal_accessor,
                texture_coordinate_accessor,
                joint_accessor,
                weight_accessor,
                index_accessor,
                material,
                morph_target_count: primitive
                    .get("targets")
                    .and_then(serde_json::Value::as_array)
                    .map_or(0, Vec::len),
            })
        })
        .collect::<Result<Vec<_>, RendererError>>()?;
    Ok(MeshManifest {
        name: json_string(mesh, "name"),
        primitives,
    })
}

fn parse_humanoid(
    vrm: &serde_json::Value,
    node_count: usize,
) -> Result<Vec<HumanoidBoneBinding>, RendererError> {
    let Some(bones) = vrm
        .pointer("/humanoid/humanBones")
        .and_then(serde_json::Value::as_object)
    else {
        return Ok(Vec::new());
    };
    bones
        .iter()
        .map(|(bone, binding)| {
            let node = binding
                .get("node")
                .ok_or(RendererError::MissingField("humanoid bone node"))
                .and_then(value_index)?;
            validate_index("node", node, node_count)?;
            Ok(HumanoidBoneBinding {
                bone: bone.clone(),
                node,
            })
        })
        .collect()
}

fn parse_expressions(
    vrm: &serde_json::Value,
    nodes: &[NodeManifest],
    meshes: &[MeshManifest],
) -> Result<Vec<ExpressionManifest>, RendererError> {
    let mut expressions = Vec::new();
    for group_name in ["preset", "custom"] {
        let Some(group) = vrm
            .pointer(&format!("/expressions/{group_name}"))
            .and_then(serde_json::Value::as_object)
        else {
            continue;
        };
        for (name, expression) in group {
            let binds = expression
                .get("morphTargetBinds")
                .and_then(serde_json::Value::as_array)
                .into_iter()
                .flatten()
                .map(|binding| {
                    let node = required_index(binding, "node", "expression node")?;
                    validate_index("node", node, nodes.len())?;
                    let index = required_index(binding, "index", "morph target index")?;
                    let mesh = nodes[node]
                        .mesh
                        .ok_or(RendererError::MissingField("expression node mesh"))?;
                    let target_count = meshes[mesh]
                        .primitives
                        .iter()
                        .map(|primitive| primitive.morph_target_count)
                        .max()
                        .unwrap_or(0);
                    validate_index("morph target", index, target_count)?;
                    let weight = binding
                        .get("weight")
                        .and_then(serde_json::Value::as_f64)
                        .unwrap_or(1.0);
                    validate_unit_value("morph target weight", weight)?;
                    Ok(MorphTargetBinding {
                        node,
                        index,
                        weight,
                    })
                })
                .collect::<Result<Vec<_>, RendererError>>()?;
            expressions.push(ExpressionManifest {
                name: name.clone(),
                is_binary: expression
                    .get("isBinary")
                    .and_then(serde_json::Value::as_bool)
                    .unwrap_or(false),
                morph_target_binds: binds,
            });
        }
    }
    Ok(expressions)
}

fn json_array<'a>(document: &'a serde_json::Value, key: &str) -> &'a Vec<serde_json::Value> {
    static EMPTY: Vec<serde_json::Value> = Vec::new();
    document
        .get(key)
        .and_then(serde_json::Value::as_array)
        .unwrap_or(&EMPTY)
}

fn required_index(
    value: &serde_json::Value,
    key: &str,
    field: &'static str,
) -> Result<usize, RendererError> {
    value
        .get(key)
        .ok_or(RendererError::MissingField(field))
        .and_then(value_index)
}

fn optional_index(value: &serde_json::Value, key: &str) -> Result<Option<usize>, RendererError> {
    value.get(key).map(value_index).transpose()
}

fn required_usize(
    value: &serde_json::Value,
    key: &str,
    field: &'static str,
) -> Result<usize, RendererError> {
    value
        .get(key)
        .ok_or(RendererError::MissingField(field))
        .and_then(value_index)
}

fn optional_usize(value: &serde_json::Value, key: &str) -> Result<Option<usize>, RendererError> {
    value.get(key).map(value_index).transpose()
}

fn optional_pointer_index(
    value: &serde_json::Value,
    pointer: &str,
) -> Result<Option<usize>, RendererError> {
    value.pointer(pointer).map(value_index).transpose()
}

fn value_index(value: &serde_json::Value) -> Result<usize, RendererError> {
    value
        .as_u64()
        .and_then(|index| usize::try_from(index).ok())
        .ok_or(RendererError::MissingField("non-negative integer index"))
}

fn validate_optional_index(
    kind: &'static str,
    index: Option<usize>,
    count: usize,
) -> Result<(), RendererError> {
    index.map_or(Ok(()), |index| validate_index(kind, index, count))
}

fn validate_index(kind: &'static str, index: usize, count: usize) -> Result<(), RendererError> {
    if index < count {
        Ok(())
    } else {
        Err(RendererError::InvalidIndex { kind, index, count })
    }
}

fn validate_unit_value(kind: &'static str, value: f64) -> Result<(), RendererError> {
    if value.is_finite() && (0.0..=1.0).contains(&value) {
        Ok(())
    } else {
        Err(RendererError::InvalidUnitValue(kind))
    }
}

fn json_string(value: &serde_json::Value, key: &str) -> Option<String> {
    value
        .get(key)
        .and_then(serde_json::Value::as_str)
        .map(str::to_owned)
}

fn read_u32(bytes: &[u8], offset: usize) -> Result<u32, RendererError> {
    let value = bytes
        .get(offset..offset + 4)
        .ok_or(RendererError::TruncatedGlb)?;
    Ok(u32::from_le_bytes(
        value.try_into().map_err(|_| RendererError::TruncatedGlb)?,
    ))
}

impl RendererSnapshot {
    pub fn apply(&mut self, event: RendererEvent) {
        match event {
            RendererEvent::SpeechStarted { utterance_id } => {
                self.active_utterance_id = Some(utterance_id);
                self.speech_level = 0.0;
            }
            RendererEvent::SpeechLevel { level, .. } => self.speech_level = level,
            RendererEvent::SpeechEnded { utterance_id } => {
                if self.active_utterance_id.as_deref() == Some(utterance_id.as_str()) {
                    self.active_utterance_id = None;
                    self.speech_level = 0.0;
                }
            }
            RendererEvent::EmotionChanged { emotion, intensity } => {
                self.emotion = Some(emotion);
                self.emotion_intensity = intensity;
            }
            RendererEvent::GazeChanged { x, y, .. } => {
                self.gaze_x = x;
                self.gaze_y = y;
            }
            RendererEvent::MotionRequested { motion, .. } => self.motion = Some(motion),
            RendererEvent::ExpressionRequested { expression, weight } => {
                self.expression = Some(expression);
                self.expression_weight = weight;
            }
            RendererEvent::VisibilityChanged { visible } => self.visible = visible,
        }
    }

    /// Applies one renderer-neutral event encoded as JSON.
    ///
    /// # Errors
    ///
    /// Returns an error when the input is not a valid `RendererEvent`.
    pub fn apply_json(&mut self, input: &str) -> Result<(), RendererError> {
        let event = serde_json::from_str(input)?;
        self.apply(event);
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::{
        RendererError, RendererSnapshot, inspect_vrm_glb, load_vrm_scene, plan_gpu_resources,
    };

    fn glb_with_json(document: &str) -> Vec<u8> {
        let mut json = document.as_bytes().to_vec();
        while !json.len().is_multiple_of(4) {
            json.push(b' ');
        }
        let length = 12 + 8 + json.len();
        let mut glb = Vec::with_capacity(length);
        glb.extend_from_slice(b"glTF");
        glb.extend_from_slice(&2_u32.to_le_bytes());
        glb.extend_from_slice(
            &u32::try_from(length)
                .expect("test GLB should fit")
                .to_le_bytes(),
        );
        glb.extend_from_slice(
            &u32::try_from(json.len())
                .expect("test JSON should fit")
                .to_le_bytes(),
        );
        glb.extend_from_slice(&0x4E4F_534A_u32.to_le_bytes());
        glb.extend_from_slice(&json);
        glb
    }

    fn glb_with_json_and_binary(document: &str, binary: &[u8]) -> Vec<u8> {
        let mut json = document.as_bytes().to_vec();
        while !json.len().is_multiple_of(4) {
            json.push(b' ');
        }
        let mut binary = binary.to_vec();
        while !binary.len().is_multiple_of(4) {
            binary.push(0);
        }
        let length = 12 + 8 + json.len() + 8 + binary.len();
        let mut glb = Vec::with_capacity(length);
        glb.extend_from_slice(b"glTF");
        glb.extend_from_slice(&2_u32.to_le_bytes());
        glb.extend_from_slice(
            &u32::try_from(length)
                .expect("test GLB should fit")
                .to_le_bytes(),
        );
        glb.extend_from_slice(
            &u32::try_from(json.len())
                .expect("test JSON should fit")
                .to_le_bytes(),
        );
        glb.extend_from_slice(&0x4E4F_534A_u32.to_le_bytes());
        glb.extend_from_slice(&json);
        glb.extend_from_slice(
            &u32::try_from(binary.len())
                .expect("test binary should fit")
                .to_le_bytes(),
        );
        glb.extend_from_slice(&0x004E_4942_u32.to_le_bytes());
        glb.extend_from_slice(&binary);
        glb
    }

    #[test]
    fn applies_events_without_renderer_specific_state() {
        let mut snapshot = RendererSnapshot::default();
        snapshot
            .apply_json(
                r#"{"type":"emotion_changed","payload":{"emotion":"happy","intensity":0.8}}"#,
            )
            .expect("event should parse");
        snapshot
            .apply_json(
                r#"{"type":"gaze_changed","payload":{"x":-0.25,"y":0.5,"duration_ms":200}}"#,
            )
            .expect("event should parse");

        assert_eq!(snapshot.emotion.as_deref(), Some("happy"));
        assert!((snapshot.emotion_intensity - 0.8).abs() < f32::EPSILON);
        assert!((snapshot.gaze_x + 0.25).abs() < f32::EPSILON);
        assert!((snapshot.gaze_y - 0.5).abs() < f32::EPSILON);
    }

    #[test]
    fn inspects_vrm_one_metadata_without_exposing_a_path() {
        let glb = glb_with_json(
            r#"{"asset":{"version":"2.0","generator":"VRoid Studio-2.4.1"},"extensions":{"VRMC_vrm":{"specVersion":"1.0","meta":{"name":"Lumi","authors":["Linxira"],"commercialUsage":"personalNonProfit","allowRedistribution":false,"modification":"prohibited"}}}}"#,
        );
        let metadata = inspect_vrm_glb(&glb).expect("VRM should be recognized");
        assert_eq!(metadata.spec_version, "1.0");
        assert_eq!(metadata.name.as_deref(), Some("Lumi"));
        assert_eq!(metadata.authors, ["Linxira"]);
        assert_eq!(metadata.generator.as_deref(), Some("VRoid Studio-2.4.1"));
        assert_eq!(metadata.allow_redistribution, Some(false));
        assert!(
            !serde_json::to_string(&metadata)
                .expect("metadata should serialize")
                .contains("F:\\")
        );
    }

    #[test]
    fn rejects_plain_gltf_without_vrm_extension() {
        let glb = glb_with_json(r#"{"asset":{"version":"2.0"}}"#);
        assert!(matches!(
            inspect_vrm_glb(&glb),
            Err(RendererError::MissingVrmExtension)
        ));
    }

    #[test]
    fn loads_mesh_material_humanoid_and_expression_manifest() {
        let glb = glb_with_json(
            r#"{
                "asset":{"version":"2.0"},
                "accessors":[{},{},{},{},{},{}],
                "images":[{}],
                "samplers":[{}],
                "textures":[{"name":"Face","source":0,"sampler":0}],
                "materials":[{"name":"Skin","pbrMetallicRoughness":{"baseColorTexture":{"index":0},"baseColorFactor":[1.0,0.8,0.7,1.0]},"doubleSided":true}],
                "meshes":[{"name":"Body","primitives":[{"attributes":{"POSITION":0,"NORMAL":1,"JOINTS_0":2,"WEIGHTS_0":3},"indices":4,"material":0,"targets":[{"POSITION":5}]}]}],
                "nodes":[{"name":"Head","mesh":0}],
                "extensions":{"VRMC_vrm":{"specVersion":"1.0","meta":{"name":"Lumi","authors":["Linxira"]},"humanoid":{"humanBones":{"head":{"node":0}}},"expressions":{"preset":{"happy":{"isBinary":false,"morphTargetBinds":[{"node":0,"index":0,"weight":0.75}]}}}}}
            }"#,
        );
        let scene = load_vrm_scene(&glb).expect("scene should be valid");
        assert_eq!(scene.meshes[0].primitives[0].position_accessor, 0);
        assert_eq!(scene.materials[0].base_color_texture, Some(0));
        assert_eq!(scene.humanoid_bones[0].bone, "head");
        assert_eq!(scene.humanoid_bones[0].node, 0);
        assert_eq!(scene.expressions[0].name, "happy");
        assert_eq!(scene.expressions[0].morph_target_binds[0].index, 0);
    }

    #[test]
    fn rejects_out_of_range_scene_references() {
        let glb = glb_with_json(
            r#"{"asset":{"version":"2.0"},"accessors":[{}],"meshes":[{"primitives":[{"attributes":{"POSITION":4}}]}],"extensions":{"VRMC_vrm":{"specVersion":"1.0"}}}"#,
        );
        assert!(matches!(
            load_vrm_scene(&glb),
            Err(RendererError::InvalidIndex {
                kind: "accessor",
                index: 4,
                count: 1
            })
        ));
    }

    #[test]
    fn rejects_expression_bindings_outside_mesh_targets() {
        let glb = glb_with_json(
            r#"{"asset":{"version":"2.0"},"accessors":[{}],"meshes":[{"primitives":[{"attributes":{"POSITION":0},"targets":[]}]}],"nodes":[{"mesh":0}],"extensions":{"VRMC_vrm":{"specVersion":"1.0","expressions":{"custom":{"bad":{"morphTargetBinds":[{"node":0,"index":0,"weight":1.0}]}}}}}}"#,
        );
        assert!(matches!(
            load_vrm_scene(&glb),
            Err(RendererError::InvalidIndex {
                kind: "morph target",
                index: 0,
                count: 0
            })
        ));
    }

    #[test]
    fn plans_interleaved_accessors_and_embedded_images() {
        let glb = glb_with_json_and_binary(
            r#"{
                "asset":{"version":"2.0"},
                "bufferViews":[
                    {"buffer":0,"byteOffset":4,"byteLength":32,"byteStride":16},
                    {"buffer":0,"byteOffset":36,"byteLength":8}
                ],
                "accessors":[{"bufferView":0,"componentType":5126,"count":2,"type":"VEC3"}],
                "images":[{"bufferView":1,"mimeType":"image/png"}],
                "extensions":{"VRMC_vrm":{"specVersion":"1.0"}}
            }"#,
            &[0; 44],
        );
        let plan = plan_gpu_resources(&glb).expect("resources should be valid");
        assert_eq!(plan.binary_byte_length, 44);
        assert_eq!(plan.accessors[0].byte_offset, 4);
        assert_eq!(plan.accessors[0].byte_length, 28);
        assert_eq!(plan.accessors[0].byte_stride, 16);
        assert_eq!(plan.images[0].byte_offset, 36);
        assert_eq!(plan.images[0].byte_length, 8);
    }

    #[test]
    fn rejects_accessor_ranges_outside_their_buffer_view() {
        let glb = glb_with_json_and_binary(
            r#"{
                "asset":{"version":"2.0"},
                "bufferViews":[{"buffer":0,"byteOffset":0,"byteLength":12}],
                "accessors":[{"bufferView":0,"componentType":5126,"count":2,"type":"VEC3"}],
                "extensions":{"VRMC_vrm":{"specVersion":"1.0"}}
            }"#,
            &[0; 24],
        );
        assert!(matches!(
            plan_gpu_resources(&glb),
            Err(RendererError::InvalidByteRange("accessor"))
        ));
    }
}
