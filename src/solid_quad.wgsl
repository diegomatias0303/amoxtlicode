// AmoxliCode v1.1 - Shader SDF de UI moderna:
// Rectángulos redondeados con antialiasing, borde nítido, degradado lineal
// y sombra/halo neón suave en una sola pasada de GPU.

struct VertexInput {
    @location(0) position: vec2<f32>,
    @location(1) local_pos: vec2<f32>,
    @location(2) half_size: vec2<f32>,
    @location(3) color1: vec4<f32>,
    @location(4) color2: vec4<f32>,
    @location(5) border_color: vec4<f32>,
    @location(6) shadow_color: vec4<f32>,
    @location(7) params: vec4<f32>, // x=radius, y=border_width, z=shadow_blur, w=grad_angle_rad
};

struct VertexOutput {
    @builtin(position) clip_position: vec4<f32>,
    @location(0) local_pos: vec2<f32>,
    @location(1) half_size: vec2<f32>,
    @location(2) color1: vec4<f32>,
    @location(3) color2: vec4<f32>,
    @location(4) border_color: vec4<f32>,
    @location(5) shadow_color: vec4<f32>,
    @location(6) params: vec4<f32>,
};

@vertex
fn vs_main(in: VertexInput) -> VertexOutput {
    var out: VertexOutput;
    out.clip_position = vec4<f32>(in.position, 0.0, 1.0);
    out.local_pos = in.local_pos;
    out.half_size = in.half_size;
    out.color1 = in.color1;
    out.color2 = in.color2;
    out.border_color = in.border_color;
    out.shadow_color = in.shadow_color;
    out.params = in.params;
    return out;
}

fn sd_rounded_box(p: vec2<f32>, b: vec2<f32>, r: f32) -> f32 {
    let q = abs(p) - b + vec2<f32>(r, r);
    return length(max(q, vec2<f32>(0.0, 0.0))) + min(max(q.x, q.y), 0.0) - r;
}

@fragment
fn fs_main(in: VertexOutput) -> @location(0) vec4<f32> {
    let min_half = min(in.half_size.x, in.half_size.y);
    let radius = clamp(in.params.x, 0.0, min_half);
    let border_w = max(in.params.y, 0.0);
    let shadow_blur = max(in.params.z, 0.0);
    let grad_angle = in.params.w;

    let d = sd_rounded_box(in.local_pos, in.half_size, radius);

    // Degradado lineal entre color1 y color2 según ángulo
    let dir = vec2<f32>(cos(grad_angle), sin(grad_angle));
    let safe_half = max(in.half_size, vec2<f32>(1.0, 1.0));
    let norm_p = in.local_pos / safe_half;
    let t = clamp(dot(norm_p, dir) * 0.5 + 0.5, 0.0, 1.0);
    let fill_col = mix(in.color1, in.color2, t);

    // Máscara principal con antialiasing suave (~1px)
    let outer_mask = 1.0 - smoothstep(-0.6, 0.6, d);

    // Borde interno (con soporte de degradado/color propio)
    var body_col = fill_col;
    if border_w > 0.01 && in.border_color.a > 0.001 {
        let inner_d = d + border_w;
        let border_mask = smoothstep(-0.6, 0.6, inner_d) * outer_mask;
        let b_alpha = border_mask * in.border_color.a;
        body_col = vec4<f32>(
            mix(fill_col.rgb, in.border_color.rgb, b_alpha),
            max(fill_col.a * outer_mask, b_alpha),
        );
    } else {
        body_col = vec4<f32>(fill_col.rgb, fill_col.a * outer_mask);
    }

    // Sombra / halo neón exterior suave
    var out_col = body_col;
    if shadow_blur > 0.5 && in.shadow_color.a > 0.001 {
        let sd = max(d, 0.0);
        let sigma = max(shadow_blur * 0.45, 1.0);
        let glow = exp(-(sd * sd) / (2.0 * sigma * sigma));
        let shadow_a = glow * in.shadow_color.a * (1.0 - outer_mask);
        let total_a = body_col.a + shadow_a * (1.0 - body_col.a);
        if total_a > 0.0001 {
            let rgb = (body_col.rgb * body_col.a + in.shadow_color.rgb * shadow_a * (1.0 - body_col.a)) / total_a;
            out_col = vec4<f32>(rgb, total_a);
        } else {
            out_col = vec4<f32>(0.0, 0.0, 0.0, 0.0);
        }
    }

    if out_col.a < 0.001 {
        discard;
    }
    return out_col;
}
