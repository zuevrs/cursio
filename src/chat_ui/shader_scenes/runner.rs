//! The runner of a scene program on the graphics card (Metal). It compiles the program's text when the scene is first shown, keeps the textures that the passes keep from one frame to the next, and
//! draws a frame by running the passes of the program's table in order, the last into a picture that lies on memory the processor can read as it is, so that taking a frame out is one copy.
//!
//! The text of a program is compiled by the system at run time: the app carries no compiled shader, and the system's own web view (which has no WebGPU on the oldest system the app runs on) is not
//! asked. A frame is handed to the card and not waited for (`submit`), and taken out when it is done (`collect`), so the window's thread never stands still for the card; a scripted run waits, so that
//! the picture of a moment is the same every time.
//!
//! A frame in the air is the only one: `submit` does nothing while one is, and `fit` waits for it. Nothing here belongs to one scene.

use super::frame::FLOATS;
use super::prog::{Format, MOST_READS, Table, Target, about};
use metal::{
    Buffer, CommandBuffer, CommandQueue, CompileOptions, Device, MTLClearColor, MTLCommandBufferStatus, MTLLanguageVersion, MTLLoadAction, MTLPixelFormat, MTLPrimitiveType, MTLRegion,
    MTLResourceOptions, MTLStorageMode, MTLStoreAction, MTLTextureType, MTLTextureUsage, RenderPassDescriptor, RenderPipelineDescriptor, RenderPipelineState, Texture, TextureDescriptor,
};
use std::ffi::c_void;

/// The function of every program that draws the one triangle that covers the picture (the shared start of the programs has it).
const VERTEX: &str = "vs_full";

/// A texture that the passes keep, as two halves: the passes read the one that the last pass that wrote it left (`current`) and write the other, and the halves swap as each such pass ends.
struct Pair {
    textures: [Texture; 2],
    current: usize,
}

/// The picture of a frame: a texture that lies on a buffer both the card and the processor see, with the rows as long as the card likes them (`row_bytes`).
struct Picture {
    buffer: Buffer,
    texture: Texture,
    row_bytes: usize,
    width: usize,
    height: usize,
}

pub struct Runner {
    device: Device,
    queue: CommandQueue,
    table: Table,
    pipelines: Vec<RenderPipelineState>,
    kept: Vec<Pair>,
    still: Texture,
    blank: Texture,
    picture: Option<Picture>,
    /// The size in texels that each kept texture has now, which is what a new size of the window is compared with (the window's own points jitter by a hair; the texels do not).
    sizes: Vec<(u32, u32)>,
    flight: Option<CommandBuffer>,
}

fn pixel_format(format: Format) -> MTLPixelFormat {
    match format {
        Format::Rgba8 => MTLPixelFormat::RGBA8Unorm,
        Format::Rgba16f => MTLPixelFormat::RGBA16Float,
        Format::Rgba32f => MTLPixelFormat::RGBA32Float,
        Format::R16f => MTLPixelFormat::R16Float,
        Format::Rg16f => MTLPixelFormat::RG16Float,
        Format::R32f => MTLPixelFormat::R32Float,
    }
}

fn describe(format: MTLPixelFormat, width: u32, height: u32) -> TextureDescriptor {
    let descriptor = TextureDescriptor::new();
    descriptor.set_texture_type(MTLTextureType::D2);
    descriptor.set_pixel_format(format);
    descriptor.set_width(u64::from(width.max(1)));
    descriptor.set_height(u64::from(height.max(1)));
    descriptor.set_storage_mode(MTLStorageMode::Shared);
    descriptor.set_usage(MTLTextureUsage::RenderTarget | MTLTextureUsage::ShaderRead);
    descriptor
}

