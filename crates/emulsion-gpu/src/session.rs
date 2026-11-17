//! One image on its way through the pipeline: its textures, and the
//! plumbing every stage uses to run a pass on them.

use std::cell::RefCell;
use std::marker::PhantomData;

use bytemuck::Pod;
use emulsion_core::Image;
use emulsion_core::image::{Pixel, Rows};
use futures_channel::oneshot;
use rayon::prelude::*;
use wgpu::util::DeviceExt;

use crate::Error;
use crate::params::{Vec4, vec4};
use crate::passes::{FORMAT, Pass, Passes, WORKGROUP};

/// Bytes of one texel.
pub const TEXEL_BYTES: u64 = size_of::<Vec4>() as u64;

/// How much the GPU is given at a time, whatever the size of the
/// image.
#[derive(Clone, Copy)]
pub struct Budget {
    /// Work one submission carries, in texel reads. Long passes are
    /// cut into strips of rows worth this much: a submission that
    /// holds the GPU for seconds freezes the desktop, and drivers
    /// reset the device over it.
    pub submit_work: u64,
    /// Bytes moved per step of an upload or a readback: the size of
    /// the staging buffer both go through.
    pub transfer_bytes: u64,
}

impl Default for Budget {
    fn default() -> Self {
        Self {
            submit_work: 1 << 30,
            transfer_bytes: 64 << 20,
        }
    }
}

/// What an intermediate image is used for.
const USAGES: wgpu::TextureUsages = wgpu::TextureUsages::TEXTURE_BINDING
    .union(wgpu::TextureUsages::STORAGE_BINDING)
    .union(wgpu::TextureUsages::COPY_SRC)
    .union(wgpu::TextureUsages::COPY_DST);

/// An image on the GPU: one [`FORMAT`] texture, alpha unused.
///
/// It lives no longer than the session `'s` that made it: the session
/// destroys its texture as it goes.
pub struct GpuImage<'s> {
    texture: wgpu::Texture,
    view: wgpu::TextureView,
    session: PhantomData<&'s ()>,
}

impl GpuImage<'_> {
    /// An image of `texture`.
    fn new(texture: wgpu::Texture) -> Self {
        let view = texture.create_view(&Default::default());

        Self {
            texture,
            view,
            session: PhantomData,
        }
    }

    /// Width and height, pixels.
    pub fn size(&self) -> (u32, u32) {
        (self.texture.width(), self.texture.height())
    }
}

/// Whether an adapter can hold [`GpuImage`]s.
pub fn supports_images(adapter: &wgpu::Adapter) -> bool {
    let features = adapter.get_texture_format_features(FORMAT);

    features.allowed_usages.contains(USAGES)
}

/// The textures of one render and the means to run passes on them.
///
/// A 24-megapixel image is 384 MB as a texture, so stages hand theirs
/// back ([`Session::recycle`]) the moment they have read them, and the
/// next output reuses one: the whole pipeline needs three at a time,
/// five in a print stock that spreads the light, if there is grain.
///
/// Every texture and buffer the session makes is its own, and goes
/// when it does: see [`Allocations`]. Its images borrow it, so none
/// outlives it.
pub struct Session<'a> {
    device: &'a wgpu::Device,
    queue: &'a wgpu::Queue,
    pub passes: &'a Passes,
    budget: Budget,

    /// First row of the strip being dispatched: `common.wgsl`.
    strip: wgpu::Buffer,
    strip_group: wgpu::BindGroup,

    /// Textures of images nobody reads any more.
    spare: RefCell<Vec<wgpu::Texture>>,

    /// Everything made on the GPU so far.
    allocations: Allocations<'a>,
}

/// Every texture and buffer of a [`Session`], destroyed with it.
///
/// In a browser, dropping a wgpu texture or buffer frees nothing: its
/// memory waits for JavaScript to collect a wrapper of a few bytes,
/// which may take many renders and gigabytes. `destroy` frees it as
/// soon as the work already submitted with it is done (WebGPU, "Buffer
/// Destruction" and "Texture Destruction"), so a session may end with
/// work in flight, as after an error.
///
/// The session makes its textures and buffers here and nowhere else.
struct Allocations<'a> {
    device: &'a wgpu::Device,
    textures: RefCell<Vec<wgpu::Texture>>,
    buffers: RefCell<Vec<wgpu::Buffer>>,
}

