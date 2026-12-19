//! Геометрия боя: точки, круги (с сектором), прямоугольники и их пересечения. Формулы — как в
//! gcsim, включая порядок операций, чтобы попадания совпадали на границах.

#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Point {
    pub x: f64,
    pub y: f64,
}

pub const fn pt(x: f64, y: f64) -> Point {
    Point { x, y }
}

/// Направление «вперёд» по умолчанию.
pub const DEFAULT_DIR: Point = pt(0.0, 1.0);

impl Point {
    pub fn add(self, o: Point) -> Point {
        pt(self.x + o.x, self.y + o.y)
    }
    pub fn sub(self, o: Point) -> Point {
        pt(self.x - o.x, self.y - o.y)
    }
    pub fn mul(self, o: Point) -> Point {
        pt(self.x * o.x, self.y * o.y)
    }
    pub fn dot(self, o: Point) -> f64 {
        self.x * o.x + self.y * o.y
    }
    pub fn cross(self, o: Point) -> f64 {
        self.x * o.y - self.y * o.x
    }
    pub fn mag2(self) -> f64 {
        self.dot(self)
    }
    pub fn mag(self) -> f64 {
        self.mag2().sqrt()
    }
    pub fn dist(self, o: Point) -> f64 {
        self.sub(o).mag()
    }
    pub fn normalize(self) -> Point {
        let d = self.mag();
        pt(self.x / d, self.y / d)
    }
    pub fn perp(self) -> Point {
        pt(-self.y, self.x)
    }
    /// Поворот на направление `dir` (единичный вектор; (0, 1) — без поворота).
    pub fn rotate(self, dir: Point) -> Point {
        if dir == DEFAULT_DIR {
            return self;
        }
        pt(self.x * dir.y + self.y * dir.x, -self.x * dir.x + self.y * dir.y)
    }
}

pub fn degrees_to_dir(angle: f64) -> Point {
    let r = angle * std::f64::consts::PI / 180.0;
    pt(r.sin(), r.cos())
}

pub fn calc_direction(src: Point, trg: Point) -> Point {
    if trg == src {
        return DEFAULT_DIR;
    }
    trg.sub(src).normalize()
}

pub fn offset_point(pos: Point, offset: Point, dir: Point) -> Point {
    if dir == DEFAULT_DIR {
        return pos.add(offset);
    }
    pos.add(offset.rotate(dir))
}

fn aabb_test(a: &[Point; 2], b: &[Point; 2]) -> bool {
    a[0].x <= b[1].x && a[1].x >= b[0].x && a[0].y <= b[1].y && a[1].y >= b[0].y
}

fn fan_check(center: Point, trg: Point, facing: Point, fan: f64) -> bool {
    let dir = calc_direction(center, trg);
    let dot = facing.dot(dir).clamp(-1.0, 1.0);
    let angle = dot.acos() * 180.0 / std::f64::consts::PI;
    angle >= -fan / 2.0 && angle <= fan / 2.0
}

#[derive(Debug, Clone, PartialEq)]
pub struct Circle {
    pub center: Point,
    pub r: f64,
    pub dir: Point,
    pub fan: f64,
    /// Края сектора, если он уже полного круга.
    segments: Option<[Point; 2]>,
    aabb: [Point; 2],
}

