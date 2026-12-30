//! Draws the canvas of the game with WebGL 2: one texture, one list of triangles, one call.
use game::canvas::{points_per_pixel, Canvas, Point, ATLAS, HEIGHT, UV, WIDTH};
use wasm_bindgen::{JsCast, JsValue};
use web_sys::{
    HtmlCanvasElement, WebGl2RenderingContext as Gl, WebGlContextAttributes, WebGlFramebuffer, WebGlRenderbuffer, WebGlUniformLocation,
};

const CORNERS: &str = "#version 300 es
layout(location = 0) in vec2 at;
layout(location = 1) in vec2 uv;
layout(location = 2) in vec4 ink;
uniform vec2 middle, scale;
uniform float texel;
out highp vec2 place;
out mediump vec4 color;
void main() {
    gl_Position = vec4((at - middle) * scale, 0.0, 1.0);
    place = uv * texel;
    color = ink;
}";
const PIXELS: &str = "#version 300 es
precision mediump float;
uniform sampler2D art;
in highp vec2 place;
in vec4 color;
out vec4 result;
void main() {
    result = texture(art, place) * color;
}";

/// A setting of the canvas that web-sys has no name for.
const LOW_DELAY: &str = "desynchronized";

pub struct Gpu {
    gl: Gl,
    scale: WebGlUniformLocation,
    /// The size in pixels and the zoom that `scale` was made for.
    shown: (u32, u32, f64),
    /// Where a picture is made before it goes to the screen, for a canvas that shows everything at once.
    hidden: Option<(WebGlFramebuffer, WebGlRenderbuffer)>,
    /// Whether pictures go to the screen without waiting for the rest of the page.
    pub direct: bool,
}
/// Nothing if the browser has no graphics card to use.
fn context(target: &HtmlCanvasElement) -> Result<Option<Gl>, JsValue> {
    let wanted = WebGlContextAttributes::new();
    // The picture covers the page completely and needs no smoothing, because the shapes have soft edges of their own.
    wanted.set_alpha(false);
    wanted.set_antialias(false);
    wanted.set_depth(false);
    // The canvas goes to the screen without waiting for the rest of the page. Keys then show about 60 ms earlier.
    js_sys::Reflect::set(&wanted, &LOW_DELAY.into(), &true.into())?;
    wanted.set_fail_if_major_performance_caveat(true);
    Ok(target.get_context_with_context_options("webgl2", &wanted)?.map(JsCast::unchecked_into))
}
impl Gpu {
    pub fn new(target: &HtmlCanvasElement, canvas: &Canvas) -> Result<Option<Gpu>, JsValue> {
        let Some(gl) = context(target)? else { return Ok(None) };

        let program = gl.create_program().ok_or("no program")?;
        for (kind, source) in [(Gl::VERTEX_SHADER, CORNERS), (Gl::FRAGMENT_SHADER, PIXELS)] {
            let shader = gl.create_shader(kind).ok_or("no shader")?;
            gl.shader_source(&shader, source);
            gl.compile_shader(&shader);
            gl.attach_shader(&program, &shader);
        }
        gl.link_program(&program);
        // A lost context also makes this false. Then the page asks again once the context is back.
        if !gl.get_program_parameter(&program, Gl::LINK_STATUS).is_truthy() && !gl.is_context_lost() {
            return Err(gl.get_program_info_log(&program).unwrap_or_default().into());
        }
        gl.use_program(Some(&program));
        let uniform = |name| gl.get_uniform_location(&program, name);
        gl.uniform2f(uniform("middle").as_ref(), WIDTH as f32 / 2.0, HEIGHT as f32 / 2.0);
        gl.uniform1f(uniform("texel").as_ref(), 1.0 / (f32::from(UV) * ATLAS as f32));
        let scale = uniform("scale").ok_or("the graphics card is not ready")?;

        gl.bind_texture(Gl::TEXTURE_2D, gl.create_texture().as_ref());
        let (size, format) = (ATLAS as i32, Gl::RGBA8 as i32);
        gl.tex_image_2d_with_i32_and_i32_and_i32_and_format_and_type_and_opt_u8_array(
            Gl::TEXTURE_2D, 0, format, size, size, 0, Gl::RGBA, Gl::UNSIGNED_BYTE, Some(canvas.texture()),
        )?;
        for (setting, value) in [
            (Gl::TEXTURE_MIN_FILTER, Gl::NEAREST), (Gl::TEXTURE_MAG_FILTER, Gl::NEAREST), (Gl::TEXTURE_WRAP_S, Gl::CLAMP_TO_EDGE),
            (Gl::TEXTURE_WRAP_T, Gl::CLAMP_TO_EDGE),
        ] {
            gl.tex_parameteri(Gl::TEXTURE_2D, setting, value as i32);
        }

        // These stay bound forever, so a picture only has to fill them.
        gl.bind_vertex_array(gl.create_vertex_array().as_ref());
        gl.bind_buffer(Gl::ARRAY_BUFFER, gl.create_buffer().as_ref());
        gl.bind_buffer(Gl::ELEMENT_ARRAY_BUFFER, gl.create_buffer().as_ref());
        let step = size_of::<Point>() as i32;
        gl.vertex_attrib_pointer_with_i32(0, 2, Gl::FLOAT, false, step, std::mem::offset_of!(Point, at) as i32);
        gl.vertex_attrib_pointer_with_i32(1, 2, Gl::UNSIGNED_SHORT, false, step, std::mem::offset_of!(Point, uv) as i32);
        gl.vertex_attrib_pointer_with_i32(2, 4, Gl::UNSIGNED_BYTE, true, step, std::mem::offset_of!(Point, ink) as i32);
        (0..3).for_each(|i| gl.enable_vertex_attrib_array(i));

        gl.enable(Gl::BLEND);
        gl.blend_func(Gl::SRC_ALPHA, Gl::ONE_MINUS_SRC_ALPHA);
        gl.clear_color(1.0 / 255.0, 2.0 / 255.0, 8.0 / 255.0, 1.0);
        // Such a canvas would also show half finished pictures.
        let direct = gl.get_context_attributes().is_some_and(|a| js_sys::Reflect::get(&a, &LOW_DELAY.into()).is_ok_and(|v| v.is_truthy()));
        let hidden = if direct { gl.create_framebuffer().zip(gl.create_renderbuffer()) } else { None };
        if let Some((frame, pixels)) = &hidden {
            gl.bind_framebuffer(Gl::FRAMEBUFFER, Some(frame));
            gl.bind_renderbuffer(Gl::RENDERBUFFER, Some(pixels));
        }
        Ok(Some(Gpu { gl, scale, shown: (0, 0, 0.0), hidden, direct }))
    }