impl Runner {
    /// Compiles the program (`source`: the shared start and the scene's text, one after the other) and makes a pipeline for each pass of its table. The picture has no size yet (`fit`).
    pub fn new(table: &Table, source: &str) -> Result<Runner, String> {
        let device = Device::system_default().ok_or_else(|| "this computer has no graphics card to draw the scene on".to_string())?;
        let queue = device.new_command_queue();
        let options = CompileOptions::new();
        options.set_language_version(MTLLanguageVersion::V3_0);
        let library = device.new_library_with_source(source, &options).map_err(|why| about("the program does not compile", why))?;
        let vertex = library.get_function(VERTEX, None).map_err(|why| about("the program has no vertex function", why))?;
        let mut pipelines = Vec::with_capacity(table.passes.len());
        for pass in &table.passes {
            let fragment = library.get_function(&pass.fragment, None).map_err(|why| about(&about("the program has no function for a pass", &pass.fragment), why))?;
            let format = match pass.target {
                Target::Screen => MTLPixelFormat::BGRA8Unorm,
                Target::Kept(index) => pixel_format(table.kept[index].format),
            };
            let descriptor = RenderPipelineDescriptor::new();
            descriptor.set_vertex_function(Some(&vertex));
            descriptor.set_fragment_function(Some(&fragment));
            let attachment = descriptor.color_attachments().object_at(0).ok_or_else(|| "a pipeline has no colour attachment".to_string())?;
            attachment.set_pixel_format(format);
            pipelines.push(device.new_render_pipeline_state(&descriptor).map_err(|why| about(&about("a pass cannot be made", &pass.fragment), why))?);
        }
        let blank = device.new_texture(&describe(MTLPixelFormat::RGBA8Unorm, 1, 1));
        Ok(Runner { device, queue, table: table.clone(), pipelines, kept: Vec::new(), still: blank.clone(), blank, picture: None, sizes: Vec::new(), flight: None })
    }

    /// The name the system gives the card, for a line in a log.
    pub fn card(&self) -> String {
        self.device.name().to_string()
    }

    /// Gives the programs the scene's still picture to read (`still` of every pass): its pixels as the window holds them (blue, green, red, alpha) and its size.
    pub fn set_still(&mut self, bgra: &[u8], width: u32, height: u32) {
        if width == 0 || height == 0 || bgra.len() < width as usize * height as usize * 4 {
            return;
        }
        let texture = self.device.new_texture(&describe(MTLPixelFormat::BGRA8Unorm, width, height));
        texture.replace_region(MTLRegion::new_2d(0, 0, u64::from(width), u64::from(height)), 0, bgra.as_ptr().cast::<c_void>(), u64::from(width) * 4);
        self.still = texture;
    }

    /// Makes the picture `pixels` large for a window of `points`, and the textures that follow the window's size, empty. Where both are what they were, nothing is done: a window that keeps its size keeps
    /// what its scene has made. A frame in the air is waited for first. It says whether the textures were made again (and are empty).
    pub fn fit(&mut self, points: (f32, f32), pixels: (u32, u32)) -> Result<bool, String> {
        let (width, height) = (pixels.0 as usize, pixels.1 as usize);
        let sizes: Vec<(u32, u32)> = self.table.kept.iter().map(|kept| kept.size.texels(points.0, points.1)).collect();
        let same = self.picture.as_ref().is_some_and(|picture| picture.width == width && picture.height == height);
        if same && self.sizes == sizes {
            return Ok(false);
        }
        if let Some(flight) = self.flight.take() {
            flight.wait_until_completed();
        }
        self.picture = Some(self.make_picture(width, height));
        self.kept = self
            .table
            .kept
            .iter()
            .zip(&sizes)
            .map(|(kept, &(across, down))| {
                let format = pixel_format(kept.format);
                Pair { textures: [self.device.new_texture(&describe(format, across, down)), self.device.new_texture(&describe(format, across, down))], current: 0 }
            })
            .collect();
        self.sizes = sizes;
        self.clear()?;
        Ok(true)
    }

    fn make_picture(&self, width: usize, height: usize) -> Picture {
        let alignment = (self.device.minimum_linear_texture_alignment_for_pixel_format(MTLPixelFormat::BGRA8Unorm) as usize).max(1);
        let row_bytes = (width * 4).div_ceil(alignment) * alignment;
        let buffer = self.device.new_buffer((row_bytes * height) as u64, MTLResourceOptions::StorageModeShared);
        let texture = buffer.new_texture_with_descriptor(&describe(MTLPixelFormat::BGRA8Unorm, width as u32, height as u32), 0, row_bytes as u64);
        Picture { buffer, texture, row_bytes, width, height }
    }

    /// Every kept texture is made empty (all its numbers nought): a program's first frame finds its textures as a program that has just begun would.
    fn clear(&self) -> Result<(), String> {
        let buffer = self.queue.new_command_buffer();
        for pair in &self.kept {
            for texture in &pair.textures {
                let pass = RenderPassDescriptor::new();
                let attachment = pass.color_attachments().object_at(0).ok_or_else(|| "a pass has no colour attachment".to_string())?;
                attachment.set_texture(Some(texture));
                attachment.set_load_action(MTLLoadAction::Clear);
                attachment.set_clear_color(MTLClearColor::new(0.0, 0.0, 0.0, 0.0));
                attachment.set_store_action(MTLStoreAction::Store);
                buffer.new_render_command_encoder(pass).end_encoding();
            }
        }
        buffer.commit();
        buffer.wait_until_completed();
        if matches!(buffer.status(), MTLCommandBufferStatus::Error) {
            return Err("the graphics card could not make the scene's textures".to_string());
        }
        Ok(())
    }

