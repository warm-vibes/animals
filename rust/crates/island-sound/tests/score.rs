//! The written music against the rules it was composed by: read from its trace, not from its sound.

mod common;

use common::Clicks;
use island_sound::{Mood, Music, Note, Scene, RATE};

#[test]
fn the_score_keeps_its_rules() {
    let failed: Vec<String> = common::checks().into_iter().filter(|c| !c.ok).map(|c| c.said).collect();
    assert!(failed.is_empty(), "\n{}", failed.join("\n"));
}

/// The band under each temper of the world, with nothing burning near: wood that cracks is made of such steps, and
/// would hide a click of the band's own.
#[test]
fn the_band_does_not_click() {
    let calm = Mood::default();
    let gold = Mood { harmony: 0.95, stage: 1, ..calm };
    let hell = Mood { harmony: 0.08, stage: 2, fire: 0.8, night: 0.6, ..calm };
    for (name, mood) in [("calm", calm), ("gold", gold), ("hell", hell)] {
        let mut music = Music::new(20_261_225);
        music.set(mood);
        music.hear(&Scene::default());
        let mut all = vec![0.0; RATE as usize * 2 * 30];
        let (mut notes, mut some) = (Vec::new(), [Note::default(); 512]);
        for second in all.chunks_mut(RATE as usize * 2) {
            music.render(second);
            let n = music.trace(&mut some);
            notes.extend_from_slice(&some[..n]);
        }
        let clicks = Clicks::of(&all, &notes, true);
        assert!(clicks.sharp.0 <= 9.0 && clicks.step <= 0.30, "{name}: {clicks:?}");
    }
}
