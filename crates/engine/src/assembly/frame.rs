use super::{BoardLink, Pose};
use crate::geom::V2;

impl Pose {
    pub fn place(&self, point: [f64; 3]) -> [f64; 3] {
        let turned = self.turn_only(point);
        std::array::from_fn(|axis| turned[axis] + self.at[axis])
    }

    pub fn turn_only(&self, [mut x, mut y, mut z]: [f64; 3]) -> [f64; 3] {
        let [(sx, cx), (sy, cy), (sz, cz)] = self.turn.map(|degrees| degrees.to_radians().sin_cos());
        (y, z) = (y * cx - z * sx, y * sx + z * cx);
        (x, z) = (x * cy + z * sy, z * cy - x * sy);
        (x, y) = (x * cz - y * sz, x * sz + y * cz);
        [x, y, z]
    }
}

impl BoardLink {
    pub fn local(&self, point: V2, above_top: f64) -> [f64; 3] {
        [f64::from(point.x) / 1e6 - self.origin[0], self.origin[1] - f64::from(point.y) / 1e6, above_top]
    }

    pub fn world(&self, point: V2, above_top: f64) -> [f64; 3] {
        self.pose.place(self.local(point, above_top))
    }
}