impl Circle {
    pub fn new(center: Point, r: f64, dir: Point, fan: f64) -> Circle {
        let segments = (fan > 0.0 && fan < 360.0).then(|| {
            let start = pt(0.0, r).rotate(dir);
            let left = start.rotate(degrees_to_dir(-fan / 2.0));
            let right = start.rotate(degrees_to_dir(fan / 2.0));
            [left.add(center), right.add(center)]
        });
        Circle {
            center,
            r,
            dir,
            fan,
            segments,
            aabb: [pt(center.x - r, center.y - r), pt(center.x + r, center.y + r)],
        }
    }
    pub fn set_pos(&mut self, p: Point) {
        if self.center == p {
            return;
        }
        let d = p.sub(self.center);
        if let Some(s) = &mut self.segments {
            for q in s.iter_mut() {
                *q = q.add(d);
            }
        }
        for q in self.aabb.iter_mut() {
            *q = q.add(d);
        }
        self.center = p;
    }
    pub fn point_in(&self, p: Point) -> bool {
        let range = self.center.sub(p).mag2() <= self.r * self.r;
        if self.segments.is_none() {
            return range;
        }
        range && fan_check(self.center, p, self.dir, self.fan)
    }
    /// `self` — хитбокс цели (полный круг), `c2` — круг атаки.
    pub fn intersect_circle(&self, c2: &Circle) -> bool {
        assert!(self.segments.is_none(), "target with fanAngle hurtbox isn't supported");
        let rs = self.r + c2.r;
        if self.center.sub(c2.center).mag2() > rs * rs {
            return false;
        }
        let Some(segments) = c2.segments else {
            return true;
        };
        let o = self.center;
        let p = c2.center;
        let op = p.sub(o);
        let op_dist = o.dist(p);
        for q in segments {
            let qp = p.sub(q);
            let pq = q.sub(p);
            let oq = q.sub(o);
            let oq_dist = o.dist(q);
            let mut min_dist = op_dist.min(oq_dist);
            if op.dot(qp) > 0.0 && oq.dot(pq) > 0.0 {
                min_dist = op.cross(oq).abs() / c2.r;
            }
            if min_dist <= self.r {
                return true;
            }
        }
        fan_check(c2.center, self.center, c2.dir, c2.fan)
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Rect {
    center: Point,
    spawn: Point,
    w: f64,
    h: f64,
    dir: Point,
    corners: [Point; 4],
    aabb: [Point; 2],
}

impl Rect {
    pub fn new(spawn: Point, w: f64, h: f64, dir: Point) -> Rect {
        let mut corners = [pt(-w / 2.0, h), pt(w / 2.0, h), pt(w / 2.0, 0.0), pt(-w / 2.0, 0.0)];
        for c in corners.iter_mut() {
            *c = c.rotate(dir).add(spawn);
        }
        let center = pt(0.0, h / 2.0).rotate(dir).add(spawn);
        let (mut min_x, mut min_y) = (corners[3].x, corners[3].y);
        let (mut max_x, mut max_y) = (corners[1].x, corners[1].y);
        for c in corners {
            if min_x > c.x {
                min_x = c.x;
            }
            if min_y > c.y {
                min_y = c.y;
            }
            if max_x < c.x {
                max_x = c.x;
            }
            if max_y < c.y {
                max_y = c.y;
            }
        }
        Rect { center, spawn, w, h, dir, corners, aabb: [pt(min_x, min_y), pt(max_x, max_y)] }
    }
    pub fn spawn(&self) -> Point {
        self.spawn
    }
    pub fn point_in(&self, p: Point) -> bool {
        let local = p.sub(self.center).rotate(self.dir.mul(pt(-1.0, 1.0)));
        local.x >= -self.w / 2.0
            && local.x <= self.w / 2.0
            && local.y >= -self.h / 2.0
            && local.y <= self.h / 2.0
    }
    pub fn intersect_circle(&self, c: &Circle) -> bool {
        assert!(c.segments.is_none(), "fanAngle hurtbox isn't supported in rectangle-circle");
        if !aabb_test(&self.aabb, &c.aabb) {
            return false;
        }
        let mut local = c.center.sub(self.center).rotate(self.dir.mul(pt(-1.0, 1.0)));
        local.x = local.x.abs();
        local.y = local.y.abs();
        let tr = pt(self.w / 2.0, self.h / 2.0);
        if local.x > c.r + tr.x || local.y > c.r + tr.y {
            return false;
        }
        if local.x <= tr.x || local.y <= tr.y {
            return true;
        }
        local.sub(tr).mag2() <= c.r * c.r
    }
}

/// Форма атаки.
#[derive(Debug, Clone, PartialEq)]
pub enum Shape {
    Circle(Circle),
    Rect(Rect),
    /// По одной цели (ключ цели).
    Single(i32),
}

impl Shape {
    pub fn pos(&self) -> Point {
        match self {
            Shape::Circle(c) => c.center,
            Shape::Rect(r) => r.spawn,
            Shape::Single(_) => Point::default(),
        }
    }
    pub fn point_in(&self, p: Point) -> bool {
        match self {
            Shape::Circle(c) => c.point_in(p),
            Shape::Rect(r) => r.point_in(p),
            Shape::Single(_) => true,
        }
    }
}

crate::canon_struct!(Point { x, y });
crate::canon_struct!(Circle { center, r, dir, fan, segments, aabb });
crate::canon_struct!(Rect { center, spawn, w, h, dir, corners, aabb });

impl crate::sim::data::Canon for Shape {
    fn canon(&self, w: &mut crate::sim::data::Words) {
        match self {
            Shape::Circle(c) => {
                w.word(0);
                c.canon(w);
            }
            Shape::Rect(r) => {
                w.word(1);
                r.canon(w);
            }
            Shape::Single(k) => {
                w.word(2);
                k.canon(w);
            }
        }
    }
}
