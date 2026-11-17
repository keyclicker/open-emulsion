//! The compute pipelines: one per shader in `shaders/`.
//!
//! Every pass has the same shape. Group 0 holds its buffers, then the
//! images it reads, then the image it writes; group 1 holds the strip
//! of rows the dispatch covers (see `common.wgsl`).

use emulsion_core::lut::Lut;
use emulsion_core::plan::EXPOSURE_FLOOR;
use emulsion_core::spectrum::BANDS;
use emulsion_core::upsample::{GRID, X_MAX, Y_MAX};

use crate::params::{ENCODING_GAMMA, ENCODING_LINEAR, ENCODING_SRGB};

/// Format of every image on the GPU. 32-bit float: the point is to
/// agree with the CPU reference.
pub const FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba32Float;

/// Side of a workgroup, pixels.
pub const WORKGROUP: u32 = 8;

/// A buffer a pass binds.
#[derive(Clone, Copy)]
pub enum Slot {
    /// The pass's `Params`.
    Uniform,
    /// A read-only array: a table, tap weights, a kernel.
    Table,
}

/// One compute pipeline and the layout of what it binds.
pub struct Pass {
    /// Shader name, for labels.
    pub name: &'static str,
    pub pipeline: wgpu::ComputePipeline,
    /// Group 0: buffers, input images, the output image.
    pub layout: wgpu::BindGroupLayout,
}

/// Every pass of the pipeline.
pub struct Passes {
    /// Group 1 of every pass: the strip uniform.
    pub strip: wgpu::BindGroupLayout,

    pub expose: Pass,
    pub blur: Pass,
    pub downsample: Pass,
    pub convolve: Pass,
    pub halate: Pass,
    pub develop: Pass,
    pub noise: Pass,
    pub grain: Pass,
    pub print: Pass,
}

impl Passes {
    /// Compile every shader.
    pub fn new(device: &wgpu::Device) -> Self {
        use Slot::{Table, Uniform};

        let strip =
            device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
                label: Some("strip"),
                entries: &[entry(0, buffer(Uniform))],
            });

        let pass = |name, body: &str, buffers: &[Slot], inputs| {
            Pass::new(device, &strip, name, body, buffers, inputs)
        };
        let with_lut =
            |body: &str| [include_str!("shaders/lut.wgsl"), body].concat();

        Self {
            expose: pass(
                "expose",
                include_str!("shaders/expose.wgsl"),
                &[Uniform, Table],
                1,
            ),
            blur: pass(
                "blur",
                include_str!("shaders/blur.wgsl"),
                &[Uniform, Table],
                2,
            ),
            downsample: pass(
                "downsample",
                include_str!("shaders/downsample.wgsl"),
                &[Uniform],
                1,
            ),
            convolve: pass(
                "convolve",
                include_str!("shaders/convolve.wgsl"),
                &[Uniform, Table],
                1,
            ),
            halate: pass(
                "halate",
                include_str!("shaders/halate.wgsl"),
                &[Uniform],
                2,
            ),
            develop: pass(
                "develop",
                &with_lut(include_str!("shaders/develop.wgsl")),
                &[Uniform, Table],
                2,
            ),
            noise: pass(
                "noise",
                include_str!("shaders/noise.wgsl"),
                &[Uniform],
                0,
            ),
            grain: pass(
                "grain",
                &with_lut(include_str!("shaders/grain.wgsl")),
                &[Uniform, Table],
                3,
            ),
            print: pass(
                "print",
                &with_lut(include_str!("shaders/print.wgsl")),
                &[Uniform, Table],
                2,
            ),

            strip,
        }
    }
}

impl Pass {
    /// Compile `body` behind the shared prelude. Group 0 binds
    /// `buffers`, then `inputs` images, then the output.
    fn new(
        device: &wgpu::Device,
        strip: &wgpu::BindGroupLayout,
        name: &'static str,
        body: &str,
        buffers: &[Slot],
        inputs: usize,
    ) -> Self {
        let source =
            [&constants(), include_str!("shaders/common.wgsl"), body].concat();
        let module =
            device.create_shader_module(wgpu::ShaderModuleDescriptor {
                label: Some(name),
                source: wgpu::ShaderSource::Wgsl(source.into()),
            });

        // Buffers, input images, the output image
        let types = buffers
            .iter()
            .map(|&slot| buffer(slot))
            .chain(std::iter::repeat_n(INPUT, inputs))
            .chain([OUTPUT]);
        let entries: Vec<_> = types
            .enumerate()
            .map(|(i, ty)| entry(i as u32, ty))
            .collect();

        let layout =
            device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
                label: Some(name),
                entries: &entries,
            });
        let pipeline_layout =
            device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                label: Some(name),
                bind_group_layouts: &[Some(&layout), Some(strip)],
                immediate_size: 0,
            });

        let pipeline =
            device.create_compute_pipeline(&wgpu::ComputePipelineDescriptor {
                label: Some(name),
                layout: Some(&pipeline_layout),
                module: &module,
                entry_point: Some("main"),
                compilation_options: Default::default(),
                cache: None,
            });

        Self {
            name,
            pipeline,
            layout,
        }
    }
}

/// The constants the shaders share with `emulsion-core`, as WGSL.
fn constants() -> String {
    format!(
        "const WORKGROUP: u32 = {WORKGROUP}u;\n\
         const GRID: u32 = {GRID}u;\n\
         const X_MAX: f32 = {:?};\n\
         const Y_MAX: f32 = {:?};\n\
         const LUT_SIZE: u32 = {}u;\n\
         const BANDS: u32 = {BANDS}u;\n\
         const EXPOSURE_FLOOR: f32 = {EXPOSURE_FLOOR:?};\n\
         const ENCODING_LINEAR: u32 = {ENCODING_LINEAR}u;\n\
         const ENCODING_SRGB: u32 = {ENCODING_SRGB}u;\n\
         const ENCODING_GAMMA: u32 = {ENCODING_GAMMA}u;\n\n",
        X_MAX as f32,
        Y_MAX as f32,
        Lut::SIZE,
    )
}

// ---------------------------------------------------------------------
// Binding types
// ---------------------------------------------------------------------

/// An image read with `textureLoad`: no sampler, so no need for
/// filterable float textures.
const INPUT: wgpu::BindingType = wgpu::BindingType::Texture {
    sample_type: wgpu::TextureSampleType::Float { filterable: false },
    view_dimension: wgpu::TextureViewDimension::D2,
    multisampled: false,
};

/// The image a pass writes.
const OUTPUT: wgpu::BindingType = wgpu::BindingType::StorageTexture {
    access: wgpu::StorageTextureAccess::WriteOnly,
    format: FORMAT,
    view_dimension: wgpu::TextureViewDimension::D2,
};

/// Binding type of a buffer slot.
fn buffer(slot: Slot) -> wgpu::BindingType {
    let ty = match slot {
        Slot::Uniform => wgpu::BufferBindingType::Uniform,
        Slot::Table => wgpu::BufferBindingType::Storage { read_only: true },
    };

    wgpu::BindingType::Buffer {
        ty,
        has_dynamic_offset: false,
        min_binding_size: None,
    }
}

/// A compute-stage layout entry.
fn entry(binding: u32, ty: wgpu::BindingType) -> wgpu::BindGroupLayoutEntry {
    wgpu::BindGroupLayoutEntry {
        binding,
        visibility: wgpu::ShaderStages::COMPUTE,
        ty,
        count: None,
    }
}