    /// Whether a frame is in the air.
    pub fn in_flight(&self) -> bool {
        self.flight.is_some()
    }

    /// The picture's size in pixels (0 by 0 before `fit`).
    pub fn size(&self) -> (u32, u32) {
        self.picture.as_ref().map_or((0, 0), |picture| (picture.width as u32, picture.height as u32))
    }

    /// Hands the card the next frame: every pass of the table in order, with `floats` (the frame's table) and the still, the textures it reads as the last pass that wrote them left them. It returns
    /// at once; `collect` has the frame when it is done. Nothing is done while a frame is in the air or before the picture has a size.
    pub fn submit(&mut self, floats: &[f32; FLOATS]) {
        let Some(picture) = self.picture.as_ref() else { return };
        if self.flight.is_some() {
            return;
        }
        let buffer = self.queue.new_command_buffer().to_owned();
        for (pass, pipeline) in self.table.passes.iter().zip(&self.pipelines) {
            let (target, written) = match pass.target {
                Target::Screen => (picture.texture.clone(), None),
                Target::Kept(index) => (self.kept[index].textures[1 - self.kept[index].current].clone(), Some(index)),
            };
            let descriptor = RenderPassDescriptor::new();
            let Some(attachment) = descriptor.color_attachments().object_at(0) else { return };
            attachment.set_texture(Some(&target));
            attachment.set_load_action(MTLLoadAction::DontCare);
            attachment.set_store_action(MTLStoreAction::Store);
            let encoder = buffer.new_render_command_encoder(descriptor);
            encoder.set_render_pipeline_state(pipeline);
            encoder.set_fragment_bytes(0, std::mem::size_of_val(floats) as u64, floats.as_ptr().cast::<c_void>());
            encoder.set_fragment_texture(0, Some(&self.still));
            for place in 0..MOST_READS {
                let texture = pass.reads.get(place).map_or(&self.blank, |index| &self.kept[*index].textures[self.kept[*index].current]);
                encoder.set_fragment_texture(1 + place as u64, Some(texture));
            }
            encoder.draw_primitives(MTLPrimitiveType::Triangle, 0, 3);
            encoder.end_encoding();
            if let Some(index) = written {
                self.kept[index].current = 1 - self.kept[index].current;
            }
        }
        buffer.commit();
        self.flight = Some(buffer);
    }

    /// The frame that was handed over, as the pixels of the picture (blue, green, red, alpha; rows with no padding), when the card has finished it; none while it has not (`wait` stands until it has).
    /// An error where the card stopped the frame.
    pub fn collect(&mut self, wait: bool) -> Option<Result<Vec<u8>, String>> {
        let status = {
            let flight = self.flight.as_ref()?;
            if wait {
                flight.wait_until_completed();
            }
            flight.status()
        };
        match status {
            MTLCommandBufferStatus::Completed => {}
            MTLCommandBufferStatus::Error => {
                self.flight = None;
                return Some(Err("the graphics card stopped the frame".to_string()));
            }
            _ => return None,
        }
        self.flight = None;
        self.picture.as_ref().map(|picture| Ok(copy_out(picture)))
    }
}

/// The pixels of a finished picture, rows with no padding: one copy.
fn copy_out(picture: &Picture) -> Vec<u8> {
    let row = picture.width * 4;
    let mut bytes: Vec<u8> = Vec::with_capacity(row * picture.height);
    // SAFETY: the buffer holds `row_bytes * height` bytes, which the card finished writing (the frame's command buffer is complete), and the copy stays within the `row * height` bytes that were reserved.
    unsafe {
        let source = picture.buffer.contents().cast::<u8>().cast_const();
        if picture.row_bytes == row {
            std::ptr::copy_nonoverlapping(source, bytes.as_mut_ptr(), row * picture.height);
        } else {
            for line in 0..picture.height {
                std::ptr::copy_nonoverlapping(source.add(line * picture.row_bytes), bytes.as_mut_ptr().add(line * row), row);
            }
        }
        bytes.set_len(row * picture.height);
    }
    bytes
}