impl<'a> Allocations<'a> {
    /// Nothing made on `device` yet.
    fn new(device: &'a wgpu::Device) -> Self {
        Self {
            device,
            textures: RefCell::default(),
            buffers: RefCell::default(),
        }
    }

    /// A new texture.
    fn texture(&self, descriptor: &wgpu::TextureDescriptor) -> wgpu::Texture {
        let texture = self.device.create_texture(descriptor);
        self.textures.borrow_mut().push(texture.clone());

        texture
    }

    /// A new buffer.
    fn buffer(&self, descriptor: &wgpu::BufferDescriptor) -> wgpu::Buffer {
        self.keep(self.device.create_buffer(descriptor))
    }

    /// A new buffer holding the descriptor's contents.
    fn buffer_init(
        &self,
        descriptor: &wgpu::util::BufferInitDescriptor,
    ) -> wgpu::Buffer {
        self.keep(self.device.create_buffer_init(descriptor))
    }

    /// `buffer`, kept to be destroyed.
    fn keep(&self, buffer: wgpu::Buffer) -> wgpu::Buffer {
        self.buffers.borrow_mut().push(buffer.clone());

        buffer
    }

    /// Destroy everything made so far.
    fn destroy(&mut self) {
        for texture in self.textures.get_mut().drain(..) {
            texture.destroy();
        }
        for buffer in self.buffers.get_mut().drain(..) {
            buffer.destroy();
        }
    }
}

/// The session's textures and buffers go with it.
impl Drop for Session<'_> {
    fn drop(&mut self) {
        self.allocations.destroy();

        // Chromium frees what was destroyed once a submission made
        // after it completes, an empty one too: with nothing more
        // submitted, a full-size render's textures stayed until the
        // next render
        self.flush();
    }
}

impl<'a> Session<'a> {
    /// A session with no images yet.
    pub fn new(
        device: &'a wgpu::Device,
        queue: &'a wgpu::Queue,
        passes: &'a Passes,
        budget: Budget,
    ) -> Self {
        let allocations = Allocations::new(device);
        let strip = allocations.buffer(&wgpu::BufferDescriptor {
            label: Some("strip"),
            size: 16,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let strip_group =
            device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("strip"),
                layout: &passes.strip,
                entries: &[wgpu::BindGroupEntry {
                    binding: 0,
                    resource: strip.as_entire_binding(),
                }],
            });

        Self {
            device,
            queue,
            passes,
            budget,
            strip,
            strip_group,
            spare: RefCell::default(),
            allocations,
        }
    }

    // -----------------------------------------------------------------
    // Images
    // -----------------------------------------------------------------

    /// An image of this size with undefined contents: a spare one if
    /// any fits, a new one otherwise.
    pub fn image(&self, width: u32, height: u32) -> GpuImage<'_> {
        let mut spare = self.spare.borrow_mut();
        let fits = |texture: &wgpu::Texture| {
            (texture.width(), texture.height()) == (width, height)
        };

        let texture = match spare.iter().position(fits) {
            Some(index) => spare.swap_remove(index),
            None => self.allocations.texture(&wgpu::TextureDescriptor {
                label: Some("image"),
                size: extent(width, height),
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format: FORMAT,
                usage: USAGES,
                view_formats: &[],
            }),
        };

