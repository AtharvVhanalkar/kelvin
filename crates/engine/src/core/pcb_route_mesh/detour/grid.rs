use std::cmp::Reverse;
use std::collections::BinaryHeap;

use super::super::Job;
use super::{Link, Seg, V2};

const STEP: i32 = 100_000;
const DIR: [(i32, i32); 8] = [(1, 0), (-1, 0), (0, 1), (0, -1), (1, 1), (1, -1), (-1, 1), (-1, -1)];

struct Grid {
    cols: i32,
    points: Vec<V2>,
    banned: Vec<u8>,
}

impl Grid {
    fn new(link: &Link, obstacles: &[(Seg, i32)]) -> Option<(Self, usize, usize)> {
        let [a, b] = link.ends;
        let d = b - a;
        let x = (d.x as f64 / STEP as f64).round() as i32;
        let y = (d.y as f64 / STEP as f64).round() as i32;
        let reach = (i64::from(link.max) * 1_000_000 / i64::from(link.rate) / i64::from(STEP)).min(512) as i32;
        let margin = (reach / 3).max(4);
        let (cols, rows) = (x.abs() + 2 * margin + 1, y + 2 * margin + 1);
        if i64::from(cols) * i64::from(rows) > 250_000 {
            return None;
        }

        let origin = V2::new(a.x.checked_sub((margin - x.min(0)) * STEP)?, a.y.checked_sub(margin * STEP)?);
        let start = (margin * cols + margin - x.min(0)) as usize;
        let goal = (start as i32 + y * cols + x) as usize;
        if start == goal {
            return None;
        }
        origin.x.checked_add(cols * STEP)?;
        origin.y.checked_add(rows * STEP)?;
        let mut points: Vec<_> = (0..rows * cols).map(|i| origin + V2::new(i % cols * STEP, i / cols * STEP)).collect();
        points[goal] = b;
        let mut banned = vec![0; points.len()];
        for &(line, radius) in obstacles {
            let range = |u: i32, v: i32, o: i32, n: i32| {
                let edge = |value: i32, extra: i32| {
                    ((i64::from(value) - i64::from(o) + i64::from(extra)).div_euclid(i64::from(STEP))).clamp(0, i64::from(n)) as i32
                };
                edge(u.min(v), -radius - 2 * STEP)..edge(u.max(v), radius + 3 * STEP)
            };
            let xs = range(line.a.x, line.b.x, origin.x, cols);
            for row in range(line.a.y, line.b.y, origin.y, rows) {
                for col in xs.clone() {
                    let i = (row * cols + col) as usize;
                    let p = points[i];
                    let distance = line.distance(p);
                    if distance < radius {
                        banned[i] = u8::MAX;
                    } else if distance <= radius + 2 * STEP {
                        for (k, (dx, dy)) in DIR.iter().copied().enumerate() {
                            let j = (i as i32 + dx + dy * cols) as usize;
                            if let Some(&q) = points.get(j)
                                && line.distance_seg(&Seg::new(p, q)) < radius
                            {
                                banned[i] |= 1 << k;
                            }
                        }
                    }
                }
            }
        }
        Some((Self { cols, points, banned }, start, goal))
    }

    fn search(&self, start: usize, job: &Job) -> Option<Vec<(i64, usize)>> {
        let mut paths = vec![(i64::MAX, usize::MAX); self.points.len()];
        let mut queue = BinaryHeap::from([Reverse((0i64, 0, start, start))]);
        let mut seq = 0;
        while let Some(Reverse((cost, _, i, prev))) = queue.pop() {
            if paths[i].0 != i64::MAX || self.banned[i] == u8::MAX {
                continue;
            }
            if job.cancelled() {
                return None;
            }
            paths[i] = (cost, prev);
            let col = i as i32 % self.cols;
            for (k, (dx, dy)) in DIR.iter().copied().enumerate() {
                if self.banned[i] & (1 << k) != 0 || !(0..self.cols).contains(&(col + dx)) {
                    continue;
                }
                let j = (i as i32 + dx + dy * self.cols) as usize;
                if j >= paths.len() || paths[j].0 != i64::MAX || self.banned[j] == u8::MAX {
                    continue;
                }
                seq += 1;
                let turn = if j + prev == 2 * i { 0 } else { STEP / 25 };
                queue.push(Reverse((cost + i64::from(V2::new(dx * STEP, dy * STEP).euclidean_norm() + turn), seq, j, i)));
            }
        }
        Some(paths)
    }
}

pub(super) fn route(link: &Link, obstacles: &[(Seg, i32)], job: &Job) -> Option<Vec<V2>> {
    let (grid, start, goal) = Grid::new(link, obstacles)?;
    let a = grid.search(start, job)?;
    if a[goal].0 == i64::MAX {
        return None;
    }
    let b = grid.search(goal, job)?;
    let target = (i64::from(link.min) + i64::from(link.max)) * 500_000 / i64::from(link.rate);
    let mut meets: Vec<_> = (0..a.len()).filter(|&i| a[i].0 != i64::MAX && b[i].0 != i64::MAX).collect();
    meets.sort_unstable_by_key(|&i| ((a[i].0 + b[i].0 - target).abs(), i));
    let mut best = None;
    let mut score = i64::MAX;
    for mid in meets {
        if job.cancelled() {
            return None;
        }
        if (a[mid].0 + b[mid].0 - target).abs() > target / 4 {
            break;
        }
        let mut path = vec![grid.points[mid]];
        let mut i = mid;
        while i != start {
            i = a[i].1;
            path.push(grid.points[i]);
        }
        path.reverse();
        i = mid;
        while i != goal {
            i = b[i].1;
            path.push(grid.points[i]);
        }
        if path.windows(5).any(|w| (w[4] - w[0]).euclidean_norm() < STEP * 5 / 2) {
            continue;
        }
        let mut points = vec![path[0]];
        for w in path.windows(3) {
            if (w[1] - w[0]).cross(w[2] - w[1]) != 0 || (w[1] - w[0]).dot(w[2] - w[1]) <= 0 {
                points.push(w[1]);
            }
        }
        points.push(link.ends[1]);
        let delay: i64 = points.windows(2).map(|w| i64::from((w[1] - w[0]).euclidean_norm()) * i64::from(link.rate) / 1_000_000).sum();
        if !(i64::from(link.min)..=i64::from(link.max)).contains(&delay) {
            continue;
        }
        let cost = (delay - (i64::from(link.min) + i64::from(link.max)) / 2).abs() + (points.len() as i64) * i64::from(link.rate) / 10;
        if cost >= score {
            continue;
        }
        let runs: Vec<_> = points.windows(2).map(|w| Seg::new(w[0], w[1])).collect();
        if runs.iter().enumerate().all(|(j, s)| {
            runs.iter()
                .enumerate()
                .skip(j + 2)
                .all(|(k, t)| s.distance_seg(t) >= link.width || k == j + 2 && s.distance_seg(t) == (s.b - t.a).euclidean_norm())
        }) {
            score = cost;
            best = Some(points);
        }
    }
    best
}
