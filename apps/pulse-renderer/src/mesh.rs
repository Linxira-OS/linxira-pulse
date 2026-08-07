use crate::{RendererError, parse_glb};

#[derive(Debug, Clone, PartialEq, Default)]
pub struct MeshGeometry {
    pub meshes: Vec<PrimitiveGeometry>,
    pub draw_count: usize,
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct PrimitiveGeometry {
    pub label: String,
    pub material: Option<usize>,
    pub positions: Vec<[f32; 3]>,
    pub normals: Vec<[f32; 3]>,
    pub uvs: Vec<[f32; 2]>,
    pub joints: Vec<[u32; 4]>,
    pub weights: Vec<[f32; 4]>,
    pub indices: Vec<u32>,
    pub morph_target_count: usize,
}

/// Decodes every mesh referenced by a scene node into CPU-side geometry.
///
/// Only self-contained GLB data is accepted: every accessor must live inside
/// buffer 0 of the embedded binary chunk. Strided (interleaved) and packed
/// accessors are both supported; integer attributes are converted according to
/// the glTF `normalized` flag.
///
/// # Errors
///
/// Returns an error when the GLB/VRM document is malformed, an accessor uses an
/// unsupported format, or attribute counts disagree within one primitive.
pub fn build_mesh_geometry(bytes: &[u8]) -> Result<MeshGeometry, RendererError> {
    let parsed = parse_glb(bytes)?;
    let document = &parsed.document;
    let binary = parsed.binary.ok_or(RendererError::MissingBinaryChunk)?;
    if document.pointer("/extensions/VRMC_vrm").is_none() {
        return Err(RendererError::MissingVrmExtension);
    }
    let accessors = document
        .get("accessors")
        .and_then(serde_json::Value::as_array)
        .map_or(&[][..], |array| array.as_slice());
    let buffer_views = document
        .get("bufferViews")
        .and_then(serde_json::Value::as_array)
        .map_or(&[][..], |array| array.as_slice());
    let meshes = document
        .get("meshes")
        .and_then(serde_json::Value::as_array)
        .map_or(&[][..], |array| array.as_slice());
    let nodes = document
        .get("nodes")
        .and_then(serde_json::Value::as_array)
        .map_or(&[][..], |array| array.as_slice());

    let mut seen = vec![false; meshes.len()];
    let mut geometry = MeshGeometry::default();
    for node in nodes {
        let mesh_index = node
            .get("mesh")
            .and_then(serde_json::Value::as_u64)
            .and_then(|index| usize::try_from(index).ok());
        let Some(mesh_index) = mesh_index else {
            continue;
        };
        if mesh_index >= meshes.len() || seen[mesh_index] {
            continue;
        }
        seen[mesh_index] = true;
        let mesh = &meshes[mesh_index];
        let name = mesh
            .get("name")
            .and_then(serde_json::Value::as_str)
            .unwrap_or("mesh")
            .to_owned();
        let primitives = mesh
            .get("primitives")
            .and_then(serde_json::Value::as_array)
            .map_or(&[][..], |array| array.as_slice());
        for (primitive_index, primitive) in primitives.iter().enumerate() {
            geometry.meshes.push(decode_primitive(
                primitive,
                accessors,
                buffer_views,
                binary,
                &format!("{name}[{primitive_index}]"),
            )?);
            geometry.draw_count += 1;
        }
    }
    Ok(geometry)
}

fn decode_primitive(
    primitive: &serde_json::Value,
    accessors: &[serde_json::Value],
    buffer_views: &[serde_json::Value],
    binary: &[u8],
    label: &str,
) -> Result<PrimitiveGeometry, RendererError> {
    let position_accessor = primitive
        .pointer("/attributes/POSITION")
        .and_then(serde_json::Value::as_u64)
        .and_then(|index| usize::try_from(index).ok())
        .ok_or(RendererError::MissingField("POSITION accessor"))?;
    let positions = decode_float_3(
        accessor(position_accessor, accessors)?,
        buffer_views,
        binary,
    )?;
    let count = positions.len();
    let normals = match optional_attribute(primitive, "/attributes/NORMAL") {
        Some(index) => {
            let values = decode_float_3(accessor(index, accessors)?, buffer_views, binary)?;
            if values.len() != count {
                return Err(RendererError::InvalidIndex {
                    kind: "NORMAL count",
                    index: values.len(),
                    count,
                });
            }
            values
        }
        None => Vec::new(),
    };
    let uvs = match optional_attribute(primitive, "/attributes/TEXCOORD_0") {
        Some(index) => {
            let values = decode_float_2(accessor(index, accessors)?, buffer_views, binary)?;
            if values.len() != count {
                return Err(RendererError::InvalidIndex {
                    kind: "TEXCOORD_0 count",
                    index: values.len(),
                    count,
                });
            }
            values
        }
        None => Vec::new(),
    };
    let joints = match optional_attribute(primitive, "/attributes/JOINTS_0") {
        Some(index) => {
            let values = decode_joints(accessor(index, accessors)?, buffer_views, binary)?;
            if values.len() != count {
                return Err(RendererError::InvalidIndex {
                    kind: "JOINTS_0 count",
                    index: values.len(),
                    count,
                });
            }
            values
        }
        None => Vec::new(),
    };
    let weights = match optional_attribute(primitive, "/attributes/WEIGHTS_0") {
        Some(index) => {
            let values = decode_float_4(accessor(index, accessors)?, buffer_views, binary)?;
            if values.len() != count {
                return Err(RendererError::InvalidIndex {
                    kind: "WEIGHTS_0 count",
                    index: values.len(),
                    count,
                });
            }
            values
        }
        None => Vec::new(),
    };
    let indices = match optional_attribute(primitive, "indices") {
        Some(index) => decode_indices(accessor(index, accessors)?, buffer_views, binary)?,
        None => (0..count)
            .map(|index| u32::try_from(index).unwrap_or(0))
            .collect(),
    };
    let material = primitive
        .get("material")
        .and_then(serde_json::Value::as_u64)
        .and_then(|index| usize::try_from(index).ok());
    Ok(PrimitiveGeometry {
        label: label.to_owned(),
        material,
        positions,
        normals,
        uvs,
        joints,
        weights,
        indices,
        morph_target_count: primitive
            .get("targets")
            .and_then(serde_json::Value::as_array)
            .map_or(0, Vec::len),
    })
}

fn optional_attribute(value: &serde_json::Value, pointer: &str) -> Option<usize> {
    value
        .pointer(pointer)
        .and_then(serde_json::Value::as_u64)
        .and_then(|index| usize::try_from(index).ok())
}

fn accessor(
    index: usize,
    accessors: &[serde_json::Value],
) -> Result<&serde_json::Value, RendererError> {
    accessors.get(index).ok_or(RendererError::InvalidIndex {
        kind: "accessor",
        index,
        count: accessors.len(),
    })
}

fn decode_float_3(
    accessor: &serde_json::Value,
    buffer_views: &[serde_json::Value],
    binary: &[u8],
) -> Result<Vec<[f32; 3]>, RendererError> {
    decode_float_components(accessor, buffer_views, binary, 3)
}

fn decode_float_2(
    accessor: &serde_json::Value,
    buffer_views: &[serde_json::Value],
    binary: &[u8],
) -> Result<Vec<[f32; 2]>, RendererError> {
    decode_float_components(accessor, buffer_views, binary, 2)
}

fn decode_float_4(
    accessor: &serde_json::Value,
    buffer_views: &[serde_json::Value],
    binary: &[u8],
) -> Result<Vec<[f32; 4]>, RendererError> {
    decode_float_components(accessor, buffer_views, binary, 4)
}

fn decode_float_components<const N: usize>(
    accessor: &serde_json::Value,
    buffer_views: &[serde_json::Value],
    binary: &[u8],
    expected_components: usize,
) -> Result<Vec<[f32; N]>, RendererError> {
    let element_type = accessor
        .get("type")
        .and_then(serde_json::Value::as_str)
        .ok_or(RendererError::MissingField("accessor element type"))?;
    let components = match element_type {
        "SCALAR" => 1,
        "VEC2" => 2,
        "VEC3" => 3,
        "VEC4" | "MAT2" => 4,
        "MAT3" => 9,
        "MAT4" => 16,
        _ => return Err(RendererError::UnsupportedFeature("accessor element type")),
    };
    if components != expected_components {
        return Err(RendererError::InvalidIndex {
            kind: "accessor components",
            index: components,
            count: expected_components,
        });
    }
    let raw = decode_components(accessor, buffer_views, binary, components)?;
    Ok(raw
        .chunks_exact(components)
        .map(|element| {
            let mut out = [0.0; N];
            for (target, source) in out.iter_mut().zip(element) {
                *target = *source;
            }
            out
        })
        .collect())
}

fn decode_joints(
    accessor: &serde_json::Value,
    buffer_views: &[serde_json::Value],
    binary: &[u8],
) -> Result<Vec<[u32; 4]>, RendererError> {
    let raw = decode_components(accessor, buffer_views, binary, 4)?;
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let result = raw
        .chunks_exact(4)
        .map(|element| {
            let mut out = [0_u32; 4];
            for (target, source) in out.iter_mut().zip(element) {
                *target = *source as u32;
            }
            out
        })
        .collect();
    Ok(result)
}

fn decode_indices(
    accessor: &serde_json::Value,
    buffer_views: &[serde_json::Value],
    binary: &[u8],
) -> Result<Vec<u32>, RendererError> {
    let valid_type = accessor
        .get("type")
        .and_then(serde_json::Value::as_str)
        .is_some_and(|value| value == "SCALAR");
    if !valid_type {
        return Err(RendererError::UnsupportedFeature("index accessor type"));
    }
    let raw = decode_components(accessor, buffer_views, binary, 1)?;
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let result = raw.into_iter().map(|value| value as u32).collect();
    Ok(result)
}

fn decode_components(
    accessor: &serde_json::Value,
    buffer_views: &[serde_json::Value],
    binary: &[u8],
    components: usize,
) -> Result<Vec<f32>, RendererError> {
    let view_index = accessor
        .get("bufferView")
        .and_then(serde_json::Value::as_u64)
        .and_then(|index| usize::try_from(index).ok())
        .ok_or(RendererError::MissingField("accessor buffer view"))?;
    let view = buffer_views
        .get(view_index)
        .ok_or(RendererError::InvalidIndex {
            kind: "buffer view",
            index: view_index,
            count: buffer_views.len(),
        })?;
    if view
        .get("buffer")
        .and_then(serde_json::Value::as_u64)
        .unwrap_or(0)
        != 0
    {
        return Err(RendererError::UnsupportedFeature("external buffer"));
    }
    let view_offset = view
        .get("byteOffset")
        .and_then(serde_json::Value::as_u64)
        .and_then(|value| usize::try_from(value).ok())
        .unwrap_or(0);
    let view_length = view
        .get("byteLength")
        .and_then(serde_json::Value::as_u64)
        .and_then(|value| usize::try_from(value).ok())
        .ok_or(RendererError::MissingField("buffer view byte length"))?;
    if view_offset
        .checked_add(view_length)
        .is_none_or(|end| end > binary.len())
    {
        return Err(RendererError::InvalidByteRange("buffer view"));
    }
    let component_type = accessor
        .get("componentType")
        .and_then(serde_json::Value::as_u64)
        .and_then(|value| u32::try_from(value).ok())
        .ok_or(RendererError::MissingField("accessor component type"))?;
    let component = ComponentType::from_raw(component_type)
        .ok_or(RendererError::UnsupportedFeature("accessor component type"))?;
    let normalized = accessor
        .get("normalized")
        .and_then(serde_json::Value::as_bool)
        .unwrap_or(false);
    let element_size = component.size() * components;
    let stride = view
        .get("byteStride")
        .and_then(serde_json::Value::as_u64)
        .and_then(|value| usize::try_from(value).ok())
        .unwrap_or(element_size);
    if stride < element_size {
        return Err(RendererError::InvalidByteRange("accessor stride"));
    }
    let count = accessor
        .get("count")
        .and_then(serde_json::Value::as_u64)
        .and_then(|value| usize::try_from(value).ok())
        .ok_or(RendererError::MissingField("accessor count"))?;
    let accessor_offset = accessor
        .get("byteOffset")
        .and_then(serde_json::Value::as_u64)
        .and_then(|value| usize::try_from(value).ok())
        .unwrap_or(0);
    let base = view_offset
        .checked_add(accessor_offset)
        .ok_or(RendererError::InvalidByteRange("accessor"))?;
    let required_length = if count == 0 {
        0
    } else {
        stride
            .checked_mul(count - 1)
            .and_then(|length| length.checked_add(element_size))
            .ok_or(RendererError::InvalidByteRange("accessor"))?
    };
    if base
        .checked_add(required_length)
        .is_none_or(|end| end > binary.len())
    {
        return Err(RendererError::InvalidByteRange("accessor"));
    }
    let mut values = Vec::with_capacity(count.saturating_mul(components));
    for element_index in 0..count {
        let element_offset = base + element_index * stride;
        for component_index in 0..components {
            let component_offset = element_offset + component_index * component.size();
            let bytes = binary
                .get(component_offset..component_offset + component.size())
                .ok_or(RendererError::InvalidByteRange("accessor"))?;
            values.push(component.to_f32(bytes, normalized));
        }
    }
    Ok(values)
}

#[derive(Clone, Copy)]
enum ComponentType {
    SignedByte,
    UnsignedByte,
    SignedShort,
    UnsignedShort,
    UnsignedInt,
    Float,
}

impl ComponentType {
    fn from_raw(value: u32) -> Option<Self> {
        match value {
            5120 => Some(Self::SignedByte),
            5121 => Some(Self::UnsignedByte),
            5122 => Some(Self::SignedShort),
            5123 => Some(Self::UnsignedShort),
            5125 => Some(Self::UnsignedInt),
            5126 => Some(Self::Float),
            _ => None,
        }
    }

