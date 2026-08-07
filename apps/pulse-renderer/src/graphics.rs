use std::sync::{Arc, mpsc};

use thiserror::Error;
use winit::{
    application::ApplicationHandler,
    event::WindowEvent,
    event_loop::{ActiveEventLoop, EventLoop},
    window::{Window, WindowAttributes, WindowId},
};

const SHADER: &str = r"
struct VertexOutput {
    @builtin(position) position: vec4<f32>,
    @location(0) color: vec3<f32>,
}

@vertex
fn vertex_main(@builtin(vertex_index) index: u32) -> VertexOutput {
    var positions = array<vec2<f32>, 3>(
        vec2<f32>(0.0, 0.72),
        vec2<f32>(-0.66, -0.58),
        vec2<f32>(0.66, -0.58),
    );
    var colors = array<vec3<f32>, 3>(
        vec3<f32>(0.96, 0.31, 0.26),
        vec3<f32>(0.16, 0.72, 0.48),
        vec3<f32>(0.18, 0.42, 0.92),
    );
    var output: VertexOutput;
    output.position = vec4<f32>(positions[index], 0.0, 1.0);
    output.color = colors[index];
    return output;
}

@fragment
fn fragment_main(input: VertexOutput) -> @location(0) vec4<f32> {
    return vec4<f32>(input.color, 1.0);
}
";

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OffscreenFrame {
    pub width: u32,
    pub height: u32,
    pub colored_pixels: usize,
}

#[derive(Debug, Error)]
pub enum GraphicsError {
    #[error("no compatible graphics adapter is available")]
    AdapterUnavailable,
    #[error("graphics device creation failed: {0}")]
    Device(String),
    #[error("GPU buffer mapping failed: {0}")]
    BufferMap(String),
    #[error("window creation failed: {0}")]
    Window(String),
    #[error("surface creation failed: {0}")]
    Surface(String),
}

/// Renders a deterministic frame and reads it back without creating a window.
///
/// # Errors
///
/// Returns an error when no adapter is available, device creation fails or the
/// rendered texture cannot be mapped back to the CPU.
pub async fn render_offscreen(width: u32, height: u32) -> Result<OffscreenFrame, GraphicsError> {
    let instance = wgpu::Instance::new(&wgpu::InstanceDescriptor::default());
    let adapter = instance
        .request_adapter(&wgpu::RequestAdapterOptions::default())
        .await
        .map_err(|_| GraphicsError::AdapterUnavailable)?;
    let (device, queue) = adapter
        .request_device(&wgpu::DeviceDescriptor::default())
        .await
        .map_err(|error| GraphicsError::Device(error.to_string()))?;
    let format = wgpu::TextureFormat::Rgba8Unorm;
    let texture = device.create_texture(&wgpu::TextureDescriptor {
        label: Some("pulse offscreen target"),
        size: wgpu::Extent3d {
            width,
            height,
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
        view_formats: &[],
    });
    let view = texture.create_view(&wgpu::TextureViewDescriptor::default());
    let pipeline = create_pipeline(&device, format);
    let bytes_per_pixel = 4_u32;
    let unpadded_bytes_per_row = width * bytes_per_pixel;
    let padded_bytes_per_row = unpadded_bytes_per_row.div_ceil(256) * 256;
    let output_size = u64::from(padded_bytes_per_row) * u64::from(height);
    let output = device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("pulse offscreen readback"),
        size: output_size,
        usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
        mapped_at_creation: false,
    });
    let mut encoder = device.create_command_encoder(&wgpu::CommandEncoderDescriptor {
        label: Some("pulse offscreen encoder"),
    });
    render(&mut encoder, &view, &pipeline);
    encoder.copy_texture_to_buffer(
        texture.as_image_copy(),
        wgpu::TexelCopyBufferInfo {
            buffer: &output,
            layout: wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(padded_bytes_per_row),
                rows_per_image: Some(height),
            },
        },
        texture.size(),
    );
    queue.submit([encoder.finish()]);

    let slice = output.slice(..);
    let (sender, receiver) = mpsc::channel();
    slice.map_async(wgpu::MapMode::Read, move |result| {
        let _ = sender.send(result);
    });
    device
        .poll(wgpu::PollType::wait_indefinitely())
        .map_err(|error| GraphicsError::BufferMap(error.to_string()))?;
    receiver
        .recv()
        .map_err(|error| GraphicsError::BufferMap(error.to_string()))?
        .map_err(|error| GraphicsError::BufferMap(error.to_string()))?;
    let data = slice.get_mapped_range();
    let colored_pixels = data
        .chunks_exact(usize::try_from(padded_bytes_per_row).unwrap_or(usize::MAX))
        .take(usize::try_from(height).unwrap_or(0))
        .flat_map(|row| row[..usize::try_from(unpadded_bytes_per_row).unwrap_or(0)].chunks_exact(4))
        .filter(|pixel| pixel[0] > 40 || pixel[1] > 40 || pixel[2] > 40)
        .count();
    drop(data);
    output.unmap();
    Ok(OffscreenFrame {
        width,
        height,
        colored_pixels,
    })
}

