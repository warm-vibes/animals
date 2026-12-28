//! How new land is shown: the camera goes up from where it is to the whole land, down to the new hex as the first
//! animals walk in, and back; a light sweeps over the hex as its mist goes; and the music keeps low meanwhile.

use crate::frame::Frame;
use crate::scene::{View, FAR};
use crate::timeline::Timeline;
use island_core::{Land, Vec2, HEX, HEX_INNER};

type Camera = (Vec2, f32);

/// How near the new hex is seen as it is walked into.
pub const NEAR: f32 = 0.34;

/// A place on the way from one camera to another, `along` it, of 1. The way is covered evenly as it is seen: quickly
/// while far off, slowly when near.
#[must_use]
pub fn between(from: Camera, to: Camera, along: f32) -> Camera {
    let eased = along * along * (3.0 - 2.0 * along);
    let zoom = from.1 * (to.1 / from.1).powf(eased);
    let gone = if (to.1 - from.1).abs() < 1e-4 { eased } else { (1.0 / from.1 - 1.0 / zoom) / (1.0 / from.1 - 1.0 / to.1) };
    (from.0 + (to.0 - from.0) * gone.clamp(0.0, 1.0), zoom)
}

/// The middle of the open land, with the hex that is being opened, and how far it is across and down.
#[must_use]
pub fn spread(line: &Timeline) -> (Vec2, Vec2) {
    let mut middles = line.hexes.keys().copied().chain(line.land.as_ref().map(|land| land.hex)).map(Land::hex_middle);
    let first = middles.next().unwrap_or_default();
    let (least, most) = middles.fold((first, first), |(least, most), middle| (least.min(middle), most.max(middle)));
    ((least + most) / 2.0, most - least + 2.0 * Vec2::new(HEX_INNER, HEX))
}

/// How near a camera is when all the open land is on the screen, and always so far that the herds are dots: a small land
/// on a sharp screen is a map too, not a valley.
#[must_use]
pub fn widest(line: &Timeline, w: usize, h: usize) -> f32 {
    let across = if w > h { 1600.0 } else { 780.0 };
    let (w, h, size) = (w as f32, h as f32, spread(line).1);
    let fit = (across / (size.x * 1.12)).min(across * h / (w * size.y * 1.12));
    fit.clamp(0.012, 0.2).min(FAR * 0.95 * across / w)
}

/// Where the hex being opened is looked at from.
#[must_use]
pub fn over(line: &Timeline) -> Option<Camera> {
    line.land.as_ref().map(|land| (Land::hex_middle(land.hex), NEAR))
}

/// The world's own camera, or what a scene makes of it at this moment.
#[must_use]
pub fn camera(line: &Timeline, own: Camera, w: usize, h: usize) -> Camera {
    let (Some(land), Some(near)) = (&line.land, over(line)) else { return own };
    let t = land.gone;
    if land.long < 8.0 {
        return match t {
            ..1.0 => between(own, near, t),
            ..3.0 => near,
            _ => between(near, own, (t - 3.0).min(1.0)),
        };
    }
    let whole = (spread(line).0, widest(line, w, h));
    match t {
        ..2.4 => between(own, whole, t / 2.4),
        ..4.6 => whole,
        ..6.6 => between(whole, near, (t - 4.6) / 2.0),
        ..10.0 => near,
        _ => between(near, own, ((t - 10.0) / 2.0).min(1.0)),
    }
}

/// How loud the music is, of 1.
#[must_use]
pub fn volume(line: &Timeline) -> f32 {
    line.land.as_ref().map_or(1.0, |land| 1.0 - 0.7 * land.gone.min(land.long - land.gone).clamp(0.0, 1.0))
}

