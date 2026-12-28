//! One frame of the sea's feed, read as `sea-world/src/wire.rs` writes it. Bytes that end too early are no frame.

use crate::P;

#[derive(Debug, Clone, PartialEq)]
pub struct Moved {
    pub id: u16,
    pub at: P,
    pub head: P,
    pub right: P,
    pub phase: f32,
    pub drive: f32,
    pub life: f32,
    pub marks: u8,
    pub big: f32,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Cell {
    pub kind: u8,
    pub parent: usize,
    pub step: u8,
    pub at: P,
    pub r: f32,
    pub axis: P,
    pub flex: P,
    pub late: f32,
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct Shape {
    pub id: u16,
    pub line: u32,
    pub hue: u8,
    pub other: u8,
    /// From 11 on a pattern worn over the colours.
    pub skin: u8,
    /// 0 the wild, 1 a player's, 2 to 5 one's of a rank.
    pub whose: u8,
    pub rate: f32,
    pub name: String,
    pub cells: Vec<Cell>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Flash {
    pub what: u8,
    pub at: P,
    pub a: u16,
    pub b: u16,
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct Frame {
    pub key: bool,
    pub area: u8,
    pub tick: u32,
    pub moved: Vec<Moved>,
    pub gone: Vec<u16>,
    pub shapes: Vec<Shape>,
    pub crumbs: Vec<(u16, P, u8)>,
    pub eaten: Vec<(u16, u16)>,
    pub flashes: Vec<Flash>,
}

struct Bytes<'a>(&'a [u8]);

impl Bytes<'_> {
    fn some<const N: usize>(&mut self) -> Option<[u8; N]> {
        let (now, rest) = self.0.split_first_chunk::<N>()?;
        self.0 = rest;
        Some(*now)
    }
    fn one(&mut self) -> Option<u8> {
        self.some::<1>().map(|b| b[0])
    }
    fn two(&mut self) -> Option<u16> {
        self.some().map(u16::from_le_bytes)
    }
    fn four(&mut self) -> Option<u32> {
        self.some().map(u32::from_le_bytes)
    }
    fn place(&mut self) -> Option<P> {
        let b = self.some::<6>()?;
        Some([0, 2, 4].map(|n| f32::from(i16::from_le_bytes([b[n], b[n + 1]])) / 100.0))
    }
    fn way(&mut self, by: f32) -> Option<P> {
        self.some::<3>().map(|b| b.map(|x| f32::from(x as i8) / by))
    }
    fn list<T>(&mut self, mut each: impl FnMut(&mut Self) -> Option<T>) -> Option<Vec<T>> {
        let n = self.two()?;
        (0..n).map(|_| each(self)).collect()
    }
}

#[must_use]
pub fn read(bytes: &[u8]) -> Option<Frame> {
    let mut b = Bytes(bytes);
    if b.one()? != 1 {
        return None;
    }
    Some(Frame {
        key: b.one()? != 0,
        area: b.one()?,
        tick: b.four()?,
        moved: b.list(|b| {
            Some(Moved {
                id: b.two()?,
                at: b.place()?,
                head: b.way(127.0)?,
                right: b.way(127.0)?,
                phase: f32::from(b.one()?) / 256.0,
                drive: f32::from(b.one()?) / 255.0,
                life: f32::from(b.one()?) / 255.0,
                marks: b.one()?,
                big: f32::from(b.one()?) / 40.0,
            })
        })?,
        gone: b.list(Bytes::two)?,
        shapes: b.list(|b| {
            let (id, line, hue, other, skin, _age, whose) = (b.two()?, b.four()?, b.one()?, b.one()?, b.one()?, b.two()?, b.one()?);
            let rate = f32::from(b.one()?) / 20.0;
            let long = usize::from(b.one()?);
            let name = String::from_utf8_lossy(b.0.get(..long)?).into_owned();
            b.0 = &b.0[long..];
            let count = b.one()?;
            let cells = (0..count)
                .map(|n| {
                    let (kind, parent, step) = (b.one()?, usize::from(b.one()?), b.one()?);
                    // A cell hangs on one before it, whatever the bytes say.
                    let parent = parent.min(usize::from(n).saturating_sub(1));
                    Some(Cell { kind, parent, step, at: b.place()?, r: f32::from(b.one()?) / 100.0, axis: b.way(127.0)?, flex: b.way(70.0)?, late: f32::from(b.one()?) / 40.0 })
                })
                .collect::<Option<Vec<_>>>()?;
            Some(Shape { id, line, hue, other, skin, whose, rate, name, cells })
        })?,
        crumbs: b.list(|b| Some((b.two()?, b.place()?, b.one()?)))?,
        eaten: b.list(|b| Some((b.two()?, b.two()?)))?,
        flashes: b.list(|b| Some(Flash { what: b.one()?, at: b.place()?, a: b.two()?, b: b.two()? }))?,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_frame_is_read_whole_and_a_torn_one_not_at_all() {
        let mut b = vec![1, 1, 5];
        b.extend(77_u32.to_le_bytes());
        b.extend(1_u16.to_le_bytes());
        b.extend(9_u16.to_le_bytes());
        for x in [150_i16, -200, 3000] {
            b.extend(x.to_le_bytes());
        }
        b.extend([0, 0, 127, 127, 0, 0, 128, 255, 51, 2, 40]);
        b.extend(0_u16.to_le_bytes());
        b.extend(1_u16.to_le_bytes());
        b.extend(9_u16.to_le_bytes());
        b.extend(4_u32.to_le_bytes());
        b.extend([10, 20, 0, 3, 0, 1, 100, 4]);
        b.extend("Ку".as_bytes());
        b.extend([1, 3, 9, 0, 100, 0, 0, 0, 156, 255, 50, 127, 0, 0, 0, 70, 0, 40]);
        for _ in 0..3 {
            b.extend(0_u16.to_le_bytes());
        }
        let frame = read(&b).expect("a frame");
        assert_eq!((frame.key, frame.area, frame.tick), (true, 5, 77));
        assert_eq!(frame.moved[0].at, [1.5, -2.0, 30.0]);
        assert_eq!((frame.moved[0].head, frame.moved[0].big), ([0.0, 0.0, 1.0], 1.0));
        let shape = &frame.shapes[0];
        assert_eq!((shape.name.as_str(), shape.whose, shape.rate), ("Ку", 1, 5.0));
        assert_eq!((shape.cells[0].parent, shape.cells[0].at), (0, [1.0, 0.0, -1.0]), "a parent that is not there yet is the first");
        for cut in 0..b.len() {
            assert_eq!(read(&b[..cut]), None, "{cut}");
        }
    }
}