        GpuImage::new(texture)
    }

    /// An image the size of `other`. See [`Session::image`].
    pub fn like(&self, other: &GpuImage<'_>) -> GpuImage<'_> {
        let (width, height) = other.size();

        self.image(width, height)
    }

    /// Give back an image nothing reads any more.
    pub fn recycle(&self, image: GpuImage<'_>) {
        self.spare.borrow_mut().push(image.texture);
    }

    // -----------------------------------------------------------------
    // Buffers
    // -----------------------------------------------------------------

    /// A pass's `Params`.
    pub fn uniform<T: Pod>(&self, params: &T) -> wgpu::Buffer {
        self.buffer(bytemuck::bytes_of(params), wgpu::BufferUsages::UNIFORM)
    }

    /// A read-only array for a pass.
    pub fn table<T: Pod>(&self, values: &[T]) -> wgpu::Buffer {
        self.buffer(bytemuck::cast_slice(values), wgpu::BufferUsages::STORAGE)
    }

    /// A buffer holding `contents`.
    fn buffer(
        &self,
        contents: &[u8],
        usage: wgpu::BufferUsages,
    ) -> wgpu::Buffer {
        self.allocations
            .buffer_init(&wgpu::util::BufferInitDescriptor {
                label: None,
                contents,
                usage,
            })
    }

    // -----------------------------------------------------------------
    // Passes
    // -----------------------------------------------------------------

    /// Run `pass` over every pixel of `output`.
    ///
    /// `buffers` and `inputs` are bound in the order the shader
    /// declares them. `work` is the cost of one output pixel in texel
    /// reads, roughly: it sets how many rows a submission computes.
    pub fn run(
        &self,
        pass: &Pass,
        buffers: &[&wgpu::Buffer],
        inputs: &[&GpuImage<'_>],
        output: &GpuImage<'_>,
        work: u64,
    ) {
        // Buffers, input images, the output image: as `Pass::new`
        let views = inputs.iter().chain([&output]).map(|image| &image.view);
        let resources = buffers
            .iter()
            .map(|buffer| buffer.as_entire_binding())
            .chain(views.map(wgpu::BindingResource::TextureView));
        let entries: Vec<_> = resources
            .enumerate()
            .map(|(binding, resource)| wgpu::BindGroupEntry {
                binding: binding as u32,
                resource,
            })
            .collect();

        let group = self.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some(pass.name),
            layout: &pass.layout,
            entries: &entries,
        });

        let (width, height) = output.size();
        let strip_rows = self.strip_rows(width, work);

        for first_row in (0..height).step_by(strip_rows as usize) {
            let rows = strip_rows.min(height - first_row);
            self.queue.write_buffer(
                &self.strip,
                0,
                bytemuck::bytes_of(&first_row),
            );

            let mut encoder = self.device.create_command_encoder(
                &wgpu::CommandEncoderDescriptor {
                    label: Some(pass.name),
                },
            );
            {
                let mut compute =
                    encoder.begin_compute_pass(&wgpu::ComputePassDescriptor {
                        label: Some(pass.name),
                        timestamp_writes: None,
                    });

                compute.set_pipeline(&pass.pipeline);
                compute.set_bind_group(0, &group, &[]);
                compute.set_bind_group(1, &self.strip_group, &[]);
                compute.dispatch_workgroups(
                    width.div_ceil(WORKGROUP),
                    rows.div_ceil(WORKGROUP),
                    1,
                );
            }

            // The strip's row travels with its own submission: queue
            // writes land before the commands submitted after them
            self.queue.submit([encoder.finish()]);
        }
    }

    /// Rows per submission of a pass costing `work` per pixel on an
    /// image `width` wide: whole workgroups, at least one row of them.
    fn strip_rows(&self, width: u32, work: u64) -> u32 {
        let rows = self.budget.submit_work / (work.max(1) * width as u64);
        let whole = rows / WORKGROUP as u64 * WORKGROUP as u64;

        whole.clamp(WORKGROUP as u64, u32::MAX as u64) as u32
    }

    /// Submit what the queue holds, commands or not: the writes before
    /// it, and the destruction of resources.
    fn flush(&self) {
        self.queue.submit([]);
    }

    /// Wait until the GPU has done everything submitted so far.
    pub async fn wait(&self) -> Result<(), Error> {
        let (done, finished) = oneshot::channel();
        self.queue.on_submitted_work_done(move || {
            // The receiver outlives the wait below
            let _ = done.send(());
        });

        self.settle(finished).await
    }

    /// The value a device callback sends, once the device has run it.
    ///
    /// A native device runs its callbacks inside `poll`, which blocks
    /// until the work they wait for is done: the value is there when
    /// `poll` returns. A browser runs them by itself, between tasks:
    /// there `poll` does nothing and the value is awaited.
    async fn settle<T>(&self, value: oneshot::Receiver<T>) -> Result<T, Error> {
        self.device
            .poll(wgpu::PollType::wait_indefinitely())
            .map_err(|error| Error::Gpu(error.to_string()))?;

        value.await.map_err(|error| Error::Gpu(error.to_string()))
    }

    // -----------------------------------------------------------------
    // Upload and readback
    // -----------------------------------------------------------------

    /// Copy `image` to the GPU.
    ///
    /// Pixels that are not finite go up black: that is what
    /// `render::expose` makes of them, and a shader may assume it
    /// never meets one.
    pub fn upload(&self, image: &Image) -> GpuImage<'_> {
        let (width, height) = (image.width as u32, image.height as u32);
        let target = self.image(width, height);

        let row_bytes = width as u64 * TEXEL_BYTES;
        let strip_rows =
            (self.budget.transfer_bytes / row_bytes).max(1) as usize;

        let strips = image.pixels.chunks(strip_rows * image.width);
        for (index, strip) in strips.enumerate() {
            let texels: Vec<Vec4> =
                strip.par_iter().copied().map(texel).collect();
            let rows = (strip.len() / image.width) as u32;

            self.queue.write_texture(
                wgpu::TexelCopyTextureInfo {
                    texture: &target.texture,
                    mip_level: 0,
                    origin: origin((index * strip_rows) as u32),
                    aspect: wgpu::TextureAspect::All,
                },
                bytemuck::cast_slice(&texels),
                wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(row_bytes as u32),
                    rows_per_image: None,
                },
                extent(width, rows),
            );

            // So that the queue stages one strip at a time
            self.flush();
        }

        target
    }

    /// Copy `image` back from the GPU.
    pub async fn download(&self, image: &GpuImage<'_>) -> Result<Image, Error> {
        let mut gathered = Image::new(0, 0, [0.0; 3]);
        self.read_rows::<_, Error>(image, &mut gathered).await?;

        Ok(gathered)
    }

    /// Copy `image` back from the GPU a strip at a time, and hand it to
    /// `rows` a row at a time as it arrives.
    ///
    /// Only a strip and a row are held at once: what `rows` keeps of
    /// them is up to it. Its first error stops the readback.
    pub async fn read_rows<R, E>(
        &self,
        image: &GpuImage<'_>,
        rows: &mut R,
    ) -> Result<(), E>
    where
        R: Rows,
        E: From<Error> + From<R::Error>,
    {
        let (width, height) = image.size();
        rows.start(width as usize, height as usize)?;

        // Rows in a buffer are padded to the copy alignment
        let texel_bytes = (width as u64 * TEXEL_BYTES) as usize;
        let row_bytes = (texel_bytes as u64)
            .next_multiple_of(wgpu::COPY_BYTES_PER_ROW_ALIGNMENT as u64);
        let budget = self
            .budget
            .transfer_bytes
            .min(self.device.limits().max_buffer_size);
        let strip_rows = (budget / row_bytes).max(1) as u32;

        let staging = self.allocations.buffer(&wgpu::BufferDescriptor {
            label: Some("readback"),
            size: row_bytes * strip_rows.min(height) as u64,
            usage: wgpu::BufferUsages::MAP_READ | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });

        let mut pixels = Vec::with_capacity(width as usize);
        for first_row in (0..height).step_by(strip_rows as usize) {
            let strip = strip_rows.min(height - first_row);

            let mut encoder = self.device.create_command_encoder(
                &wgpu::CommandEncoderDescriptor {
                    label: Some("readback"),
                },
            );
            encoder.copy_texture_to_buffer(
                wgpu::TexelCopyTextureInfo {
                    texture: &image.texture,
                    mip_level: 0,
                    origin: origin(first_row),
                    aspect: wgpu::TextureAspect::All,
                },
                wgpu::TexelCopyBufferInfo {
                    buffer: &staging,
                    layout: wgpu::TexelCopyBufferLayout {
                        offset: 0,
                        bytes_per_row: Some(row_bytes as u32),
                        rows_per_image: None,
                    },
                },
                extent(width, strip),
            );
            self.queue.submit([encoder.finish()]);

            let bytes = self.map(&staging, row_bytes * strip as u64).await?;
            for texels in bytes.chunks_exact(row_bytes as usize) {
                let texels = texels[..texel_bytes]
                    .chunks_exact(TEXEL_BYTES as usize)
                    .map(|texel| {
                        let [r, g, b, _]: Vec4 =
                            bytemuck::pod_read_unaligned(texel);
                        [r, g, b]
                    });

                pixels.clear();
                pixels.extend(texels);
                rows.row(&pixels)?;
            }

            drop(bytes);
            staging.unmap();
        }

        Ok(())
    }

    /// Map the first `size` bytes of `staging` for reading, once the
    /// GPU has filled them.
    async fn map(
        &self,
        staging: &wgpu::Buffer,
        size: u64,
    ) -> Result<wgpu::BufferView, Error> {
        let slice = staging.slice(..size);

        let (done, mapped) = oneshot::channel();
        slice.map_async(wgpu::MapMode::Read, move |result| {
            // The receiver outlives the wait below
            let _ = done.send(result);
        });

        self.settle(mapped)
            .await?
            .map_err(|error| Error::Gpu(error.to_string()))?;

        slice
            .get_mapped_range()
            .map_err(|error| Error::Gpu(error.to_string()))
    }
}