    fn size(self) -> usize {
        match self {
            Self::SignedByte | Self::UnsignedByte => 1,
            Self::SignedShort | Self::UnsignedShort => 2,
            Self::UnsignedInt | Self::Float => 4,
        }
    }

    fn to_f32(self, bytes: &[u8], normalized: bool) -> f32 {
        #[allow(clippy::cast_precision_loss)]
        let value = match self {
            Self::SignedByte => f32::from(bytes[0].cast_signed()),
            Self::UnsignedByte => f32::from(bytes[0]),
            Self::SignedShort => f32::from(i16::from_le_bytes([bytes[0], bytes[1]])),
            Self::UnsignedShort => f32::from(u16::from_le_bytes([bytes[0], bytes[1]])),
            Self::UnsignedInt => {
                u32::from_le_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]) as f32
            }
            Self::Float => f32::from_le_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]),
        };
        match self {
            Self::SignedByte if normalized => value / 127.0,
            Self::UnsignedByte if normalized => value / 255.0,
            Self::SignedShort if normalized => value / 32_767.0,
            Self::UnsignedShort if normalized => value / 65_535.0,
            Self::UnsignedInt if normalized => value / 4_294_967_295.0,
            _ => value,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::build_mesh_geometry;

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
    #[allow(clippy::float_cmp)]
    fn decodes_packed_positions_normals_and_indices() {
        let mut binary = Vec::new();
        for position in [[0.0_f32, 0.0, 0.0], [1.0, 0.0, 0.0], [0.0, 1.0, 0.0]] {
            for value in position {
                binary.extend_from_slice(&value.to_le_bytes());
            }
        }
        for _ in 0..3 {
            for value in [0.0_f32, 0.0, 1.0] {
                binary.extend_from_slice(&value.to_le_bytes());
            }
        }
        binary.extend_from_slice(&[0, 1, 2]);
        let glb = glb_with_json_and_binary(
            r#"{
                "asset":{"version":"2.0"},
                "buffers":[{"byteLength":0}],
                "bufferViews":[
                    {"buffer":0,"byteOffset":0,"byteLength":36},
                    {"buffer":0,"byteOffset":36,"byteLength":36},
                    {"buffer":0,"byteOffset":72,"byteLength":3}
                ],
                "accessors":[
                    {"bufferView":0,"componentType":5126,"count":3,"type":"VEC3"},
                    {"bufferView":1,"componentType":5126,"count":3,"type":"VEC3"},
                    {"bufferView":2,"componentType":5121,"count":3,"type":"SCALAR"}
                ],
                "meshes":[{"name":"Tri","primitives":[{"attributes":{"POSITION":0,"NORMAL":1},"indices":2}]}],
                "nodes":[{"mesh":0}],
                "extensions":{"VRMC_vrm":{"specVersion":"1.0"}}
            }"#,
            &binary,
        );
        let geometry = build_mesh_geometry(&glb).expect("geometry should decode");
        assert_eq!(geometry.draw_count, 1);
        let primitive = &geometry.meshes[0];
        assert_eq!(primitive.label, "Tri[0]");
        assert_eq!(
            primitive.positions,
            [[0.0, 0.0, 0.0], [1.0, 0.0, 0.0], [0.0, 1.0, 0.0]]
        );
        assert_eq!(primitive.normals[0], [0.0, 0.0, 1.0]);
        assert_eq!(primitive.indices, [0, 1, 2]);
    }

    #[test]
    #[allow(clippy::float_cmp)]
    fn decodes_interleaved_joints() {
        let mut binary = vec![0_u8; 44];
        for vertex in [0_u8, 1] {
            let base = usize::from(vertex) * 20;
            let floats = [f32::from(vertex), 1.0, 0.5];
            for (value_index, value) in floats.iter().enumerate() {
                let offset = base + value_index * 4;
                binary[offset..offset + 4].copy_from_slice(&value.to_le_bytes());
            }
            binary[base + 12] = vertex;
            binary[base + 13] = 255;
        }
        binary[40..44].copy_from_slice(&[0, 0, 1, 0]);
        let glb = glb_with_json_and_binary(
            r#"{
                "asset":{"version":"2.0"},
                "buffers":[{"byteLength":0}],
                "bufferViews":[
                    {"buffer":0,"byteOffset":0,"byteLength":40,"byteStride":20},
                    {"buffer":0,"byteOffset":40,"byteLength":4}
                ],
                "accessors":[
                    {"bufferView":0,"componentType":5126,"count":2,"type":"VEC3"},
                    {"bufferView":0,"byteOffset":12,"componentType":5121,"count":2,"type":"VEC4"},
                    {"bufferView":1,"componentType":5123,"count":2,"type":"SCALAR"}
                ],
                "meshes":[{"name":"Skin","primitives":[{"attributes":{"POSITION":0,"JOINTS_0":1},"indices":2}]}],
                "nodes":[{"mesh":0}],
                "extensions":{"VRMC_vrm":{"specVersion":"1.0"}}
            }"#,
            &binary,
        );
        let geometry = build_mesh_geometry(&glb).expect("geometry should decode");
        let primitive = &geometry.meshes[0];
        assert_eq!(primitive.positions, [[0.0, 1.0, 0.5], [1.0, 1.0, 0.5]]);
        assert_eq!(primitive.joints, [[0, 255, 0, 0], [1, 255, 0, 0]]);
        assert_eq!(primitive.indices, [0, 1]);
    }
}