/// Runs the native renderer window until the user closes it.
///
/// # Errors
///
/// Returns an error if the event loop, window, surface or graphics device cannot
/// be created.
pub fn run_window() -> Result<(), GraphicsError> {
    let event_loop = EventLoop::new().map_err(|error| GraphicsError::Window(error.to_string()))?;
    let mut app = WindowApplication::default();
    event_loop
        .run_app(&mut app)
        .map_err(|error| GraphicsError::Window(error.to_string()))?;
    app.error.map_or(Ok(()), Err)
}

fn create_pipeline(device: &wgpu::Device, format: wgpu::TextureFormat) -> wgpu::RenderPipeline {
    let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
        label: Some("pulse renderer shader"),
        source: wgpu::ShaderSource::Wgsl(SHADER.into()),
    });
    let layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
        label: Some("pulse renderer pipeline layout"),
        bind_group_layouts: &[],
        push_constant_ranges: &[],
    });
    device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: Some("pulse renderer pipeline"),
        layout: Some(&layout),
        vertex: wgpu::VertexState {
            module: &shader,
            entry_point: Some("vertex_main"),
            compilation_options: wgpu::PipelineCompilationOptions::default(),
            buffers: &[],
        },
        fragment: Some(wgpu::FragmentState {
            module: &shader,
            entry_point: Some("fragment_main"),
            compilation_options: wgpu::PipelineCompilationOptions::default(),
            targets: &[Some(wgpu::ColorTargetState {
                format,
                blend: Some(wgpu::BlendState::REPLACE),
                write_mask: wgpu::ColorWrites::ALL,
            })],
        }),
        primitive: wgpu::PrimitiveState::default(),
        depth_stencil: None,
        multisample: wgpu::MultisampleState::default(),
        multiview: None,
        cache: None,
    })
}

fn render(
    encoder: &mut wgpu::CommandEncoder,
    view: &wgpu::TextureView,
    pipeline: &wgpu::RenderPipeline,
) {
    let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
        label: Some("pulse renderer pass"),
        color_attachments: &[Some(wgpu::RenderPassColorAttachment {
            view,
            resolve_target: None,
            depth_slice: None,
            ops: wgpu::Operations {
                load: wgpu::LoadOp::Clear(wgpu::Color {
                    r: 0.025,
                    g: 0.035,
                    b: 0.045,
                    a: 1.0,
                }),
                store: wgpu::StoreOp::Store,
            },
        })],
        depth_stencil_attachment: None,
        timestamp_writes: None,
        occlusion_query_set: None,
    });
    pass.set_pipeline(pipeline);
    pass.draw(0..3, 0..1);
}

#[derive(Default)]
struct WindowApplication {
    state: Option<WindowState>,
    error: Option<GraphicsError>,
}

struct WindowState {
    window: Arc<Window>,
    surface: wgpu::Surface<'static>,
    device: wgpu::Device,
    queue: wgpu::Queue,
    config: wgpu::SurfaceConfiguration,
    pipeline: wgpu::RenderPipeline,
}