/// What is written over the new land, where on the screen, and how much of it is to be seen.
#[must_use]
pub fn title(line: &Timeline, view: View, size: (usize, usize)) -> Option<(&str, Vec2, f32)> {
    let land = line.land.as_ref()?;
    let from = if land.long < 8.0 { 0.8 } else { 3.0 };
    let seen = (land.gone - from).min(land.long - 0.4 - land.gone).clamp(0.0, 0.6) / 0.6;
    let (w, h) = (size.0 as f32, size.1 as f32);
    let at = view.place(Land::hex_middle(land.hex)).clamp(Vec2::new(w * 0.25, h * 0.25), Vec2::new(w * 0.75, h * 0.7));
    // As the camera comes down it makes way upward for those who walk in.
    let up = if land.long < 8.0 { 1.0 } else { ((land.gone - 4.6) / 2.0).clamp(0.0, 1.0) };
    let at = Vec2::new(at.x, at.y + (h * 0.24 - at.y) * up);
    (seen > 0.0).then_some((land.title.as_str(), at, seen))
}

/// A band of light that goes over the new hex from its one side to the other as the mist leaves it.
pub fn sweep(frame: &mut Frame, line: &Timeline, view: View) {
    const BLOCK: i32 = 6;
    let Some(land) = &line.land else { return };
    let along = (land.gone - if land.long < 8.0 { 1.0 } else { 3.2 }) / 2.2;
    if !(0.0..1.0).contains(&along) {
        return;
    }
    let (middle, half) = (view.place(Land::hex_middle(land.hex)), Vec2::new(HEX_INNER, HEX) * view.k);
    let (from, to) = ((middle - half).max(Vec2::ZERO), (middle + half).min(Vec2::new(frame.w as f32, frame.h as f32)));
    let lit = (along * 2.6 - 1.3) * half.x;
    for row in from.y as i32 / BLOCK..=to.y as i32 / BLOCK {
        for column in from.x as i32 / BLOCK..=to.x as i32 / BLOCK {
            let p = Vec2::new(column as f32 + 0.5, row as f32 + 0.5) * BLOCK as f32;
            let off = ((p.x - middle.x) + (p.y - middle.y) * 0.35 - lit).abs() / (half.x * 0.3).max(1.0);
            if off < 1.0 && Land::hex_of(view.world(p)) == land.hex {
                frame.rect(column * BLOCK, row * BLOCK, BLOCK, BLOCK, [255, 246, 200, ((1.0 - off) * 170.0) as u8]);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use island_core::feed::{Beat, Opening, Shot};

    #[test]
    fn the_camera_goes_up_to_the_whole_land_and_comes_back_where_it_was() {
        let mut line = Timeline::default();
        let shot = |at: f32| Shot { at, x: 50.0, y: 60.0, zoom: 1.0, cut: false };
        for n in 1..=8_u64 {
            let gone = n as f32 * 2.0 - 1.0;
            let land = (gone < 12.0).then(|| Opening { hex: (1, 0), title: "Земля Аня".to_owned(), gone, long: 12.0 });
            let hexes = if gone < 3.0 { vec![(0, 0)] } else { vec![(0, 0), (1, 0)] };
            line.lay(&Beat { n, long: 2.0, shots: vec![shot(0.0), shot(1.0)], hexes, land, ..Beat::default() }, &[]);
        }
        let mut looked = Vec::new();
        for tick in 0..150 {
            line.advance(f64::from(tick) * 0.1);
            let own = line.camera(f64::from(tick) * 0.1).expect("a camera");
            looked.push((camera(&line, own, 1280, 720), volume(&line), title(&line, View::of(own.0, own.1, 1280, 720), (1280, 720)).is_some()));
        }
        // It began a second in, so at 5 s of the timeline four of it have gone.
        assert_eq!(looked[5].0, (Vec2::new(50.0, 60.0), 1.0));
        let (_, zoom) = looked[50].0;
        assert!((zoom - widest(&line, 1280, 720)).abs() < 1e-3 && 1280.0 / 1600.0 * zoom < FAR, "{zoom}");
        assert!(looked[50].1 < 0.4 && looked[50].2);
        assert!((looked[95].0.1 - NEAR).abs() < 1e-3);
        assert_eq!((looked[140].0, looked[140].1, looked[140].2), ((Vec2::new(50.0, 60.0), 1.0), 1.0, false));
        assert!(looked.windows(2).all(|two| (two[0].0.1 / two[1].0.1).ln().abs() < 0.25), "it glides and never leaps");
    }
}
