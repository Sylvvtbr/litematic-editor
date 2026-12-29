/// Camera orbital com projecao ortografica (padrao) ou perspectiva.
#[derive(Clone, Debug)]
pub struct Camera {
    pub yaw: f32,
    pub pitch: f32,
    pub zoom: f32,
    pub ortho: bool,
    pub pan: [f32; 3],
}

impl Default for Camera {
    fn default() -> Self {
        Self {
            yaw: 0.78,
            pitch: 0.62,
            zoom: 1.0,
            ortho: true,
            pan: [0.0; 3],
        }
    }
}

impl Camera {
    pub fn reset(&mut self) {
        *self = Self::default();
    }

    pub fn preset_iso(&mut self) {
        self.yaw = 0.78;
        self.pitch = 0.62;
        self.zoom = 1.0;
        self.pan = [0.0; 3];
    }

    pub fn preset_top(&mut self) {
        self.yaw = 0.0;
        self.pitch = 1.54;
        self.zoom = 1.0;
        self.pan = [0.0; 3];
    }

    pub fn preset_front(&mut self) {
        self.yaw = 0.0;
        self.pitch = 0.05;
        self.zoom = 1.0;
        self.pan = [0.0; 3];
    }

    pub fn preset_side(&mut self) {
        self.yaw = std::f32::consts::FRAC_PI_2;
        self.pitch = 0.05;
        self.zoom = 1.0;
        self.pan = [0.0; 3];
    }

    pub fn orbit(&mut self, dx: f32, dy: f32) {
        self.yaw -= dx * 0.005;
        self.pitch = (self.pitch + dy * 0.005).clamp(-1.54, 1.54);
    }

    pub fn pan_screen(&mut self, dx: f32, dy: f32, scale: f32) {
        let right = [self.yaw.cos(), 0.0, -self.yaw.sin()];
        let up = [
            -self.yaw.sin() * self.pitch.sin(),
            self.pitch.cos(),
            -self.yaw.cos() * self.pitch.sin(),
        ];
        for i in 0..3 {
            self.pan[i] += (-right[i] * dx + up[i] * dy) * scale;
        }
    }

    pub fn zoom_by(&mut self, delta: f32) {
        self.zoom = (self.zoom * (-delta * 0.0012).exp()).clamp(0.18, 9.0);
    }

    /// Constrói a matriz view-projection (column-major, WGSL) envolvendo `center` com `radius`.
    pub fn view_proj(&self, center: [f32; 3], radius: f32, aspect: f32) -> ([f32; 16], [f32; 4]) {
        let r = radius.max(2.0) / self.zoom;
        let target = [
            center[0] + self.pan[0],
            center[1] + self.pan[1],
            center[2] + self.pan[2],
        ];
        let cp = self.pitch.cos();
        let sp = self.pitch.sin();
        let cy = self.yaw.cos();
        let sy = self.yaw.sin();
        let dist = r * 3.2;
        let eye = [
            target[0] + dist * cp * sy,
            target[1] + dist * sp,
            target[2] + dist * cp * cy,
        ];

        let view = look_at(eye, target, [0.0, 1.0, 0.0]);
        let proj = if self.ortho {
            // Garante que a esfera envolvente caiba em largura E altura, mesmo
            // em viewports estreitos e altos.
            let fit = r * 1.18;
            let half_h = fit / aspect.min(1.0).max(0.25);
            let half_w = half_h * aspect.max(0.1);
            let near = -dist * 4.0 - r * 4.0;
            let far = dist * 4.0 + r * 4.0;
            orthographic(-half_w, half_w, -half_h, half_h, near, far)
        } else {
            let fit = r * 1.3;
            let half_h = fit / aspect.min(1.0).max(0.25);
            let fov = 2.0 * (half_h / dist).atan();
            perspective(fov.clamp(0.25, 1.4), aspect.max(0.1), 0.05, dist * 6.0 + r * 4.0)
        };
        (mul_mat4(proj, view), [eye[0], eye[1], eye[2], 1.0])
    }
}

fn look_at(eye: [f32; 3], target: [f32; 3], up: [f32; 3]) -> [f32; 16] {
    let f = norm([target[0] - eye[0], target[1] - eye[1], target[2] - eye[2]]);
    let s = norm(cross(f, up));
    let u = cross(s, f);
    [
        s[0], u[0], -f[0], 0.0,
        s[1], u[1], -f[1], 0.0,
        s[2], u[2], -f[2], 0.0,
        -dot(s, eye), -dot(u, eye), dot(f, eye), 1.0,
    ]
}

fn orthographic(l: f32, r: f32, b: f32, t: f32, n: f32, f: f32) -> [f32; 16] {
    let (lr, bt, fn_) = (1.0 / (r - l), 1.0 / (t - b), 1.0 / (f - n));
    [
        2.0 * lr, 0.0, 0.0, 0.0,
        0.0, 2.0 * bt, 0.0, 0.0,
        0.0, 0.0, -2.0 * fn_, 0.0,
        -(r + l) * lr, -(t + b) * bt, -(f + n) * fn_, 1.0,
    ]
}

fn perspective(fovy: f32, aspect: f32, near: f32, far: f32) -> [f32; 16] {
    let f = 1.0 / (fovy / 2.0).tan();
    let nf = 1.0 / (near - far);
    [
        f / aspect, 0.0, 0.0, 0.0,
        0.0, f, 0.0, 0.0,
        0.0, 0.0, (far + near) * nf, -1.0,
        0.0, 0.0, 2.0 * far * near * nf, 0.0,
    ]
}

fn mul_mat4(a: [f32; 16], b: [f32; 16]) -> [f32; 16] {
    let mut out = [0.0; 16];
    for c in 0..4 {
        for r in 0..4 {
            out[c * 4 + r] = (0..4).map(|k| a[k * 4 + r] * b[c * 4 + k]).sum();
        }
    }
    out
}

fn dot(a: [f32; 3], b: [f32; 3]) -> f32 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}
fn cross(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
    [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]]
}
fn norm(a: [f32; 3]) -> [f32; 3] {
    let l = dot(a, a).sqrt().max(1e-6);
    [a[0] / l, a[1] / l, a[2] / l]
}

#[cfg(test)]
mod tests {
    use super::*;

    fn transform(m: &[f32; 16], v: [f32; 4]) -> [f32; 4] {
        let mut o = [0.0; 4];
        for r in 0..4 {
            o[r] = (0..4).map(|c| m[c * 4 + r] * v[c]).sum();
        }
        o
    }

    #[test]
    fn bounds_fit_in_narrow_orthographic_viewport() {
        let cam = Camera::default();
        let center = [9.5, 12.5, 9.5];
        let (m, _) = cam.view_proj(center, 12.5, 0.65);
        for x in [0.0, 19.0] {
            for y in [0.0, 25.0] {
                for z in [0.0, 19.0] {
                    let c = transform(&m, [x, y, z, 1.0]);
                    assert!(c[0].abs() <= 1.02 && c[1].abs() <= 1.02 && c[2] >= -1.0 && c[2] <= 1.0,
                        "ponto ({x},{y},{z}) fora do viewport: {:?}", c);
                }
            }
        }
    }
}