    /// Hands the triangles to the graphics card.
    pub fn upload(&self, canvas: &Canvas) {
        self.gl.buffer_data_with_u8_array(Gl::ARRAY_BUFFER, bytemuck::cast_slice(&canvas.points), Gl::STREAM_DRAW);
        self.gl.buffer_data_with_u8_array(Gl::ELEMENT_ARRAY_BUFFER, bytemuck::cast_slice(&canvas.indices), Gl::STREAM_DRAW);
    }
    pub fn draw(&mut self, canvas: &Canvas, target: &HtmlCanvasElement, zoom: f64) {
        let gl = &self.gl;
        let now = (target.width(), target.height(), zoom);
        if self.shown != now {
            self.shown = now;
            let (w, h) = (f64::from(now.0), f64::from(now.1));
            let k = points_per_pixel((w, h), zoom);
            gl.viewport(0, 0, now.0 as i32, now.1 as i32);
            if let Some((_, pixels)) = &self.hidden {
                gl.renderbuffer_storage(Gl::RENDERBUFFER, Gl::RGBA8, now.0 as i32, now.1 as i32);
                gl.framebuffer_renderbuffer(Gl::DRAW_FRAMEBUFFER, Gl::COLOR_ATTACHMENT0, Gl::RENDERBUFFER, Some(pixels));
            }
            gl.uniform2f(Some(&self.scale), (2.0 / (w * k)) as f32, (-2.0 / (h * k)) as f32);
        }
        gl.clear(Gl::COLOR_BUFFER_BIT);
        gl.draw_elements_with_i32(Gl::TRIANGLES, canvas.indices.len() as i32, Gl::UNSIGNED_INT, 0);
        if let Some((frame, _)) = &self.hidden {
            let (w, h) = (now.0 as i32, now.1 as i32);
            gl.bind_framebuffer(Gl::DRAW_FRAMEBUFFER, None);
            gl.blit_framebuffer(0, 0, w, h, 0, 0, w, h, Gl::COLOR_BUFFER_BIT, Gl::NEAREST);
            gl.bind_framebuffer(Gl::DRAW_FRAMEBUFFER, Some(frame));
            // Nothing else follows, so the graphics card should start now.
            gl.flush();
        }
    }
}
