use super::*;
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct View {
    pub rect: Rect,
    pub size: Vec2,
    pub origin: Pos2,
    pub scale: f32,
    pub degrees: f32,
    pub flip: bool,
}
impl View {
    fn rotate(&self, p: Vec2, sign: f32) -> Vec2 {
        let (s, c) = (sign * self.degrees.to_radians()).sin_cos();
        Vec2::new(p.x * c - p.y * s, p.x * s + p.y * c)
    }
    fn mirror(&self, p: Vec2) -> Vec2 {
        if self.flip { Vec2::new(-p.x, p.y) } else { p }
    }
    pub fn screen(&self, p: [f32; 2]) -> Pos2 {
        self.origin + self.rotate(self.mirror(Vec2::from(p) - self.size * 0.5), 1.) * self.scale
    }
    pub fn point(&self, p: Pos2) -> [f32; 2] {
        (self.mirror(self.rotate((p - self.origin) / self.scale, -1.)) + self.size * 0.5).into()
    }
    pub fn contains(&self, p: Pos2) -> bool {
        let [x, y] = self.point(p);
        self.rect.contains(p) && x >= 0. && x < self.size.x && y >= 0. && y < self.size.y
    }
    pub fn corners(&self) -> [Pos2; 4] {
        let (x, y) = (self.size.x, self.size.y);
        [[0., 0.], [x, 0.], [x, y], [0., y]].map(|p| self.screen(p))
    }
    pub fn image(&self, p: &egui::Painter, id: egui::TextureId, tint: Color32) {
        let mut m = egui::Mesh::with_texture(id);
        for (xy, uv) in self
            .corners()
            .into_iter()
            .zip([[0., 0.], [1., 0.], [1., 1.], [0., 1.]])
        {
            m.vertices.push(egui::epaint::Vertex {
                pos: xy,
                uv: Pos2::from(uv),
                color: tint,
            });
        }
        m.indices.extend([0, 1, 2, 2, 3, 0]);
        p.add(m);
    }
}