impl ApplicationHandler for WindowApplication {
    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        if self.state.is_some() || self.error.is_some() {
            return;
        }
        match pollster::block_on(WindowState::new(event_loop)) {
            Ok(state) => self.state = Some(state),
            Err(error) => {
                self.error = Some(error);
                event_loop.exit();
            }
        }
    }

    fn window_event(
        &mut self,
        event_loop: &ActiveEventLoop,
        window_id: WindowId,
        event: WindowEvent,
    ) {
        let Some(state) = self
            .state
            .as_mut()
            .filter(|state| state.window.id() == window_id)
        else {
            return;
        };
        match event {
            WindowEvent::CloseRequested => event_loop.exit(),
            WindowEvent::Resized(size) if size.width > 0 && size.height > 0 => {
                state.resize(size.width, size.height);
            }
            WindowEvent::RedrawRequested => {
                if let Err(error) = state.draw() {
                    self.error = Some(error);
                    event_loop.exit();
                } else {
                    state.window.request_redraw();
                }
            }
            _ => {}
        }
    }
}

impl WindowState {
    async fn new(event_loop: &ActiveEventLoop) -> Result<Self, GraphicsError> {
        let window = Arc::new(
            event_loop
                .create_window(
                    WindowAttributes::default()
                        .with_title("Linxira Pulse Renderer")
                        .with_inner_size(winit::dpi::LogicalSize::new(720, 720)),
                )
                .map_err(|error| GraphicsError::Window(error.to_string()))?,
        );
        let instance = wgpu::Instance::new(&wgpu::InstanceDescriptor::default());
        let surface = instance
            .create_surface(window.clone())
            .map_err(|error| GraphicsError::Surface(error.to_string()))?;
        let adapter = instance
            .request_adapter(&wgpu::RequestAdapterOptions {
                compatible_surface: Some(&surface),
                ..wgpu::RequestAdapterOptions::default()
            })
            .await
            .map_err(|_| GraphicsError::AdapterUnavailable)?;
        let (device, queue) = adapter
            .request_device(&wgpu::DeviceDescriptor::default())
            .await
            .map_err(|error| GraphicsError::Device(error.to_string()))?;
        let size = window.inner_size();
        let capabilities = surface.get_capabilities(&adapter);
        let format = capabilities
            .formats
            .iter()
            .copied()
            .find(wgpu::TextureFormat::is_srgb)
            .or_else(|| capabilities.formats.first().copied())
            .ok_or_else(|| GraphicsError::Surface("surface has no supported format".into()))?;
        let mut config = surface
            .get_default_config(&adapter, size.width.max(1), size.height.max(1))
            .ok_or_else(|| GraphicsError::Surface("surface configuration is unavailable".into()))?;
        config.format = format;
        surface.configure(&device, &config);
        let pipeline = create_pipeline(&device, format);
        window.request_redraw();
        Ok(Self {
            window,
            surface,
            device,
            queue,
            config,
            pipeline,
        })
    }

    fn resize(&mut self, width: u32, height: u32) {
        self.config.width = width;
        self.config.height = height;
        self.surface.configure(&self.device, &self.config);
    }

    fn draw(&mut self) -> Result<(), GraphicsError> {
        let frame = match self.surface.get_current_texture() {
            Ok(frame) => frame,
            Err(wgpu::SurfaceError::Lost | wgpu::SurfaceError::Outdated) => {
                self.surface.configure(&self.device, &self.config);
                return Ok(());
            }
            Err(wgpu::SurfaceError::Timeout) => return Ok(()),
            Err(error) => return Err(GraphicsError::Surface(error.to_string())),
        };
        let view = frame
            .texture
            .create_view(&wgpu::TextureViewDescriptor::default());
        let mut encoder = self
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor {
                label: Some("pulse window encoder"),
            });
        render(&mut encoder, &view, &self.pipeline);
        self.queue.submit([encoder.finish()]);
        frame.present();
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn shader_defines_vertex_and_fragment_entry_points() {
        assert!(super::SHADER.contains("fn vertex_main"));
        assert!(super::SHADER.contains("fn fragment_main"));
    }
}