/// A pixel as a texel. See [`Session::upload`] on non-finite ones.
fn texel(pixel: Pixel) -> Vec4 {
    match pixel.iter().all(|v| v.is_finite()) {
        true => vec4(pixel),
        false => [0.0; 4],
    }
}

/// Texture size of a `width × height` image.
fn extent(width: u32, height: u32) -> wgpu::Extent3d {
    wgpu::Extent3d {
        width,
        height,
        depth_or_array_layers: 1,
    }
}

/// Texture origin of the strip starting at `row`.
fn origin(row: u32) -> wgpu::Origin3d {
    wgpu::Origin3d { x: 0, y: row, z: 0 }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Renderer;

    /// A session destroys the textures it made as it ends, clones and
    /// all: what still holds one can no longer use it.
    #[test]
    fn a_session_destroys_its_textures() {
        let renderer = match pollster::block_on(Renderer::new()) {
            Ok(renderer) => renderer,
            Err(error) => return println!("skipped: {error}"),
        };

        let session = renderer
            .session(&Image::new(4, 4, [0.0; 3]))
            .expect("fits the device");
        let image = session.image(4, 4);
        let texture = image.texture.clone();
        assert_eq!(read_error(&renderer, &texture), None);

        drop(image);
        drop(session);

        let error = read_error(&renderer, &texture).expect("an error");
        assert!(error.contains("destroyed"), "{error}");
    }

    /// The validation error of copying `texture` into a buffer, if any.
    fn read_error(
        renderer: &Renderer,
        texture: &wgpu::Texture,
    ) -> Option<String> {
        let device = &renderer.device;
        let scope = device.push_error_scope(wgpu::ErrorFilter::Validation);

        let row_bytes = wgpu::COPY_BYTES_PER_ROW_ALIGNMENT;
        let buffer = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("read"),
            size: (row_bytes * texture.height()) as u64,
            usage: wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });

        let mut encoder = device.create_command_encoder(&Default::default());
        encoder.copy_texture_to_buffer(
            texture.as_image_copy(),
            wgpu::TexelCopyBufferInfo {
                buffer: &buffer,
                layout: wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(row_bytes),
                    rows_per_image: None,
                },
            },
            texture.size(),
        );
        renderer.queue.submit([encoder.finish()]);

        let error = pollster::block_on(scope.pop());
        buffer.destroy();

        error.map(|error| error.to_string())
    }
}
