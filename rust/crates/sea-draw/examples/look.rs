//! Plays a recorded feed (each word: a byte, 0 a frame and 1 text; four bytes of length; itself) and writes pictures:
//! look <record> <folder> <w> <h> [seconds between pictures]. Tells what a frame costs.
use sea_draw::film::Film;
use std::time::Instant;

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let all = std::fs::read(&args[1]).expect("a record");
    let (w, h): (usize, usize) = (args[3].parse().unwrap(), args[4].parse().unwrap());
    let every = args.get(5).and_then(|n| n.parse::<f32>().ok()).unwrap_or(5.0);
    let mut film = Film::new(w, h);
    let mut large = 0.0_f64;
    let (mut at, mut frames, mut cost, mut worst, mut shown) = (0, 0_u32, 0.0_f64, 0.0_f64, 0);
    let mut out = vec![[0_u8; 4]; 1280 * 720];
    while at + 5 <= all.len() {
        let long = u32::from_le_bytes(all[at + 1..at + 5].try_into().unwrap()) as usize;
        let body = &all[at + 5..at + 5 + long];
        let picture = all[at] == 0;
        if picture { film.take(body) } else { film.hear(std::str::from_utf8(body).unwrap()) }
        at += 5 + long;
        for _ in 0..if picture { 3 } else { 0 } {
            let from = Instant::now();
            film.pass(1.0 / 24.0);
            film.draw(1.0 / 24.0);
            let drawn = from.elapsed().as_secs_f64();
            film.stage.enlarge(&mut out, 1280, (0, 0, 1280, 720));
            let took = from.elapsed().as_secs_f64();
            frames += 1;
            cost += took;
            large += took - drawn;
            worst = worst.max(took);
            if frames as f32 / 24.0 >= (shown + 1) as f32 * every {
                shown += 1;
                let mut ppm = b"P6 1280 720 255\n".to_vec();
                ppm.extend(out.iter().flat_map(|p| [p[0], p[1], p[2]]));
                std::fs::write(format!("{}/{shown:02}.ppm", args[2]), ppm).unwrap();
                println!("{shown}: hero {:?} balls {} hot {} tags {:?}", film.hero(), film.stage.balls.len(), film.hot(), film.tags());
            }
        }
    }
    println!("{frames} frames, {:.1} ms each, of them {:.1} enlarging, worst {:.1}", cost * 1000.0 / f64::from(frames.max(1)), large * 1000.0 / f64::from(frames.max(1)), worst * 1000.0);
}
